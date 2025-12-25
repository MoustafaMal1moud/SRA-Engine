use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum CropType {
    Wheat,
    Corn,
    Rice,
    Tomato,
    Potato,
    Cotton,
    Soybean,
    Barley,
    Lettuce,
    Carrot,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum GrowthStage {
    Germination,
    Vegetative,
    Flowering,
    FruitDevelopment,
    Maturity,
    Harvest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CropModel {
    pub crop_type: CropType,
    pub growth_stage: GrowthStage,
    pub days_since_planting: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CropWaterRequirements {
    pub base_water_coefficient: f32, // Kc coefficient
    pub npk_requirements: (f32, f32, f32),
    pub optimal_temperature_range: (f32, f32),
    pub optimal_moisture_range: (f32, f32),
    pub water_stress_tolerance: f32, // 0.0 - 1.0
}

impl CropModel {
    pub fn new(crop_type: CropType, days_since_planting: u32) -> Self {
        let growth_stage = Self::determine_growth_stage(crop_type, days_since_planting);
        Self {
            crop_type,
            growth_stage,
            days_since_planting,
        }
    }

    /// Determine growth stage based on days since planting
    fn determine_growth_stage(crop_type: CropType, days: u32) -> GrowthStage {
        match crop_type {
            CropType::Wheat => match days {
                0..=10 => GrowthStage::Germination,
                11..=30 => GrowthStage::Vegetative,
                31..=60 => GrowthStage::Flowering,
                61..=90 => GrowthStage::FruitDevelopment,
                91..=120 => GrowthStage::Maturity,
                _ => GrowthStage::Harvest,
            },
            CropType::Corn => match days {
                0..=7 => GrowthStage::Germination,
                8..=40 => GrowthStage::Vegetative,
                41..=70 => GrowthStage::Flowering,
                71..=100 => GrowthStage::FruitDevelopment,
                101..=130 => GrowthStage::Maturity,
                _ => GrowthStage::Harvest,
            },
            CropType::Tomato => match days {
                0..=14 => GrowthStage::Germination,
                15..=35 => GrowthStage::Vegetative,
                36..=55 => GrowthStage::Flowering,
                56..=85 => GrowthStage::FruitDevelopment,
                86..=100 => GrowthStage::Maturity,
                _ => GrowthStage::Harvest,
            },
            CropType::Rice => match days {
                0..=20 => GrowthStage::Germination,
                21..=60 => GrowthStage::Vegetative,
                61..=90 => GrowthStage::Flowering,
                91..=120 => GrowthStage::FruitDevelopment,
                121..=140 => GrowthStage::Maturity,
                _ => GrowthStage::Harvest,
            },
            CropType::Potato => match days {
                0..=14 => GrowthStage::Germination,
                15..=40 => GrowthStage::Vegetative,
                41..=70 => GrowthStage::FruitDevelopment,
                71..=100 => GrowthStage::Maturity,
                _ => GrowthStage::Harvest,
            },
            _ => {
                // Generic stages for other crops
                match days {
                    0..=10 => GrowthStage::Germination,
                    11..=40 => GrowthStage::Vegetative,
                    41..=70 => GrowthStage::Flowering,
                    71..=100 => GrowthStage::FruitDevelopment,
                    101..=120 => GrowthStage::Maturity,
                    _ => GrowthStage::Harvest,
                }
            }
        }
    }

    /// Get water coefficient (Kc) for current growth stage
    pub fn water_coefficient(&self) -> f32 {
        match self.crop_type {
            CropType::Wheat => match self.growth_stage {
                GrowthStage::Germination => 0.4,
                GrowthStage::Vegetative => 0.7,
                GrowthStage::Flowering => 1.15,
                GrowthStage::FruitDevelopment => 1.15,
                GrowthStage::Maturity => 0.4,
                GrowthStage::Harvest => 0.2,
            },
            CropType::Corn => match self.growth_stage {
                GrowthStage::Germination => 0.3,
                GrowthStage::Vegetative => 0.8,
                GrowthStage::Flowering => 1.2,
                GrowthStage::FruitDevelopment => 1.15,
                GrowthStage::Maturity => 0.6,
                GrowthStage::Harvest => 0.3,
            },
            CropType::Tomato => match self.growth_stage {
                GrowthStage::Germination => 0.6,
                GrowthStage::Vegetative => 0.9,
                GrowthStage::Flowering => 1.15,
                GrowthStage::FruitDevelopment => 1.25,
                GrowthStage::Maturity => 0.8,
                GrowthStage::Harvest => 0.6,
            },
            CropType::Rice => match self.growth_stage {
                GrowthStage::Germination => 1.1,
                GrowthStage::Vegetative => 1.1,
                GrowthStage::Flowering => 1.2,
                GrowthStage::FruitDevelopment => 1.2,
                GrowthStage::Maturity => 0.9,
                GrowthStage::Harvest => 0.5,
            },
            CropType::Potato => match self.growth_stage {
                GrowthStage::Germination => 0.5,
                GrowthStage::Vegetative => 0.8,
                GrowthStage::Flowering => 1.15,
                GrowthStage::FruitDevelopment => 1.15,
                GrowthStage::Maturity => 0.7,
                GrowthStage::Harvest => 0.4,
            },
            _ => 1.0, // Default coefficient
        }
    }

    /// Get NPK requirements (N, P, K in kg/ha)
    pub fn npk_requirements(&self) -> (f32, f32, f32) {
        match self.crop_type {
            CropType::Wheat => (120.0, 60.0, 40.0),
            CropType::Corn => (150.0, 80.0, 80.0),
            CropType::Tomato => (100.0, 80.0, 120.0),
            CropType::Rice => (110.0, 55.0, 55.0),
            CropType::Potato => (120.0, 80.0, 160.0),
            CropType::Cotton => (140.0, 70.0, 70.0),
            CropType::Soybean => (20.0, 40.0, 60.0), // Fixes nitrogen
            CropType::Barley => (100.0, 50.0, 35.0),
            CropType::Lettuce => (80.0, 40.0, 100.0),
            CropType::Carrot => (90.0, 50.0, 120.0),
        }
    }

    /// Get optimal temperature range
    pub fn optimal_temperature(&self) -> (f32, f32) {
        match self.crop_type {
            CropType::Wheat => (15.0, 25.0),
            CropType::Corn => (20.0, 30.0),
            CropType::Tomato => (18.0, 27.0),
            CropType::Rice => (25.0, 32.0),
            CropType::Potato => (15.0, 20.0),
            CropType::Cotton => (25.0, 35.0),
            CropType::Soybean => (20.0, 30.0),
            CropType::Barley => (12.0, 22.0),
            CropType::Lettuce => (10.0, 20.0),
            CropType::Carrot => (15.0, 25.0),
        }
    }

    /// Get water stress tolerance (0.0 = very sensitive, 1.0 = very tolerant)
    pub fn stress_tolerance(&self) -> f32 {
        match self.crop_type {
            CropType::Wheat => 0.6,
            CropType::Corn => 0.5,
            CropType::Tomato => 0.4,
            CropType::Rice => 0.2, // Very sensitive
            CropType::Potato => 0.5,
            CropType::Cotton => 0.7,
            CropType::Soybean => 0.6,
            CropType::Barley => 0.7,
            CropType::Lettuce => 0.3,
            CropType::Carrot => 0.5,
        }
    }

    /// Calculate adjusted water recommendation for this crop
    pub fn adjust_water_recommendation(&self, base_water: f32, current_temp: f32) -> f32 {
        // Apply Kc coefficient
        let mut adjusted = base_water * self.water_coefficient();

        // Temperature adjustment
        let (temp_min, temp_max) = self.optimal_temperature();
        let temp_mid = (temp_min + temp_max) / 2.0;

        if current_temp < temp_min {
            // Cold stress - reduce water
            adjusted *= 0.9;
        } else if current_temp > temp_max {
            // Heat stress - increase water
            let stress_factor = 1.0 + (current_temp - temp_max) * 0.02;
            adjusted *= stress_factor.min(1.5);
        } else if (current_temp - temp_mid).abs() < 2.0 {
            // Optimal conditions - no adjustment needed
        }

        adjusted
    }

    /// Get crop information
    pub fn get_requirements(&self) -> CropWaterRequirements {
        let (n, p, k) = self.npk_requirements();
        let (temp_min, temp_max) = self.optimal_temperature();

        CropWaterRequirements {
            base_water_coefficient: self.water_coefficient(),
            npk_requirements: (n, p, k),
            optimal_temperature_range: (temp_min, temp_max),
            optimal_moisture_range: (40.0, 80.0), // General range
            water_stress_tolerance: self.stress_tolerance(),
        }
    }

    /// Update growth stage based on current days
    pub fn update(&mut self) {
        self.growth_stage = Self::determine_growth_stage(self.crop_type, self.days_since_planting);
    }

    /// Advance by one day
    pub fn advance_day(&mut self) {
        self.days_since_planting += 1;
        self.update();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_growth_stages() {
        let mut crop = CropModel::new(CropType::Wheat, 0);
        assert_eq!(crop.growth_stage, GrowthStage::Germination);

        crop.days_since_planting = 20;
        crop.update();
        assert_eq!(crop.growth_stage, GrowthStage::Vegetative);

        crop.days_since_planting = 45;
        crop.update();
        assert_eq!(crop.growth_stage, GrowthStage::Flowering);
    }

    #[test]
    fn test_water_coefficients() {
        let wheat_early = CropModel::new(CropType::Wheat, 5);
        let wheat_peak = CropModel::new(CropType::Wheat, 45);

        assert!(wheat_early.water_coefficient() < wheat_peak.water_coefficient());
    }

    #[test]
    fn test_water_adjustment() {
        let tomato = CropModel::new(CropType::Tomato, 60);

        let base_water = 10.0;
        let adjusted_optimal = tomato.adjust_water_recommendation(base_water, 22.0);
        let adjusted_hot = tomato.adjust_water_recommendation(base_water, 35.0);

        assert!(adjusted_hot > adjusted_optimal);
    }

    #[test]
    fn test_npk_requirements() {
        let corn = CropModel::new(CropType::Corn, 30);
        let (n, p, k) = corn.npk_requirements();

        assert!(n > 0.0);
        assert!(p > 0.0);
        assert!(k > 0.0);
    }
}
