use crate::soil_data::SoilReading;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum AnomalyType {
    SensorFailure,
    UnusualReading,
    SuddenSpike,
    OutOfRange,
    DataInconsistency,
    RapidChange,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Anomaly {
    pub anomaly_type: AnomalyType,
    pub severity: f32, // 0.0 - 1.0
    pub description: String,
    pub affected_field: String,
    pub value: f32,
    pub expected_range: (f32, f32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Statistics {
    pub mean: f32,
    pub std: f32,
    pub min: f32,
    pub max: f32,
    pub count: usize,
}

impl Statistics {
    pub fn new() -> Self {
        Self {
            mean: 0.0,
            std: 0.0,
            min: f32::MAX,
            max: f32::MIN,
            count: 0,
        }
    }

    pub fn update(&mut self, values: &[f32]) {
        if values.is_empty() {
            return;
        }

        self.count = values.len();
        self.mean = values.iter().sum::<f32>() / self.count as f32;

        let variance =
            values.iter().map(|v| (v - self.mean).powi(2)).sum::<f32>() / self.count as f32;
        self.std = variance.sqrt();

        self.min = values.iter().cloned().fold(f32::MAX, f32::min);
        self.max = values.iter().cloned().fold(f32::MIN, f32::max);
    }

    pub fn z_score(&self, value: f32) -> f32 {
        if self.std > 1e-6 {
            (value - self.mean) / self.std
        } else {
            0.0
        }
    }
}

impl Default for Statistics {
    fn default() -> Self {
        Self::new()
    }
}

pub struct AnomalyDetector {
    // Historical statistics for each field
    salinity_stats: Statistics,
    n_stats: Statistics,
    p_stats: Statistics,
    k_stats: Statistics,
    temperature_stats: Statistics,
    humidity_stats: Statistics,
    moisture_stats: Statistics,

    // Sliding window for recent readings
    recent_readings: VecDeque<SoilReading>,
    window_size: usize,

    // Detection thresholds
    z_score_threshold: f32,
}

impl AnomalyDetector {
    pub fn new(window_size: usize) -> Self {
        Self {
            salinity_stats: Statistics::new(),
            n_stats: Statistics::new(),
            p_stats: Statistics::new(),
            k_stats: Statistics::new(),
            temperature_stats: Statistics::new(),
            humidity_stats: Statistics::new(),
            moisture_stats: Statistics::new(),
            recent_readings: VecDeque::with_capacity(window_size),
            window_size,
            z_score_threshold: 3.0, // 3 standard deviations
        }
    }

    /// Update statistics with new reading
    pub fn update(&mut self, reading: &SoilReading, _water_needed: f32, _cs: f32) {
        self.recent_readings.push_back(reading.clone());
        if self.recent_readings.len() > self.window_size {
            self.recent_readings.pop_front();
        }

        // Update statistics
        let readings: Vec<_> = self.recent_readings.iter().collect();

        if !readings.is_empty() {
            self.salinity_stats
                .update(&readings.iter().map(|r| r.salinity).collect::<Vec<_>>());
            self.n_stats
                .update(&readings.iter().map(|r| r.n).collect::<Vec<_>>());
            self.p_stats
                .update(&readings.iter().map(|r| r.p).collect::<Vec<_>>());
            self.k_stats
                .update(&readings.iter().map(|r| r.k).collect::<Vec<_>>());
            self.temperature_stats
                .update(&readings.iter().map(|r| r.temperature).collect::<Vec<_>>());
            self.humidity_stats
                .update(&readings.iter().map(|r| r.humidity).collect::<Vec<_>>());
            self.moisture_stats
                .update(&readings.iter().map(|r| r.moisture).collect::<Vec<_>>());
        }
    }

    /// Detect anomalies in reading
    pub fn detect(&self, reading: &SoilReading) -> Vec<Anomaly> {
        let mut anomalies = Vec::new();

        // Check for out-of-range values
        anomalies.extend(self.check_physical_limits(reading));

        // Check for statistical anomalies (if we have baseline)
        if self.recent_readings.len() >= 10 {
            anomalies.extend(self.check_statistical_anomalies(reading));
        }

        // Check for sensor failures
        anomalies.extend(self.check_sensor_failures(reading));

        // Check for rapid changes
        if let Some(last_reading) = self.recent_readings.back() {
            anomalies.extend(self.check_rapid_changes(reading, last_reading));
        }

        // Check for data inconsistencies
        anomalies.extend(self.check_data_consistency(reading));

        anomalies
    }

    /// Check if values are within physically possible ranges
    fn check_physical_limits(&self, reading: &SoilReading) -> Vec<Anomaly> {
        let mut anomalies = Vec::new();

        // Salinity: typically 0-5 g/L
        if reading.salinity < 0.0 || reading.salinity > 5.0 {
            anomalies.push(Anomaly {
                anomaly_type: AnomalyType::OutOfRange,
                severity: if reading.salinity < 0.0 { 1.0 } else { 0.7 },
                description: format!("Salinity out of range: {:.2} g/L", reading.salinity),
                affected_field: "salinity".to_string(),
                value: reading.salinity,
                expected_range: (0.0, 5.0),
            });
        }

        // NPK: should be positive
        if reading.n < 0.0 || reading.n > 500.0 {
            anomalies.push(Anomaly {
                anomaly_type: AnomalyType::OutOfRange,
                severity: 0.8,
                description: format!("Nitrogen out of range: {:.2} ppm", reading.n),
                affected_field: "nitrogen".to_string(),
                value: reading.n,
                expected_range: (0.0, 500.0),
            });
        }

        // Temperature: -10 to 50°C
        if reading.temperature < -10.0 || reading.temperature > 50.0 {
            anomalies.push(Anomaly {
                anomaly_type: AnomalyType::OutOfRange,
                severity: 0.9,
                description: format!("Temperature out of range: {:.1}°C", reading.temperature),
                affected_field: "temperature".to_string(),
                value: reading.temperature,
                expected_range: (-10.0, 50.0),
            });
        }

        // Humidity: 0-100%
        if reading.humidity < 0.0 || reading.humidity > 100.0 {
            anomalies.push(Anomaly {
                anomaly_type: AnomalyType::OutOfRange,
                severity: 1.0,
                description: format!("Humidity out of range: {:.1}%", reading.humidity),
                affected_field: "humidity".to_string(),
                value: reading.humidity,
                expected_range: (0.0, 100.0),
            });
        }

        // Moisture: 0-100%
        if reading.moisture < 0.0 || reading.moisture > 100.0 {
            anomalies.push(Anomaly {
                anomaly_type: AnomalyType::OutOfRange,
                severity: 1.0,
                description: format!("Moisture out of range: {:.1}%", reading.moisture),
                affected_field: "moisture".to_string(),
                value: reading.moisture,
                expected_range: (0.0, 100.0),
            });
        }

        anomalies
    }

    /// Check for statistical anomalies using z-scores
    fn check_statistical_anomalies(&self, reading: &SoilReading) -> Vec<Anomaly> {
        let mut anomalies = Vec::new();

        // Check each field
        let checks = vec![
            (reading.salinity, &self.salinity_stats, "salinity"),
            (reading.n, &self.n_stats, "nitrogen"),
            (reading.temperature, &self.temperature_stats, "temperature"),
            (reading.humidity, &self.humidity_stats, "humidity"),
            (reading.moisture, &self.moisture_stats, "moisture"),
        ];

        for (value, stats, field_name) in checks {
            let z_score = stats.z_score(value);

            if z_score.abs() > self.z_score_threshold {
                let severity = (z_score.abs() / self.z_score_threshold).min(1.0);
                anomalies.push(Anomaly {
                    anomaly_type: AnomalyType::UnusualReading,
                    severity,
                    description: format!(
                        "{} is {} std devs from mean: {:.2} (mean: {:.2}, std: {:.2})",
                        field_name,
                        z_score.abs(),
                        value,
                        stats.mean,
                        stats.std
                    ),
                    affected_field: field_name.to_string(),
                    value,
                    expected_range: (
                        stats.mean - self.z_score_threshold * stats.std,
                        stats.mean + self.z_score_threshold * stats.std,
                    ),
                });
            }
        }

        anomalies
    }

    /// Check for sensor failures (constant values, NaN, etc.)
    fn check_sensor_failures(&self, reading: &SoilReading) -> Vec<Anomaly> {
        let mut anomalies = Vec::new();

        // Check for NaN or Infinity
        let values = vec![
            (reading.salinity, "salinity"),
            (reading.n, "nitrogen"),
            (reading.temperature, "temperature"),
            (reading.humidity, "humidity"),
            (reading.moisture, "moisture"),
        ];

        for (value, field_name) in values {
            if !value.is_finite() {
                anomalies.push(Anomaly {
                    anomaly_type: AnomalyType::SensorFailure,
                    severity: 1.0,
                    description: format!("{} sensor returned invalid value", field_name),
                    affected_field: field_name.to_string(),
                    value,
                    expected_range: (f32::MIN, f32::MAX),
                });
            }
        }

        // Check for stuck sensor (all recent readings identical)
        if self.recent_readings.len() >= 5 {
            let last_5: Vec<_> = self.recent_readings.iter().rev().take(5).collect();

            // Check if all moisture readings are identical
            if last_5
                .iter()
                .all(|r| (r.moisture - last_5[0].moisture).abs() < 0.01)
            {
                anomalies.push(Anomaly {
                    anomaly_type: AnomalyType::SensorFailure,
                    severity: 0.8,
                    description: "Moisture sensor may be stuck (no change in 5 readings)"
                        .to_string(),
                    affected_field: "moisture".to_string(),
                    value: reading.moisture,
                    expected_range: (0.0, 100.0),
                });
            }
        }

        anomalies
    }

    /// Check for rapid changes between readings
    fn check_rapid_changes(&self, current: &SoilReading, previous: &SoilReading) -> Vec<Anomaly> {
        let mut anomalies = Vec::new();

        // Temperature shouldn't change by more than 10°C
        let temp_change = (current.temperature - previous.temperature).abs();
        if temp_change > 10.0 {
            anomalies.push(Anomaly {
                anomaly_type: AnomalyType::SuddenSpike,
                severity: (temp_change / 20.0).min(1.0),
                description: format!(
                    "Temperature changed rapidly: {:.1}°C -> {:.1}°C",
                    previous.temperature, current.temperature
                ),
                affected_field: "temperature".to_string(),
                value: current.temperature,
                expected_range: (previous.temperature - 10.0, previous.temperature + 10.0),
            });
        }

        // Salinity shouldn't spike suddenly
        let salinity_change = (current.salinity - previous.salinity).abs();
        if salinity_change > 1.0 {
            anomalies.push(Anomaly {
                anomaly_type: AnomalyType::RapidChange,
                severity: (salinity_change / 2.0).min(1.0),
                description: format!(
                    "Salinity changed rapidly: {:.2} -> {:.2} g/L",
                    previous.salinity, current.salinity
                ),
                affected_field: "salinity".to_string(),
                value: current.salinity,
                expected_range: (previous.salinity - 1.0, previous.salinity + 1.0),
            });
        }

        anomalies
    }

    /// Check for data inconsistencies
    fn check_data_consistency(&self, reading: &SoilReading) -> Vec<Anomaly> {
        let mut anomalies = Vec::new();

        // Very high salinity with very high moisture is suspicious
        if reading.salinity > 3.0 && reading.moisture > 80.0 {
            anomalies.push(Anomaly {
                anomaly_type: AnomalyType::DataInconsistency,
                severity: 0.6,
                description: format!(
                    "High salinity ({:.2}) with high moisture ({:.1}%) is unusual",
                    reading.salinity, reading.moisture
                ),
                affected_field: "consistency".to_string(),
                value: reading.salinity,
                expected_range: (0.0, 3.0),
            });
        }

        // Very low NPK values together might indicate sensor issue
        if reading.n < 1.0 && reading.p < 1.0 && reading.k < 1.0 {
            anomalies.push(Anomaly {
                anomaly_type: AnomalyType::DataInconsistency,
                severity: 0.7,
                description: "All NPK values extremely low - possible sensor issue".to_string(),
                affected_field: "npk".to_string(),
                value: reading.n,
                expected_range: (1.0, 500.0),
            });
        }

        anomalies
    }

    /// Get anomaly report
    pub fn generate_report(&self, anomalies: &[Anomaly]) -> String {
        if anomalies.is_empty() {
            return "\n✅ No anomalies detected - all readings normal\n".to_string();
        }

        let mut report = String::new();
        report.push_str("\n⚠️  ANOMALY DETECTION REPORT\n");
        report.push_str("═══════════════════════════════════════\n\n");

        // Group by severity
        let critical: Vec<_> = anomalies.iter().filter(|a| a.severity >= 0.8).collect();
        let warnings: Vec<_> = anomalies.iter().filter(|a| a.severity < 0.8).collect();

        if !critical.is_empty() {
            report.push_str("🔴 CRITICAL ANOMALIES:\n");
            for anomaly in critical {
                report.push_str(&format!(
                    "   • [{}] {}\n",
                    anomaly.affected_field, anomaly.description
                ));
            }
            report.push('\n');
        }

        if !warnings.is_empty() {
            report.push_str("🟡 WARNINGS:\n");
            for anomaly in warnings {
                report.push_str(&format!(
                    "   • [{}] {}\n",
                    anomaly.affected_field, anomaly.description
                ));
            }
        }

        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_physical_limits() {
        let detector = AnomalyDetector::new(10);

        let bad_reading = SoilReading {
            salinity: 10.0,  // Too high
            humidity: 150.0, // Impossible
            ..Default::default()
        };

        let anomalies = detector.detect(&bad_reading);
        assert!(!anomalies.is_empty());
        assert!(anomalies
            .iter()
            .any(|a| a.anomaly_type == AnomalyType::OutOfRange));
    }

    #[test]
    fn test_statistical_detection() {
        let mut detector = AnomalyDetector::new(10);

        // Add normal readings
        for i in 0..10 {
            let reading = SoilReading {
                temperature: 25.0 + i as f32 * 0.5,
                ..Default::default()
            };
            detector.update(&reading, 10.0, 0.5);
        }

        // Add outlier
        let outlier = SoilReading {
            temperature: 50.0, // Way outside normal range
            ..Default::default()
        };

        let anomalies = detector.detect(&outlier);
        assert!(!anomalies.is_empty());
    }
}
