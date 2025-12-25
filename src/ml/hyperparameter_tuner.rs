use crate::controller::EngineConfig;
use crate::error::Result;
use crate::soil_data::SoilReading;
use crate::sra_engine::{NoiseConfig, SimulationConfig, SraEngine};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TuningResult {
    pub best_config: EngineConfig,
    pub best_score: f32,
    pub iterations: usize,
    pub parameter_history: Vec<(EngineConfig, f32)>,
}

#[derive(Debug, Clone)]
pub enum OptimizationMetric {
    RMSE,
    MAE,
    WaterEfficiency,
    Combined, // Weighted combination
}

pub struct HyperparameterTuner {
    validation_data: Vec<(SoilReading, f32)>, // (reading, actual_moisture_after)
    metric: OptimizationMetric,
    noise_cfg: NoiseConfig,
    sim_cfg: SimulationConfig,
}

impl HyperparameterTuner {
    pub fn new(
        validation_data: Vec<(SoilReading, f32)>,
        metric: OptimizationMetric,
        noise_cfg: NoiseConfig,
        sim_cfg: SimulationConfig,
    ) -> Self {
        Self {
            validation_data,
            metric,
            noise_cfg,
            sim_cfg,
        }
    }

    /// Bayesian-inspired optimization with grid search
    pub fn optimize(&self, base_config: EngineConfig, iterations: usize) -> Result<TuningResult> {
        log::info!("Starting hyperparameter optimization...");
        log::info!("Validation samples: {}", self.validation_data.len());
        log::info!("Metric: {:?}", self.metric);

        let mut best_config = base_config.clone();
        let mut best_score = self.evaluate_config(&base_config)?;
        let mut history = vec![(base_config.clone(), best_score)];

        log::info!("Baseline score: {:.4}", best_score);

        // Define parameter ranges
        let alpha_cs_range = vec![0.01, 0.02, 0.05, 0.08, 0.1, 0.15];
        let beta_error_range = vec![0.3, 0.5, 0.7, 0.9, 1.0];
        let gamma_var_range = vec![0.0, 0.1, 0.3, 0.5, 0.7];
        let delta_range = vec![0.0, 0.05, 0.1, 0.15, 0.2];
        let beta_smooth_range = vec![0.1, 0.2, 0.3, 0.5];

        let mut iter = 0;

        // Phase 1: Grid search on Cs parameters
        log::info!("Phase 1: Optimizing Cs adaptation parameters...");
        for &alpha in &alpha_cs_range {
            for &beta in &beta_error_range {
                for &gamma in &gamma_var_range {
                    if iter >= iterations / 2 {
                        break;
                    }

                    let mut test_config = best_config.clone();
                    test_config.alpha_cs = alpha;
                    test_config.beta_error = beta;
                    test_config.gamma_var = gamma;

                    let score = self.evaluate_config(&test_config)?;
                    history.push((test_config.clone(), score));

                    if score < best_score {
                        best_score = score;
                        best_config = test_config;
                        log::info!(
                            "Iter {}: New best score={:.4} (α={:.3}, β={:.2}, γ={:.2})",
                            iter,
                            score,
                            alpha,
                            beta,
                            gamma
                        );
                    }

                    iter += 1;
                }
            }
        }

        // Phase 2: Fine-tune delta and smoothing
        log::info!("Phase 2: Fine-tuning stability parameters...");
        for &delta in &delta_range {
            for &smooth in &beta_smooth_range {
                if iter >= iterations {
                    break;
                }

                let mut test_config = best_config.clone();
                test_config.delta = delta;
                test_config.beta_smooth = smooth;

                let score = self.evaluate_config(&test_config)?;
                history.push((test_config.clone(), score));

                if score < best_score {
                    best_score = score;
                    best_config = test_config;
                    log::info!(
                        "Iter {}: New best score={:.4} (δ={:.2}, smooth={:.2})",
                        iter,
                        score,
                        delta,
                        smooth
                    );
                }

                iter += 1;
            }
        }

        log::info!("Optimization complete!");
        log::info!(
            "Best score: {:.4} (improvement: {:.2}%)",
            best_score,
            ((history[0].1 - best_score) / history[0].1) * 100.0
        );

        Ok(TuningResult {
            best_config,
            best_score,
            iterations: iter,
            parameter_history: history,
        })
    }

    /// Evaluate configuration on validation data
    fn evaluate_config(&self, config: &EngineConfig) -> Result<f32> {
        let mut errors = Vec::new();
        let mut water_used = Vec::new();

        for (reading, actual_moisture) in &self.validation_data {
            let mut engine =
                SraEngine::new(config.clone(), self.noise_cfg.clone(), self.sim_cfg.clone());

            let result = engine.step(reading)?;

            // Simple moisture prediction
            let predicted_moisture = reading.moisture + result.water_needed * 0.01;
            let error = actual_moisture - predicted_moisture;

            errors.push(error);
            water_used.push(result.water_needed);
        }

        // Calculate score based on metric
        let score = match self.metric {
            OptimizationMetric::RMSE => {
                let mse = errors.iter().map(|e| e * e).sum::<f32>() / errors.len() as f32;
                mse.sqrt()
            }
            OptimizationMetric::MAE => {
                errors.iter().map(|e| e.abs()).sum::<f32>() / errors.len() as f32
            }
            OptimizationMetric::WaterEfficiency => {
                let avg_water = water_used.iter().sum::<f32>() / water_used.len() as f32;
                // Want to minimize water while maintaining accuracy
                let mae = errors.iter().map(|e| e.abs()).sum::<f32>() / errors.len() as f32;
                mae + avg_water * 0.1
            }
            OptimizationMetric::Combined => {
                let rmse = {
                    let mse = errors.iter().map(|e| e * e).sum::<f32>() / errors.len() as f32;
                    mse.sqrt()
                };
                let avg_water = water_used.iter().sum::<f32>() / water_used.len() as f32;
                // Weighted combination
                0.7 * rmse + 0.3 * (avg_water / 10.0)
            }
        };

        Ok(score)
    }

    /// Generate report
    pub fn generate_report(&self, result: &TuningResult) -> String {
        let mut report = String::new();

        report.push_str("\n╔════════════════════════════════════════════════════════╗\n");
        report.push_str("║       Hyperparameter Optimization Report              ║\n");
        report.push_str("╚════════════════════════════════════════════════════════╝\n\n");

        report.push_str("📊 Optimization Summary:\n");
        report.push_str(&format!("   • Iterations:     {}\n", result.iterations));
        report.push_str(&format!("   • Best Score:     {:.4}\n", result.best_score));
        report.push_str(&format!(
            "   • Initial Score:  {:.4}\n",
            result.parameter_history[0].1
        ));

        let improvement = ((result.parameter_history[0].1 - result.best_score)
            / result.parameter_history[0].1)
            * 100.0;
        report.push_str(&format!("   • Improvement:    {:.2}%\n\n", improvement));

        report.push_str("⚙️  Optimized Parameters:\n");
        report.push_str(&format!(
            "   • alpha_cs:       {:.4}\n",
            result.best_config.alpha_cs
        ));
        report.push_str(&format!(
            "   • beta_error:     {:.4}\n",
            result.best_config.beta_error
        ));
        report.push_str(&format!(
            "   • gamma_var:      {:.4}\n",
            result.best_config.gamma_var
        ));
        report.push_str(&format!(
            "   • delta:          {:.4}\n",
            result.best_config.delta
        ));
        report.push_str(&format!(
            "   • beta_smooth:    {:.4}\n",
            result.best_config.beta_smooth
        ));

        report.push_str("\n📈 Top 5 Configurations:\n");
        let mut sorted = result.parameter_history.clone();
        sorted.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());

        for (i, (cfg, score)) in sorted.iter().take(5).enumerate() {
            report.push_str(&format!(
                "   {}. Score={:.4} (α={:.3}, β={:.2}, γ={:.2})\n",
                i + 1,
                score,
                cfg.alpha_cs,
                cfg.beta_error,
                cfg.gamma_var
            ));
        }

        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hyperparameter_tuning() {
        // Generate validation data
        let mut validation_data = Vec::new();
        for i in 0..5 {
            let reading = SoilReading {
                salinity: 0.5 + i as f32 * 0.1,
                n: 10.0 + i as f32 * 2.0,
                moisture: 30.0 + i as f32 * 3.0,
                ..Default::default()
            };
            let actual_moisture = reading.moisture + 8.0; // Simulated result
            validation_data.push((reading, actual_moisture));
        }

        let tuner = HyperparameterTuner::new(
            validation_data,
            OptimizationMetric::RMSE,
            NoiseConfig::default(),
            SimulationConfig::default(),
        );

        let result = tuner.optimize(EngineConfig::default(), 10).unwrap();

        assert!(result.iterations > 0);
        assert!(result.best_score > 0.0);
    }
}
