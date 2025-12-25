use crate::soil_data::SoilType;
use serde::{Deserialize, Serialize};

/// Physics-based soil moisture model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoilPhysicsModel {
    /// Field capacity (maximum water soil can hold, %)
    pub field_capacity: f32,

    /// Permanent wilting point (%)
    pub wilting_point: f32,

    /// Infiltration rate (0.0-1.0)
    pub infiltration_rate: f32,

    /// Base evapotranspiration rate (mm/hour)
    pub base_et_rate: f32,

    /// Soil type specific parameters
    pub soil_params: SoilTypeParams,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoilTypeParams {
    pub porosity: f32,
    pub hydraulic_conductivity: f32,
    pub water_retention_curve_a: f32,
    pub water_retention_curve_n: f32,
}

impl SoilPhysicsModel {
    pub fn new(soil_type: SoilType) -> Self {
        let soil_params = Self::params_for_soil_type(soil_type);

        Self {
            field_capacity: soil_params.field_capacity(),
            wilting_point: soil_params.wilting_point(),
            infiltration_rate: soil_params.infiltration_rate(),
            base_et_rate: 0.2, // mm/hour, adjust based on crop
            soil_params,
        }
    }

    /// Predict moisture change after water application
    pub fn predict_moisture(
        &self,
        current_moisture: f32,
        water_applied: f32,
        temperature: f32,
        humidity: f32,
        time_hours: f32,
    ) -> f32 {
        // Convert water from L/m² to mm (1 L/m² = 1 mm)
        let water_mm = water_applied;

        // 1. Calculate infiltration (how much water enters soil)
        let available_capacity = self.field_capacity - current_moisture;
        let infiltration = (water_mm * self.infiltration_rate).min(available_capacity);

        // 2. Calculate evapotranspiration loss
        let et_loss = self.calculate_et(temperature, humidity, time_hours);

        // 3. Calculate drainage loss (water that flows through)
        let drainage = if current_moisture > self.field_capacity * 0.9 {
            (current_moisture - self.field_capacity * 0.9) * 0.1
        } else {
            0.0
        };

        // 4. Update moisture
        let new_moisture = current_moisture + infiltration - et_loss - drainage;

        // Clamp to physical limits
        new_moisture.clamp(self.wilting_point, self.field_capacity)
    }

    /// Calculate evapotranspiration loss
    fn calculate_et(&self, temperature: f32, humidity: f32, time_hours: f32) -> f32 {
        // Temperature factor (increases with heat)
        let temp_factor = 1.0 + 0.03 * (temperature - 25.0);

        // Humidity factor (decreases with high humidity)
        let humidity_factor = (100.0 - humidity) / 100.0;

        // Wind factor (simplified, assume moderate wind)
        let wind_factor = 1.0;

        // Calculate ET
        let et_mm = self.base_et_rate * temp_factor * humidity_factor * wind_factor * time_hours;

        et_mm.max(0.0)
    }

    /// Calculate plant available water
    pub fn available_water(&self, current_moisture: f32) -> f32 {
        (current_moisture - self.wilting_point).max(0.0)
    }

    /// Calculate water stress (0 = no stress, 1 = severe stress)
    pub fn water_stress(&self, current_moisture: f32) -> f32 {
        let available = self.available_water(current_moisture);
        let total_available = self.field_capacity - self.wilting_point;

        if total_available <= 0.0 {
            return 0.0;
        }

        let fraction = available / total_available;

        // Stress increases as moisture decreases
        (1.0 - fraction).clamp(0.0, 1.0)
    }

    fn params_for_soil_type(soil_type: SoilType) -> SoilTypeParams {
        match soil_type {
            SoilType::Sandy => SoilTypeParams {
                porosity: 0.43,
                hydraulic_conductivity: 21.0, // cm/hour
                water_retention_curve_a: 0.145,
                water_retention_curve_n: 2.68,
            },
            SoilType::Loamy => SoilTypeParams {
                porosity: 0.46,
                hydraulic_conductivity: 2.5,
                water_retention_curve_a: 0.078,
                water_retention_curve_n: 1.56,
            },
            SoilType::Clay => SoilTypeParams {
                porosity: 0.48,
                hydraulic_conductivity: 0.2,
                water_retention_curve_a: 0.068,
                water_retention_curve_n: 1.31,
            },
            SoilType::Silty => SoilTypeParams {
                porosity: 0.45,
                hydraulic_conductivity: 1.0,
                water_retention_curve_a: 0.089,
                water_retention_curve_n: 1.41,
            },
            SoilType::Peaty => SoilTypeParams {
                porosity: 0.60,
                hydraulic_conductivity: 6.0,
                water_retention_curve_a: 0.050,
                water_retention_curve_n: 1.20,
            },
            SoilType::Chalky => SoilTypeParams {
                porosity: 0.42,
                hydraulic_conductivity: 5.0,
                water_retention_curve_a: 0.110,
                water_retention_curve_n: 1.80,
            },
        }
    }
}

impl SoilTypeParams {
    fn field_capacity(&self) -> f32 {
        // Field capacity as percentage
        match self.porosity {
            p if p > 0.55 => 85.0, // Peaty
            p if p > 0.47 => 70.0, // Clay
            p if p > 0.44 => 50.0, // Loamy/Silty
            _ => 35.0,             // Sandy/Chalky
        }
    }

    fn wilting_point(&self) -> f32 {
        // Wilting point as percentage
        match self.porosity {
            p if p > 0.55 => 30.0, // Peaty
            p if p > 0.47 => 25.0, // Clay
            p if p > 0.44 => 15.0, // Loamy/Silty
            _ => 8.0,              // Sandy/Chalky
        }
    }

    fn infiltration_rate(&self) -> f32 {
        // Infiltration efficiency (0.0-1.0)
        if self.hydraulic_conductivity > 10.0 {
            0.95 // Sandy, fast drainage
        } else if self.hydraulic_conductivity > 2.0 {
            0.85 // Loamy, moderate
        } else {
            0.70 // Clay, slow drainage
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_moisture_prediction_loamy() {
        let model = SoilPhysicsModel::new(SoilType::Loamy);

        // Start at 30% moisture, apply 10mm water
        let predicted = model.predict_moisture(
            30.0, // current
            10.0, // water applied
            25.0, // temperature
            50.0, // humidity
            1.0,  // time
        );

        // Should increase but not exceed field capacity
        assert!(predicted > 30.0);
        assert!(predicted <= model.field_capacity);
    }

    #[test]
    fn test_evapotranspiration_hot_dry() {
        let model = SoilPhysicsModel::new(SoilType::Loamy);

        let et_hot_dry = model.calculate_et(35.0, 20.0, 1.0);
        let et_cool_humid = model.calculate_et(20.0, 80.0, 1.0);

        // Hot dry conditions should have higher ET
        assert!(et_hot_dry > et_cool_humid);
    }

    #[test]
    fn test_water_stress() {
        let model = SoilPhysicsModel::new(SoilType::Loamy);

        let stress_high = model.water_stress(20.0); // Above wilting point
        let stress_low = model.water_stress(model.wilting_point);

        assert!(stress_low > stress_high);
        assert!(stress_low <= 1.0);
        assert!(stress_high >= 0.0);
    }
}
