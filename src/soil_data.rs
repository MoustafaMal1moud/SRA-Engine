use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub enum SoilType {
    Sandy,
    #[default]
    Loamy,
    Clay,
    Silty,
    Peaty,
    Chalky,
}

impl SoilType {
    pub fn retention_factor(&self) -> f32 {
        match self {
            SoilType::Sandy => 0.7,
            SoilType::Loamy => 1.0,
            SoilType::Clay => 1.3,
            SoilType::Silty => 0.9,
            SoilType::Peaty => 1.5,
            SoilType::Chalky => 0.8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoilReading {
    pub salinity: f32, // 0.0 - 3.0 (g/L)
    pub n: f32,        // Nitrogen (ppm)
    pub p: f32,        // Phosphorus (ppm)
    pub k: f32,        // Potassium (ppm)
    pub soil_type: SoilType,
    pub temperature: f32, // Celsius
    pub humidity: f32,    // Percentage 0-100
    pub moisture: f32,    // Percentage 0-100
}

impl Default for SoilReading {
    fn default() -> Self {
        Self {
            salinity: 0.5,
            n: 15.0,
            p: 10.0,
            k: 8.0,
            soil_type: SoilType::Loamy,
            temperature: 25.0,
            humidity: 50.0,
            moisture: 40.0,
        }
    }
}

impl SoilReading {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        salinity: f32,
        n: f32,
        p: f32,
        k: f32,
        soil_type: SoilType,
        temperature: f32,
        humidity: f32,
        moisture: f32,
    ) -> Self {
        Self {
            salinity,
            n,
            p,
            k,
            soil_type,
            temperature,
            humidity,
            moisture,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.salinity < 0.0 || self.salinity > 5.0 {
            return Err("Salinity out of range".to_string());
        }
        if self.n < 0.0 || self.p < 0.0 || self.k < 0.0 {
            return Err("NPK values must be non-negative".to_string());
        }
        if self.temperature < -50.0 || self.temperature > 60.0 {
            return Err("Temperature must be between -50°C and 60°C".to_string());
        }
        if self.humidity < 0.0 || self.humidity > 100.0 {
            return Err("Humidity must be 0-100%".to_string());
        }
        if self.moisture < 0.0 || self.moisture > 100.0 {
            return Err("Moisture must be 0-100%".to_string());
        }
        Ok(())
    }
}
