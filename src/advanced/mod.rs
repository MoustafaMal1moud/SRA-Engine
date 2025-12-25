pub mod crop_models;
pub mod multi_field;
pub mod weather;

// Re-export primary types for convenience
pub use crop_models::{CropModel, CropType, CropWaterRequirements, GrowthStage};
pub use multi_field::{Field, MultiFieldOptimizer, OptimizationResult, WaterAllocation};
pub use weather::{
    weather_aware_recommendation, DayForecast, WaterAdjustment, WeatherForecast, WeatherService,
};

/// Advanced features configuration
#[derive(Debug, Clone)]
pub struct AdvancedConfig {
    /// Enable crop-specific modeling
    pub enable_crop_models: bool,

    /// Enable multi-field optimization
    pub enable_multi_field: bool,

    /// Enable weather integration
    pub enable_weather: bool,

    /// Weather API key (optional)
    pub weather_api_key: Option<String>,

    /// Default lookahead days for weather
    pub weather_lookahead_days: usize,
}

impl Default for AdvancedConfig {
    fn default() -> Self {
        Self {
            enable_crop_models: true,
            enable_multi_field: true,
            enable_weather: false, // Requires API key
            weather_api_key: None,
            weather_lookahead_days: 3,
        }
    }
}

/// Integrated advanced engine combining all features
pub struct AdvancedSraEngine {
    /// Base SRA engine
    base_engine: crate::SraEngine,

    /// Current crop model (optional)
    crop_model: Option<CropModel>,

    /// Weather service
    weather_service: WeatherService,

    /// Configuration
    config: AdvancedConfig,
}

impl AdvancedSraEngine {
    /// Create new advanced engine
    pub fn new(
        engine_config: crate::EngineConfig,
        noise_config: crate::NoiseConfig,
        sim_config: crate::SimulationConfig,
        advanced_config: AdvancedConfig,
    ) -> Self {
        let base_engine = crate::SraEngine::new(engine_config, noise_config, sim_config);
        let weather_service = WeatherService::new(advanced_config.weather_api_key.clone());

        Self {
            base_engine,
            crop_model: None,
            weather_service,
            config: advanced_config,
        }
    }

    /// Set crop model
    pub fn set_crop(&mut self, crop_type: CropType, days_since_planting: u32) {
        self.crop_model = Some(CropModel::new(crop_type, days_since_planting));
    }

    /// Clear crop model (use base SRA only)
    pub fn clear_crop(&mut self) {
        self.crop_model = None;
    }

    /// Advance crop growth by one day
    pub fn advance_crop_day(&mut self) {
        if let Some(crop) = &mut self.crop_model {
            crop.advance_day();
        }
    }

    /// Get water recommendation with all advanced features
    pub async fn recommend_water(
        &mut self,
        reading: &crate::SoilReading,
        latitude: Option<f32>,
        longitude: Option<f32>,
    ) -> crate::Result<AdvancedRecommendation> {
        // Base SRA prediction
        let base_result = self.base_engine.step(reading)?;
        let mut water = base_result.water_needed;
        let mut adjustments = Vec::new();

        // Apply crop adjustment if enabled
        if self.config.enable_crop_models {
            if let Some(crop) = &self.crop_model {
                let crop_adjusted = crop.adjust_water_recommendation(water, reading.temperature);
                let crop_adjustment = crop_adjusted - water;

                if crop_adjustment.abs() > 0.01 {
                    adjustments.push(format!(
                        "Crop {:?} (stage {:?}): {:+.2} L/m²",
                        crop.crop_type, crop.growth_stage, crop_adjustment
                    ));
                    water = crop_adjusted;
                }
            }
        }

        // Apply weather adjustment if enabled
        if self.config.enable_weather {
            if let (Some(lat), Some(lon)) = (latitude, longitude) {
                match self
                    .weather_service
                    .fetch_forecast(lat, lon, self.config.weather_lookahead_days)
                    .await
                {
                    Ok(forecast) => {
                        let weather_adj = self.weather_service.calculate_adjustment(
                            water,
                            &forecast,
                            self.config.weather_lookahead_days,
                        );

                        if weather_adj.weather_adjustment.abs() > 0.01 {
                            adjustments.push(format!(
                                "Weather ({}): {:+.2} L/m²",
                                weather_adj.reasoning, weather_adj.weather_adjustment
                            ));
                            water = weather_adj.final_recommendation;
                        }
                    }
                    Err(e) => {
                        log::warn!("Weather fetch failed: {}", e);
                    }
                }
            }
        }

        Ok(AdvancedRecommendation {
            base_water: base_result.water_needed,
            final_water: water,
            adjustments,
            base_result,
            crop_info: self.crop_model.as_ref().map(|c| c.get_requirements()),
        })
    }

    /// Get base engine reference
    pub fn base_engine(&self) -> &crate::SraEngine {
        &self.base_engine
    }

    /// Get mutable base engine reference
    pub fn base_engine_mut(&mut self) -> &mut crate::SraEngine {
        &mut self.base_engine
    }
}

/// Advanced water recommendation result
#[derive(Debug, Clone)]
pub struct AdvancedRecommendation {
    /// Base SRA water recommendation
    pub base_water: f32,

    /// Final water recommendation after all adjustments
    pub final_water: f32,

    /// List of adjustments applied
    pub adjustments: Vec<String>,

    /// Base SRA result
    pub base_result: crate::StepResult,

    /// Crop information (if crop model active)
    pub crop_info: Option<CropWaterRequirements>,
}

impl AdvancedRecommendation {
    /// Get total adjustment amount
    pub fn total_adjustment(&self) -> f32 {
        self.final_water - self.base_water
    }

    /// Check if any adjustments were made
    pub fn has_adjustments(&self) -> bool {
        !self.adjustments.is_empty()
    }

    /// Generate human-readable report
    pub fn report(&self) -> String {
        let mut report = String::new();

        report.push_str(&format!(
            "Base SRA Recommendation: {:.2} L/m²\n",
            self.base_water
        ));

        if self.has_adjustments() {
            report.push_str("\nAdjustments Applied:\n");
            for adj in &self.adjustments {
                report.push_str(&format!("  • {}\n", adj));
            }
        }

        report.push_str(&format!(
            "\n→ Final Recommendation: {:.2} L/m²\n",
            self.final_water
        ));

        if let Some(crop_info) = &self.crop_info {
            report.push_str(&format!(
                "\nCrop Requirements (NPK): N={:.0}, P={:.0}, K={:.0} kg/ha\n",
                crop_info.npk_requirements.0,
                crop_info.npk_requirements.1,
                crop_info.npk_requirements.2,
            ));
        }

        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_advanced_config_default() {
        let config = AdvancedConfig::default();
        assert!(config.enable_crop_models);
        assert!(config.enable_multi_field);
        assert!(!config.enable_weather);
    }

    #[test]
    fn test_advanced_engine_creation() {
        let engine_cfg = crate::EngineConfig::default();
        let noise_cfg = crate::NoiseConfig::default();
        let sim_cfg = crate::SimulationConfig::default();
        let adv_cfg = AdvancedConfig::default();

        let engine = AdvancedSraEngine::new(engine_cfg, noise_cfg, sim_cfg, adv_cfg);
        assert!(engine.crop_model.is_none());
    }

    #[test]
    fn test_crop_setting() {
        let engine_cfg = crate::EngineConfig::default();
        let noise_cfg = crate::NoiseConfig::default();
        let sim_cfg = crate::SimulationConfig::default();
        let adv_cfg = AdvancedConfig::default();

        let mut engine = AdvancedSraEngine::new(engine_cfg, noise_cfg, sim_cfg, adv_cfg);
        engine.set_crop(CropType::Wheat, 30);

        assert!(engine.crop_model.is_some());

        engine.clear_crop();
        assert!(engine.crop_model.is_none());
    }

    #[tokio::test]
    async fn test_basic_recommendation() {
        let engine_cfg = crate::EngineConfig::default();
        let noise_cfg = crate::NoiseConfig::default();
        let sim_cfg = crate::SimulationConfig::default();
        let adv_cfg = AdvancedConfig {
            enable_weather: false, // Disable for test
            ..Default::default()
        };

        let mut engine = AdvancedSraEngine::new(engine_cfg, noise_cfg, sim_cfg, adv_cfg);
        engine.set_crop(CropType::Tomato, 50);

        let reading = crate::SoilReading::default();
        let recommendation = engine.recommend_water(&reading, None, None).await.unwrap();

        assert!(recommendation.final_water > 0.0);
        assert!(recommendation.has_adjustments());
    }
}
