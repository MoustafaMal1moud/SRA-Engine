use crate::controller::{AdaptiveController, EngineConfig};
use crate::error::Result;
use crate::soil_data::SoilReading;
use chrono::{DateTime, Utc};
use rand_distr::{Distribution, Normal};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoiseConfig {
    pub sin_freq: f32,
    pub sin_amp: f32,
    pub gauss_sigma: f32,
}

impl Default for NoiseConfig {
    fn default() -> Self {
        Self {
            sin_freq: 0.1,
            sin_amp: 0.2,
            gauss_sigma: 0.03,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationConfig {
    pub steps: usize,
    pub salinity_penalty: f32,
    pub base_target_moisture: f32,
    pub time_step_hours: f32,
}

impl Default for SimulationConfig {
    fn default() -> Self {
        Self {
            steps: 500,
            salinity_penalty: 0.05,
            base_target_moisture: 0.5,
            time_step_hours: 1.0,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EngineState {
    pub cs: f32,
    pub variance: f32,
    pub last_step: usize,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StepResult {
    pub step: usize,
    pub timestamp: DateTime<Utc>,
    pub reading: SoilReading,
    pub n_component: f32,
    pub r_component: f32,
    pub cs: f32,
    pub water_needed: f32,
    pub error: f32,
    pub variance: f32,
    pub target_moisture: f32,
}

pub struct SraEngine {
    controller: AdaptiveController,
    noise_cfg: NoiseConfig,
    sim_cfg: SimulationConfig,
    step: usize,
}

impl SraEngine {
    pub fn new(
        engine_cfg: EngineConfig,
        noise_cfg: NoiseConfig,
        sim_cfg: SimulationConfig,
    ) -> Self {
        let controller = AdaptiveController::new(engine_cfg.init_cs, engine_cfg.seed, engine_cfg);

        Self {
            controller,
            noise_cfg,
            sim_cfg,
            step: 0,
        }
    }

    /// Compute deterministic component N
    pub fn compute_n(&self, reading: &SoilReading) -> f32 {
        let cfg = &self.controller.cfg;

        // Base NPK contribution
        let base = cfg.k1_n * reading.n + cfg.k2_p * reading.p + cfg.k3_k * reading.k;

        // Salinity penalty
        let salinity_factor = (1.0 - reading.salinity * self.sim_cfg.salinity_penalty).max(0.0);

        // Soil type retention factor
        let retention = reading.soil_type.retention_factor();

        base * salinity_factor * retention
    }

    /// Compute structured random component R
    pub fn compute_r(&mut self, n: f32, step: usize) -> f32 {
        let rng = self.controller.get_rng();

        // Sinusoidal component
        let sin_component = (step as f32 * self.noise_cfg.sin_freq).sin() * self.noise_cfg.sin_amp;

        // Gaussian noise component
        let normal = Normal::new(0.0, self.noise_cfg.gauss_sigma)
            .expect("Invalid normal distribution parameters");
        let gauss_component = normal.sample(rng);

        // Structured randomness: R = N * (1 + sin + gauss)
        n * (1.0 + sin_component + gauss_component)
    }

    /// Compute target moisture based on humidity
    pub fn compute_target_moisture(&self, humidity: f32) -> f32 {
        let base = self.sim_cfg.base_target_moisture;
        // Adjust target based on humidity: lower humidity -> higher target
        base * (1.0 + 0.05 * (humidity - 50.0) / 50.0)
    }

    /// Process one step
    pub fn step(&mut self, reading: &SoilReading) -> Result<StepResult> {
        let timestamp = Utc::now();

        // Compute N component
        let n = self.compute_n(reading);

        // Compute R component
        let r = self.compute_r(n, self.step);

        // Get current Cs
        let cs = self.controller.get_cs();

        // Compute water needed: (1-Cs)*N + Cs*R
        let water_needed = (1.0 - cs) * n + cs * r;

        // Compute target moisture
        let target_moisture = self.compute_target_moisture(reading.humidity);

        // Predict moisture change (simplified model)
        let predicted_moisture = reading.moisture + water_needed * 0.01;

        // Compute error for controller update
        let error = target_moisture - predicted_moisture;

        // Update controller
        self.controller.update(error);

        // Get updated variance
        let variance = self.controller.get_variance();

        self.step += 1;

        Ok(StepResult {
            step: self.step,
            timestamp,
            reading: reading.clone(),
            n_component: n,
            r_component: r,
            cs,
            water_needed,
            error,
            variance,
            target_moisture,
        })
    }

    pub fn get_step(&self) -> usize {
        self.step
    }

    pub fn get_controller(&self) -> &AdaptiveController {
        &self.controller
    }

    pub fn save_snapshot<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let state = EngineState {
            cs: self.controller.get_cs(),
            variance: self.controller.get_variance(),
            last_step: self.step,
            timestamp: Utc::now(),
        };

        let json = serde_json::to_string_pretty(&state)?;
        fs::write(path, json)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_n() {
        let engine_cfg = EngineConfig::default();
        let noise_cfg = NoiseConfig::default();
        let sim_cfg = SimulationConfig::default();

        let engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);
        let reading = SoilReading::default();

        let n = engine.compute_n(&reading);
        assert!(n > 0.0);
    }

    #[test]
    fn test_compute_r_reproducible() {
        let engine_cfg = EngineConfig::default();
        let noise_cfg = NoiseConfig::default();
        let sim_cfg = SimulationConfig::default();

        let mut engine1 = SraEngine::new(engine_cfg.clone(), noise_cfg.clone(), sim_cfg.clone());
        let mut engine2 = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);

        let n = 10.0;
        let r1 = engine1.compute_r(n, 0);
        let r2 = engine2.compute_r(n, 0);

        assert_eq!(r1, r2); // Should be identical with same seed
    }

    #[test]
    fn test_step_execution() {
        let engine_cfg = EngineConfig::default();
        let noise_cfg = NoiseConfig::default();
        let sim_cfg = SimulationConfig::default();

        let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);
        let reading = SoilReading::default();

        let result = engine.step(&reading).unwrap();
        assert_eq!(result.step, 1);
        assert!(result.water_needed > 0.0);
    }
}
