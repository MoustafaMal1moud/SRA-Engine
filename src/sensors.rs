use crate::error::{Result, SraError};
use crate::soil_data::SoilReading;
use async_trait::async_trait;
use serde::Deserialize;

#[async_trait]
pub trait SensorInterface: Send + Sync {
    async fn read(&mut self) -> Result<SoilReading>;
    fn sensor_type(&self) -> &str;
    fn is_connected(&self) -> bool;
}

/// Mock sensor for testing
pub struct MockSensor {
    generator: crate::sim::SimulationGenerator,
    step: usize,
}

impl MockSensor {
    pub fn new(seed: u64) -> Self {
        Self {
            generator: crate::sim::SimulationGenerator::new(seed),
            step: 0,
        }
    }
}

#[async_trait]
impl SensorInterface for MockSensor {
    async fn read(&mut self) -> Result<SoilReading> {
        let reading = self.generator.generate_reading(self.step);
        self.step += 1;
        Ok(reading)
    }

    fn sensor_type(&self) -> &str {
        "Mock"
    }

    fn is_connected(&self) -> bool {
        true
    }
}

/// HTTP/REST sensor (reads from remote endpoint)
pub struct HttpSensor {
    client: reqwest::Client,
    endpoint: String,
    connected: bool,
}

#[derive(Debug, Deserialize)]
struct HttpSensorResponse {
    salinity: f32,
    n: f32,
    p: f32,
    k: f32,
    soil_type: String,
    temperature: f32,
    humidity: f32,
    moisture: f32,
}

impl HttpSensor {
    pub fn new(endpoint: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            endpoint,
            connected: false,
        }
    }

    pub async fn test_connection(&mut self) -> Result<bool> {
        match self.client.get(&self.endpoint).send().await {
            Ok(response) if response.status().is_success() => {
                self.connected = true;
                Ok(true)
            }
            Ok(response) => {
                log::warn!("HTTP sensor returned status: {}", response.status());
                self.connected = false;
                Ok(false)
            }
            Err(e) => {
                log::error!("HTTP sensor connection failed: {}", e);
                self.connected = false;
                Err(SraError::Unknown(format!("Connection failed: {}", e)))
            }
        }
    }
}

#[async_trait]
impl SensorInterface for HttpSensor {
    async fn read(&mut self) -> Result<SoilReading> {
        let response = self
            .client
            .get(&self.endpoint)
            .send()
            .await
            .map_err(|e| SraError::Unknown(format!("HTTP request failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(SraError::Unknown(format!(
                "HTTP error: {}",
                response.status()
            )));
        }

        let data: HttpSensorResponse = response
            .json()
            .await
            .map_err(|e| SraError::Unknown(format!("JSON parsing failed: {}", e)))?;

        // Parse soil type
        let soil_type = parse_soil_type(&data.soil_type)?;

        Ok(SoilReading::new(
            data.salinity,
            data.n,
            data.p,
            data.k,
            soil_type,
            data.temperature,
            data.humidity,
            data.moisture,
        ))
    }

    fn sensor_type(&self) -> &str {
        "HTTP"
    }

    fn is_connected(&self) -> bool {
        self.connected
    }
}

/// File-based sensor (reads from CSV/JSON file)
pub struct FileSensor {
    readings: Vec<SoilReading>,
    current_index: usize,
}

impl FileSensor {
    pub fn from_csv(path: &str) -> Result<Self> {
        let readings = crate::io::SensorDataLoader::load_from_csv(path)?;
        Ok(Self {
            readings,
            current_index: 0,
        })
    }

    pub fn from_json(path: &str) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let readings: Vec<SoilReading> = serde_json::from_str(&content)?;
        Ok(Self {
            readings,
            current_index: 0,
        })
    }
}

#[async_trait]
impl SensorInterface for FileSensor {
    async fn read(&mut self) -> Result<SoilReading> {
        if self.current_index >= self.readings.len() {
            return Err(SraError::StateNotFound(
                "No more readings available".to_string(),
            ));
        }

        let reading = self.readings[self.current_index].clone();
        self.current_index += 1;
        Ok(reading)
    }

    fn sensor_type(&self) -> &str {
        "File"
    }

    fn is_connected(&self) -> bool {
        self.current_index < self.readings.len()
    }
}

/// Helper function to parse soil type from string
fn parse_soil_type(s: &str) -> Result<crate::soil_data::SoilType> {
    match s.to_lowercase().as_str() {
        "sandy" => Ok(crate::soil_data::SoilType::Sandy),
        "loamy" => Ok(crate::soil_data::SoilType::Loamy),
        "clay" => Ok(crate::soil_data::SoilType::Clay),
        "silty" => Ok(crate::soil_data::SoilType::Silty),
        "peaty" => Ok(crate::soil_data::SoilType::Peaty),
        "chalky" => Ok(crate::soil_data::SoilType::Chalky),
        _ => Err(SraError::InvalidParameter(format!(
            "Unknown soil type: {}",
            s
        ))),
    }
}

/// MQTT sensor (subscribes to MQTT topic)
#[cfg(feature = "mqtt")]
#[allow(dead_code)]
pub struct MqttSensor {
    client: rumqttc::AsyncClient,
    topic: String,
    last_reading: Option<SoilReading>,
}

#[cfg(feature = "mqtt")]
impl MqttSensor {
    /// Create new MQTT sensor
    ///
    /// # Arguments
    /// * `broker` - MQTT broker URL (e.g., "mqtt://localhost:1883")
    /// * `client_id` - Client identifier
    /// * `topic` - MQTT topic to subscribe to
    pub async fn new(broker: &str, client_id: &str, topic: String) -> Result<Self> {
        // Parse broker URL
        let (host, port) = Self::parse_broker_url(broker)?;

        // Create MQTT options
        let mut mqtt_options = rumqttc::MqttOptions::new(client_id, host, port);
        mqtt_options.set_keep_alive(std::time::Duration::from_secs(30));

        let (client, _eventloop) = rumqttc::AsyncClient::new(mqtt_options, 10);

        // Subscribe to topic
        client
            .subscribe(&topic, rumqttc::QoS::AtLeastOnce)
            .await
            .map_err(|e| SraError::Unknown(format!("MQTT subscribe error: {}", e)))?;

        Ok(Self {
            client,
            topic,
            last_reading: None,
        })
    }

    /// Parse MQTT broker URL into host and port
    fn parse_broker_url(broker: &str) -> Result<(String, u16)> {
        // Remove mqtt:// prefix if present
        let broker = broker.strip_prefix("mqtt://").unwrap_or(broker);

        // Split host and port
        if let Some((host, port_str)) = broker.split_once(':') {
            let port = port_str.parse::<u16>().map_err(|_| {
                SraError::InvalidParameter(format!("Invalid port in broker URL: {}", broker))
            })?;
            Ok((host.to_string(), port))
        } else {
            // Default MQTT port
            Ok((broker.to_string(), 1883))
        }
    }

    /// Read latest message from MQTT topic
    pub async fn read_message(&mut self) -> Result<SoilReading> {
        // Implementation would poll the MQTT eventloop for messages
        // This is a simplified version
        if let Some(reading) = &self.last_reading {
            Ok(reading.clone())
        } else {
            Err(SraError::StateNotFound(
                "No MQTT message received yet".to_string(),
            ))
        }
    }
}

#[cfg(feature = "mqtt")]
#[async_trait]
impl SensorInterface for MqttSensor {
    async fn read(&mut self) -> Result<SoilReading> {
        self.read_message().await
    }

    fn sensor_type(&self) -> &str {
        "MQTT"
    }

    fn is_connected(&self) -> bool {
        // Would check eventloop connection status
        true
    }
}

/// Sensor manager - manages multiple sensors
pub struct SensorManager {
    sensors: Vec<Box<dyn SensorInterface>>,
    current_sensor: usize,
}

impl SensorManager {
    pub fn new() -> Self {
        Self {
            sensors: Vec::new(),
            current_sensor: 0,
        }
    }

    pub fn add_sensor(&mut self, sensor: Box<dyn SensorInterface>) {
        self.sensors.push(sensor);
    }

    pub async fn read_all(&mut self) -> Vec<Result<SoilReading>> {
        let mut results = Vec::new();
        for sensor in &mut self.sensors {
            results.push(sensor.read().await);
        }
        results
    }

    pub async fn read_next(&mut self) -> Result<SoilReading> {
        if self.sensors.is_empty() {
            return Err(SraError::StateNotFound("No sensors available".to_string()));
        }

        let reading = self.sensors[self.current_sensor].read().await?;
        self.current_sensor = (self.current_sensor + 1) % self.sensors.len();
        Ok(reading)
    }

    pub fn sensor_count(&self) -> usize {
        self.sensors.len()
    }
}

impl Default for SensorManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mock_sensor() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        rt.block_on(async {
            let mut sensor = MockSensor::new(42);
            let reading = sensor.read().await.unwrap();
            assert!(reading.validate().is_ok());
        });
    }

    #[test]
    fn test_sensor_manager() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        rt.block_on(async {
            let mut manager = SensorManager::new();
            manager.add_sensor(Box::new(MockSensor::new(42)));
            manager.add_sensor(Box::new(MockSensor::new(43)));

            assert_eq!(manager.sensor_count(), 2);

            let reading = manager.read_next().await.unwrap();
            assert!(reading.validate().is_ok());
        });
    }

    #[cfg(feature = "mqtt")]
    #[test]
    fn test_parse_broker_url() {
        use super::MqttSensor;

        // Test with mqtt:// prefix
        let (host, port) = MqttSensor::parse_broker_url("mqtt://localhost:1883").unwrap();
        assert_eq!(host, "localhost");
        assert_eq!(port, 1883);

        // Test without prefix
        let (host, port) = MqttSensor::parse_broker_url("192.168.1.100:8883").unwrap();
        assert_eq!(host, "192.168.1.100");
        assert_eq!(port, 8883);

        // Test default port
        let (host, port) = MqttSensor::parse_broker_url("broker.hivemq.com").unwrap();
        assert_eq!(host, "broker.hivemq.com");
        assert_eq!(port, 1883);
    }
}
