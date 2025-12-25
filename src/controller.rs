use crate::error::Result;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    pub init_cs: f32,
    pub cs_min: f32,
    pub cs_max: f32,
    pub alpha_cs: f32,
    pub beta_error: f32,
    pub gamma_var: f32,
    pub delta: f32,
    pub beta_smooth: f32,
    pub alpha_var: f32,
    pub cs_mode: String,
    pub state_save_interval: usize,
    pub seed: u64,
    pub k1_n: f32,
    pub k2_p: f32,
    pub k3_k: f32,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            init_cs: 0.4,
            cs_min: 0.05,
            cs_max: 0.9,
            alpha_cs: 0.05,
            beta_error: 0.7,
            gamma_var: 0.3,
            delta: 0.1,
            beta_smooth: 0.2,
            alpha_var: 0.85,
            cs_mode: "slow".to_string(),
            state_save_interval: 10,
            seed: 42,
            k1_n: 0.5,
            k2_p: 0.3,
            k3_k: 0.2,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AdaptiveController {
    cs: f32,
    variance: f32,
    prev_error: f32,
    #[serde(skip)]
    rng: StdRng,
    pub cfg: EngineConfig, // Made public for engine access
    seed: u64,
}

// Custom Deserialize implementation to handle RNG reconstruction
impl<'de> Deserialize<'de> for AdaptiveController {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct AdaptiveControllerData {
            cs: f32,
            variance: f32,
            prev_error: f32,
            cfg: EngineConfig,
            seed: u64,
        }

        let data = AdaptiveControllerData::deserialize(deserializer)?;
        Ok(AdaptiveController {
            cs: data.cs,
            variance: data.variance,
            prev_error: data.prev_error,
            rng: StdRng::seed_from_u64(data.seed),
            cfg: data.cfg,
            seed: data.seed,
        })
    }
}

impl AdaptiveController {
    pub fn new(init_cs: f32, seed: u64, cfg: EngineConfig) -> Self {
        let rng = StdRng::seed_from_u64(seed);
        Self {
            cs: init_cs,
            variance: 0.0,
            prev_error: 0.0,
            rng,
            cfg,
            seed,
        }
    }

    pub fn update(&mut self, error: f32) -> f32 {
        // Update variance using exponential moving average
        let error_sq = error * error;
        self.variance = self.cfg.alpha_var * self.variance + (1.0 - self.cfg.alpha_var) * error_sq;

        // Compute delta Cs based on error magnitude and variance
        let delta_cs = self.cfg.alpha_cs
            * (self.cfg.beta_error * error.abs() + self.cfg.gamma_var * self.variance
                - self.cfg.delta);

        // Update Cs with clamping
        let cs_raw = self.cs + delta_cs;
        let cs_clamped = cs_raw.clamp(self.cfg.cs_min, self.cfg.cs_max);

        // Apply smoothing
        self.cs = (1.0 - self.cfg.beta_smooth) * self.cs + self.cfg.beta_smooth * cs_clamped;

        self.prev_error = error;
        self.cs
    }

    pub fn get_cs(&self) -> f32 {
        self.cs
    }

    pub fn get_variance(&self) -> f32 {
        self.variance
    }

    pub fn get_rng(&mut self) -> &mut StdRng {
        &mut self.rng
    }

    pub fn save_state<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }

    pub fn load_state<P: AsRef<Path>>(path: P) -> Result<Self> {
        let json = fs::read_to_string(path)?;
        let controller: Self = serde_json::from_str(&json)?;
        Ok(controller)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_controller_initialization() {
        let cfg = EngineConfig::default();
        let controller = AdaptiveController::new(0.4, 42, cfg);
        assert_eq!(controller.get_cs(), 0.4);
    }

    #[test]
    fn test_cs_update_bounds() {
        let cfg = EngineConfig::default();
        let mut controller = AdaptiveController::new(0.5, 42, cfg);

        // Large positive error should increase Cs (but stay bounded)
        for _ in 0..100 {
            controller.update(1.0);
        }
        assert!(controller.get_cs() >= 0.05);
        assert!(controller.get_cs() <= 0.9);
    }

    #[test]
    fn test_state_persistence() {
        let cfg = EngineConfig::default();
        let mut controller = AdaptiveController::new(0.4, 42, cfg);

        controller.update(0.1);
        controller.update(0.05);

        let temp_dir = std::env::temp_dir();
        let path = temp_dir.join("test_controller_state.json");
        controller.save_state(&path).unwrap();

        let loaded = AdaptiveController::load_state(&path).unwrap();
        assert_eq!(controller.get_cs(), loaded.get_cs());

        std::fs::remove_file(&path).ok();
    }
}
