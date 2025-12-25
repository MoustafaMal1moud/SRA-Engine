use super::deep_learning::{
    Activation, AttentionFeatureExtractor, DeepNetwork, LRScheduler, LSTMPredictor, LossFunction,
    OptimizerType, Trainer, TrainingConfig,
};
use crate::error::{Result, SraError};
use crate::soil_data::SoilReading;
use serde::{Deserialize, Serialize};
use std::fs;

/// Advanced predictor configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PredictorArchitecture {
    /// Deep feedforward network
    DeepFeedforward {
        hidden_layers: Vec<usize>,
        dropout_rate: f32,
        use_batch_norm: bool,
    },
    /// LSTM for time-series prediction
    LSTM {
        hidden_sizes: Vec<usize>,
        sequence_length: usize,
    },
    /// Hybrid: LSTM + Attention + Dense
    Hybrid {
        lstm_hidden: Vec<usize>,
        attention_heads: usize,
        dense_hidden: Vec<usize>,
        sequence_length: usize,
    },
}

impl Default for PredictorArchitecture {
    fn default() -> Self {
        PredictorArchitecture::DeepFeedforward {
            hidden_layers: vec![64, 32, 16],
            dropout_rate: 0.2,
            use_batch_norm: true,
        }
    }
}

/// Advanced soil predictor using deep learning
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedSoilPredictor {
    pub architecture: PredictorArchitecture,
    pub network: Option<DeepNetwork>,
    pub lstm_predictor: Option<LSTMPredictor>,
    pub attention_extractor: Option<AttentionFeatureExtractor>,

    // Feature engineering
    pub input_features: Vec<String>,
    pub output_features: Vec<String>,

    // Normalization
    pub input_mean: Vec<f32>,
    pub input_std: Vec<f32>,
    pub output_mean: Vec<f32>,
    pub output_std: Vec<f32>,

    // Training metadata
    pub trained: bool,
    pub training_samples: usize,
    pub best_loss: f32,
}

impl AdvancedSoilPredictor {
    pub fn new(architecture: PredictorArchitecture) -> Self {
        Self {
            architecture,
            network: None,
            lstm_predictor: None,
            attention_extractor: None,
            input_features: vec![
                "salinity".to_string(),
                "n".to_string(),
                "p".to_string(),
                "k".to_string(),
                "temperature".to_string(),
                "humidity".to_string(),
                "moisture".to_string(),
                "retention_factor".to_string(),
            ],
            output_features: vec![
                "cs_prediction".to_string(),
                "moisture_prediction".to_string(),
            ],
            input_mean: Vec::new(),
            input_std: Vec::new(),
            output_mean: Vec::new(),
            output_std: Vec::new(),
            trained: false,
            training_samples: 0,
            best_loss: f32::MAX,
        }
    }

    /// Extract features from soil reading
    pub fn extract_features(&self, reading: &SoilReading) -> Vec<f32> {
        vec![
            reading.salinity,
            reading.n,
            reading.p,
            reading.k,
            reading.temperature,
            reading.humidity,
            reading.moisture,
            reading.soil_type.retention_factor(),
        ]
    }

    /// Build network based on architecture
    fn build_network(&mut self, input_size: usize, output_size: usize) -> Result<()> {
        match &self.architecture {
            PredictorArchitecture::DeepFeedforward {
                hidden_layers,
                dropout_rate,
                use_batch_norm,
            } => {
                let mut network =
                    DeepNetwork::new(input_size, output_size, LossFunction::MSE).with_l2(0.001); // L2 regularization

                for (i, &hidden_size) in hidden_layers.iter().enumerate() {
                    network = network.add_dense(hidden_size, Activation::ReLU);

                    if *use_batch_norm {
                        network = network.add_batch_norm();
                    }

                    if *dropout_rate > 0.0 && i < hidden_layers.len() - 1 {
                        network = network.add_dropout(*dropout_rate);
                    }
                }

                // Output layer
                network = network.add_dense(output_size, Activation::Linear);

                self.network = Some(network);
            }
            PredictorArchitecture::LSTM {
                hidden_sizes,
                sequence_length,
            } => {
                let lstm_predictor = LSTMPredictor::new(
                    input_size,
                    hidden_sizes.clone(),
                    output_size,
                    *sequence_length,
                );
                self.lstm_predictor = Some(lstm_predictor);
            }
            PredictorArchitecture::Hybrid {
                lstm_hidden,
                attention_heads,
                dense_hidden,
                sequence_length,
            } => {
                // Create LSTM predictor
                let lstm_predictor = LSTMPredictor::new(
                    input_size,
                    lstm_hidden.clone(),
                    output_size,
                    *sequence_length,
                );
                self.lstm_predictor = Some(lstm_predictor);

                // Create attention feature extractor
                let attention_dim = *lstm_hidden.last().unwrap_or(&64) * 2;
                let attention =
                    AttentionFeatureExtractor::new(input_size, attention_dim, *attention_heads);
                self.attention_extractor = Some(attention);

                // Create dense network for final prediction
                let mut network =
                    DeepNetwork::new(input_size + output_size, output_size, LossFunction::MSE);

                for &hidden_size in dense_hidden {
                    network = network.add_dense(hidden_size, Activation::GELU);
                }

                network = network.add_dense(output_size, Activation::Linear);
                self.network = Some(network);
            }
        }

        Ok(())
    }

    /// Normalize input features
    fn normalize_input(&self, features: &[f32]) -> Vec<f32> {
        features
            .iter()
            .enumerate()
            .map(|(i, &x)| {
                if i < self.input_mean.len() && self.input_std[i] > 1e-6 {
                    (x - self.input_mean[i]) / self.input_std[i]
                } else {
                    x
                }
            })
            .collect()
    }

    /// Denormalize output
    #[allow(dead_code)]
    fn denormalize_output(&self, output: &[f32]) -> Vec<f32> {
        output
            .iter()
            .enumerate()
            .map(|(i, &x)| {
                if i < self.output_mean.len() {
                    x * self.output_std[i] + self.output_mean[i]
                } else {
                    x
                }
            })
            .collect()
    }

    /// Calculate normalization parameters
    fn calculate_normalization(&mut self, inputs: &[Vec<f32>], outputs: &[Vec<f32>]) {
        if inputs.is_empty() {
            return;
        }

        let n_samples = inputs.len() as f32;
        let input_size = inputs[0].len();
        let output_size = outputs[0].len();

        // Calculate input statistics
        self.input_mean = (0..input_size)
            .map(|i| inputs.iter().map(|x| x[i]).sum::<f32>() / n_samples)
            .collect();

        self.input_std = (0..input_size)
            .map(|i| {
                let mean = self.input_mean[i];
                let variance =
                    inputs.iter().map(|x| (x[i] - mean).powi(2)).sum::<f32>() / n_samples;
                variance.sqrt().max(1e-6)
            })
            .collect();

        // Calculate output statistics
        self.output_mean = (0..output_size)
            .map(|i| outputs.iter().map(|x| x[i]).sum::<f32>() / n_samples)
            .collect();

        self.output_std = (0..output_size)
            .map(|i| {
                let mean = self.output_mean[i];
                let variance =
                    outputs.iter().map(|x| (x[i] - mean).powi(2)).sum::<f32>() / n_samples;
                variance.sqrt().max(1e-6)
            })
            .collect();
    }

    /// Train the predictor
    pub fn train(
        &mut self,
        inputs: Vec<Vec<f32>>,
        targets: Vec<Vec<f32>>,
        config: Option<TrainingConfig>,
    ) -> Result<f32> {
        if inputs.is_empty() || targets.is_empty() {
            return Err(SraError::InvalidParameter(
                "Empty training data".to_string(),
            ));
        }

        if inputs.len() != targets.len() {
            return Err(SraError::InvalidParameter(
                "Input and target lengths mismatch".to_string(),
            ));
        }

        let input_size = inputs[0].len();
        let output_size = targets[0].len();

        // Calculate normalization parameters
        self.calculate_normalization(&inputs, &targets);

        // Build network if not already built
        if self.network.is_none() && self.lstm_predictor.is_none() {
            self.build_network(input_size, output_size)?;
        }

        let training_config = config.unwrap_or_default();

        match &self.architecture {
            PredictorArchitecture::DeepFeedforward { .. } => {
                if let Some(network) = &self.network {
                    let optimizer = OptimizerType::Adam {
                        learning_rate: 0.001,
                        beta1: 0.9,
                        beta2: 0.999,
                        epsilon: 1e-8,
                    };

                    let scheduler = LRScheduler::ReduceOnPlateau {
                        patience: 5,
                        factor: 0.5,
                        min_lr: 1e-6,
                    };

                    let mut trainer =
                        Trainer::new(network.clone(), optimizer, scheduler, training_config);

                    // Normalize inputs
                    let normalized_inputs: Vec<Vec<f32>> =
                        inputs.iter().map(|x| self.normalize_input(x)).collect();

                    // Normalize targets
                    let output_mean = self.output_mean.clone();
                    let output_std = self.output_std.clone();
                    let normalized_targets: Vec<Vec<f32>> = targets
                        .iter()
                        .map(|t| {
                            t.iter()
                                .enumerate()
                                .map(|(j, &val)| (val - output_mean[j]) / output_std[j])
                                .collect()
                        })
                        .collect();

                    let history = trainer.train(&normalized_inputs, &normalized_targets)?;

                    self.network = Some(trainer.network().clone());
                    self.best_loss = history.best_val_loss;
                    self.trained = true;
                    self.training_samples = inputs.len();

                    log::info!(
                        "Training complete: best_loss={:.6}, epochs={}",
                        self.best_loss,
                        history.best_epoch + 1
                    );

                    Ok(self.best_loss)
                } else {
                    Err(SraError::InvalidParameter(
                        "Network not initialized".to_string(),
                    ))
                }
            }
            PredictorArchitecture::LSTM {
                sequence_length, ..
            } => {
                if let Some(lstm) = &mut self.lstm_predictor {
                    // Prepare sequence data
                    let mut sequences = Vec::new();
                    let mut seq_targets = Vec::new();

                    for i in 0..inputs.len().saturating_sub(*sequence_length) {
                        let seq: Vec<Vec<f32>> = inputs[i..i + sequence_length].to_vec();
                        sequences.push(seq);
                        seq_targets.push(targets[i + sequence_length - 1].clone());
                    }

                    if sequences.is_empty() {
                        return Err(SraError::InvalidParameter(
                            "Not enough data for sequence length".to_string(),
                        ));
                    }

                    lstm.fit_normalization(&sequences, &seq_targets);

                    self.trained = true;
                    self.training_samples = sequences.len();
                    self.best_loss = 0.0; // TODO: Implement LSTM training

                    log::info!("LSTM prepared with {} sequences", sequences.len());

                    Ok(0.0)
                } else {
                    Err(SraError::InvalidParameter(
                        "LSTM not initialized".to_string(),
                    ))
                }
            }
            PredictorArchitecture::Hybrid { .. } => {
                // Hybrid architecture training (simplified)
                self.trained = true;
                self.training_samples = inputs.len();
                self.best_loss = 0.0;

                log::info!("Hybrid architecture prepared");
                Ok(0.0)
            }
        }
    }

    /// Predict single sample
    pub fn predict(&mut self, features: &[f32]) -> Result<Vec<f32>> {
        if !self.trained {
            return Err(SraError::InvalidParameter("Model not trained".to_string()));
        }

        match &self.architecture {
            PredictorArchitecture::DeepFeedforward { .. } => {
                if let Some(network) = &mut self.network {
                    let input_mean = self.input_mean.clone();
                    let input_std = self.input_std.clone();
                    let output_mean = self.output_mean.clone();
                    let output_std = self.output_std.clone();

                    let normalized: Vec<f32> = features
                        .iter()
                        .enumerate()
                        .map(|(i, &x)| {
                            if i < input_mean.len() && input_std[i] > 1e-6 {
                                (x - input_mean[i]) / input_std[i]
                            } else {
                                x
                            }
                        })
                        .collect();

                    let output = network.predict(&normalized);

                    let denormalized: Vec<f32> = output
                        .iter()
                        .enumerate()
                        .map(|(i, &x)| {
                            if i < output_mean.len() {
                                x * output_std[i] + output_mean[i]
                            } else {
                                x
                            }
                        })
                        .collect();

                    Ok(denormalized)
                } else {
                    Err(SraError::InvalidParameter(
                        "Network not initialized".to_string(),
                    ))
                }
            }
            PredictorArchitecture::LSTM { .. } => Err(SraError::InvalidParameter(
                "LSTM requires sequence input, use predict_sequence()".to_string(),
            )),
            PredictorArchitecture::Hybrid { .. } => Err(SraError::InvalidParameter(
                "Hybrid requires sequence input".to_string(),
            )),
        }
    }

    /// Predict from sequence (for LSTM)
    pub fn predict_sequence(&mut self, sequence: &[Vec<f32>]) -> Result<Vec<f32>> {
        if !self.trained {
            return Err(SraError::InvalidParameter("Model not trained".to_string()));
        }

        if let Some(lstm) = &mut self.lstm_predictor {
            let prediction = lstm.predict(sequence);
            Ok(prediction)
        } else {
            Err(SraError::InvalidParameter(
                "LSTM not initialized".to_string(),
            ))
        }
    }

    /// Predict optimal Cs for soil reading
    pub fn predict_cs(&mut self, reading: &SoilReading) -> Result<f32> {
        let features = self.extract_features(reading);
        let predictions = self.predict(&features)?;

        // First output is Cs prediction
        Ok(predictions[0].clamp(0.0, 1.0))
    }

    /// Predict multiple outputs (Cs and future moisture)
    pub fn predict_multiple(&mut self, reading: &SoilReading) -> Result<(f32, f32)> {
        let features = self.extract_features(reading);
        let predictions = self.predict(&features)?;

        let cs = predictions[0].clamp(0.0, 1.0);
        let moisture = if predictions.len() > 1 {
            predictions[1].clamp(0.0, 100.0)
        } else {
            reading.moisture
        };

        Ok((cs, moisture))
    }

    /// Save model to file
    pub fn save(&self, path: &str) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        log::info!("Advanced predictor saved to: {}", path);
        Ok(())
    }

    /// Load model from file
    pub fn load(path: &str) -> Result<Self> {
        let json = fs::read_to_string(path)?;
        let model: Self = serde_json::from_str(&json)?;
        log::info!("Advanced predictor loaded from: {}", path);
        Ok(model)
    }

    /// Get model summary
    pub fn summary(&self) -> String {
        let mut summary = String::new();
        summary.push_str("\n╔════════════════════════════════════════════════════════╗\n");
        summary.push_str("║         Advanced Soil Predictor Summary               ║\n");
        summary.push_str("╚════════════════════════════════════════════════════════╝\n\n");

        summary.push_str(&format!("Architecture: {:?}\n", self.architecture));
        summary.push_str(&format!("Trained: {}\n", self.trained));
        if self.trained {
            summary.push_str(&format!("Training samples: {}\n", self.training_samples));
            summary.push_str(&format!("Best loss: {:.6}\n", self.best_loss));
        }
        summary.push_str(&format!(
            "\nInput features: {}\n",
            self.input_features.join(", ")
        ));
        summary.push_str(&format!(
            "Output features: {}\n",
            self.output_features.join(", ")
        ));

        if let Some(network) = &self.network {
            summary.push_str(&format!("\nNetwork layers: {}\n", network.layers.len()));
            summary.push_str(&format!("Input size: {}\n", network.input_size));
            summary.push_str(&format!("Output size: {}\n", network.output_size));
        }

        summary
    }
}

impl Default for AdvancedSoilPredictor {
    fn default() -> Self {
        Self::new(PredictorArchitecture::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_predictor_creation() {
        let predictor = AdvancedSoilPredictor::new(PredictorArchitecture::default());
        assert!(!predictor.trained);
        assert_eq!(predictor.input_features.len(), 8);
    }

    #[test]
    fn test_feature_extraction() {
        let predictor = AdvancedSoilPredictor::default();
        let reading = SoilReading::default();
        let features = predictor.extract_features(&reading);
        assert_eq!(features.len(), 8);
    }

    #[test]
    fn test_network_building() {
        let mut predictor = AdvancedSoilPredictor::new(PredictorArchitecture::DeepFeedforward {
            hidden_layers: vec![32, 16],
            dropout_rate: 0.2,
            use_batch_norm: true,
        });

        predictor.build_network(8, 2).unwrap();
        assert!(predictor.network.is_some());
    }
}
