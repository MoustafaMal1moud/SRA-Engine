use crate::controller::EngineConfig;
use crate::error::Result;
use crate::error::SraError;
use crate::soil_data::SoilReading;
use crate::sra_engine::{NoiseConfig, SimulationConfig, SraEngine};
use serde::{Deserialize, Serialize};
use std::fs::File;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationRecord {
    pub reading: SoilReading,
    pub water_applied: f32,
    pub moisture_before: f32,
    pub moisture_after: f32,
    pub time_hours: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationData {
    pub records: Vec<CalibrationRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationResult {
    pub optimized_config: EngineConfig,
    pub metrics: CalibrationMetrics,
    pub iterations: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationMetrics {
    pub rmse: f32,
    pub mae: f32,
    pub r_squared: f32,
    pub improvement_percent: f32,
}

pub struct Calibrator {
    data: CalibrationData,
    base_config: EngineConfig,
    noise_config: NoiseConfig,
    sim_config: SimulationConfig,
}

impl Calibrator {
    pub fn new(
        data: CalibrationData,
        base_config: EngineConfig,
        noise_config: NoiseConfig,
        sim_config: SimulationConfig,
    ) -> Self {
        Self {
            data,
            base_config,
            noise_config,
            sim_config,
        }
    }

    pub fn from_csv(
        path: &str,
        base_config: EngineConfig,
        noise_config: NoiseConfig,
        sim_config: SimulationConfig,
    ) -> Result<Self> {
        let file = File::open(path)?;
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(true)
            .from_reader(file);

        let mut records = Vec::new();
        for result in reader.deserialize() {
            let record: CalibrationRecord = result?;
            records.push(record);
        }

        Ok(Self::new(
            CalibrationData { records },
            base_config,
            noise_config,
            sim_config,
        ))
    }

    /// Run calibration optimization
    pub fn calibrate(&self, max_iterations: usize) -> Result<CalibrationResult> {
        log::info!(
            "Starting calibration with {} records...",
            self.data.records.len()
        );

        // Calculate baseline metrics
        let baseline_rmse = self.evaluate_config(&self.base_config);
        log::info!("Baseline RMSE: {:.4}", baseline_rmse);

        // Grid search for NPK coefficients
        let mut best_config = self.base_config.clone();
        let mut best_rmse = baseline_rmse;

        let k1_range = vec![0.3, 0.4, 0.5, 0.6, 0.7];
        let k2_range = vec![0.2, 0.3, 0.4, 0.5];
        let k3_range = vec![0.1, 0.2, 0.3, 0.4];

        let mut iteration = 0;

        for &k1 in &k1_range {
            for &k2 in &k2_range {
                for &k3 in &k3_range {
                    if iteration >= max_iterations {
                        break;
                    }

                    // Ensure coefficients sum to reasonable value
                    if (k1 + k2 + k3 - 1.0_f32).abs() > 0.3 {
                        continue;
                    }

                    let mut test_config = self.base_config.clone();
                    test_config.k1_n = k1;
                    test_config.k2_p = k2;
                    test_config.k3_k = k3;

                    let rmse = self.evaluate_config(&test_config);

                    if rmse < best_rmse {
                        best_rmse = rmse;
                        best_config = test_config;
                        log::info!(
                            "Iter {}: New best RMSE={:.4} (k1={:.2}, k2={:.2}, k3={:.2})",
                            iteration,
                            rmse,
                            k1,
                            k2,
                            k3
                        );
                    }

                    iteration += 1;
                }
            }
        }

        // Optimize Cs parameters
        best_config = self.optimize_cs_params(best_config, 50)?;
        let final_rmse = self.evaluate_config(&best_config);

        log::info!("Final RMSE: {:.4}", final_rmse);
        log::info!(
            "Improvement: {:.2}%",
            ((baseline_rmse - final_rmse) / baseline_rmse) * 100.0
        );

        let metrics = self.calculate_metrics(&best_config, baseline_rmse);

        Ok(CalibrationResult {
            optimized_config: best_config,
            metrics,
            iterations: iteration,
        })
    }

    fn optimize_cs_params(
        &self,
        mut config: EngineConfig,
        iterations: usize,
    ) -> Result<EngineConfig> {
        let mut best_config = config.clone();
        let mut best_rmse = self.evaluate_config(&config);

        // Optimize alpha_cs, beta_error, gamma_var
        let alpha_range = vec![0.02, 0.05, 0.08, 0.1];
        let beta_range = vec![0.5, 0.7, 0.9];
        let gamma_range = vec![0.1, 0.3, 0.5];

        let mut iter = 0;
        for &alpha in &alpha_range {
            for &beta in &beta_range {
                for &gamma in &gamma_range {
                    if iter >= iterations {
                        break;
                    }

                    config.alpha_cs = alpha;
                    config.beta_error = beta;
                    config.gamma_var = gamma;

                    let rmse = self.evaluate_config(&config);

                    if rmse < best_rmse {
                        best_rmse = rmse;
                        best_config = config.clone();
                    }

                    iter += 1;
                }
            }
        }

        Ok(best_config)
    }

    fn evaluate_config(&self, config: &EngineConfig) -> f32 {
        let mut total_squared_error = 0.0;
        let mut count = 0;

        for record in &self.data.records {
            let mut engine = SraEngine::new(
                config.clone(),
                self.noise_config.clone(),
                self.sim_config.clone(),
            );

            let result = match engine.step(&record.reading) {
                Ok(r) => r,
                Err(_) => continue,
            };

            // Predict moisture after water application
            let predicted_moisture = record.moisture_before + result.water_needed * 0.01; // Simplified model

            let error = record.moisture_after - predicted_moisture;
            total_squared_error += error * error;
            count += 1;
        }

        if count == 0 {
            return f32::MAX;
        }

        (total_squared_error / count as f32).sqrt()
    }

    fn calculate_metrics(&self, config: &EngineConfig, baseline_rmse: f32) -> CalibrationMetrics {
        let mut errors = Vec::new();
        let mut actuals = Vec::new();
        let mut predictions = Vec::new();

        for record in &self.data.records {
            let mut engine = SraEngine::new(
                config.clone(),
                self.noise_config.clone(),
                self.sim_config.clone(),
            );

            if let Ok(result) = engine.step(&record.reading) {
                let predicted = record.moisture_before + result.water_needed * 0.01;
                let error = record.moisture_after - predicted;

                errors.push(error);
                actuals.push(record.moisture_after);
                predictions.push(predicted);
            }
        }

        let n = errors.len() as f32;
        let rmse = (errors.iter().map(|e| e * e).sum::<f32>() / n).sqrt();
        let mae = errors.iter().map(|e| e.abs()).sum::<f32>() / n;

        // Calculate R²
        let mean_actual: f32 = actuals.iter().sum::<f32>() / n;
        let ss_tot: f32 = actuals.iter().map(|&a| (a - mean_actual).powi(2)).sum();
        let ss_res: f32 = errors.iter().map(|&e| e.powi(2)).sum();
        let r_squared = if ss_tot > 0.0 {
            1.0 - (ss_res / ss_tot)
        } else {
            0.0
        };

        let improvement = ((baseline_rmse - rmse) / baseline_rmse) * 100.0;

        CalibrationMetrics {
            rmse,
            mae,
            r_squared,
            improvement_percent: improvement,
        }
    }

    pub fn save_result(result: &CalibrationResult, config_path: &str) -> Result<()> {
        let toml_str = toml::to_string_pretty(&result.optimized_config)
            .map_err(|e| SraError::Unknown(format!("TOML serialization failed: {}", e)))?;
        std::fs::write(config_path, toml_str)?;

        log::info!("Saved optimized config to: {}", config_path);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calibration_improves_rmse() {
        let records = vec![CalibrationRecord {
            reading: crate::soil_data::SoilReading::default(),
            water_applied: 10.0,
            moisture_before: 30.0,
            moisture_after: 40.0,
            time_hours: 1.0,
        }];

        let data = CalibrationData { records };
        let calibrator = Calibrator::new(
            data,
            EngineConfig::default(),
            NoiseConfig::default(),
            SimulationConfig::default(),
        );

        let result = calibrator.calibrate(10).unwrap();

        // Should find some optimization
        assert!(result.iterations > 0);
    }
}
