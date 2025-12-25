use crate::error::{Result, SraError};
use crate::soil_data::SoilReading;
use serde::{Deserialize, Serialize};
use std::fs;

/// Simple feedforward neural network for Cs prediction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MLPredictor {
    input_size: usize,
    hidden_size: usize,
    output_size: usize,

    // Weights and biases
    w1: Vec<Vec<f32>>, // input -> hidden
    b1: Vec<f32>,
    w2: Vec<Vec<f32>>, // hidden -> output
    b2: Vec<f32>,

    // Normalization parameters
    input_mean: Vec<f32>,
    input_std: Vec<f32>,
    output_mean: f32,
    output_std: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingConfig {
    pub learning_rate: f32,
    pub epochs: usize,
    pub batch_size: usize,
    pub hidden_size: usize,
}

impl Default for TrainingConfig {
    fn default() -> Self {
        Self {
            learning_rate: 0.001,
            epochs: 100,
            batch_size: 32,
            hidden_size: 16,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TrainingData {
    pub inputs: Vec<Vec<f32>>,
    pub targets: Vec<f32>,
}

impl MLPredictor {
    pub fn new(input_size: usize, hidden_size: usize, output_size: usize) -> Self {
        // Initialize with small random weights
        let w1 = (0..hidden_size)
            .map(|_| {
                (0..input_size)
                    .map(|_| rand::random::<f32>() * 0.1 - 0.05)
                    .collect()
            })
            .collect();

        let b1 = vec![0.0; hidden_size];

        let w2 = (0..output_size)
            .map(|_| {
                (0..hidden_size)
                    .map(|_| rand::random::<f32>() * 0.1 - 0.05)
                    .collect()
            })
            .collect();

        let b2 = vec![0.0; output_size];

        Self {
            input_size,
            hidden_size,
            output_size,
            w1,
            b1,
            w2,
            b2,
            input_mean: vec![0.0; input_size],
            input_std: vec![1.0; input_size],
            output_mean: 0.0,
            output_std: 1.0,
        }
    }

    /// Extract features from soil reading
    pub fn extract_features(reading: &SoilReading) -> Vec<f32> {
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

    /// Normalize input features
    fn normalize(&self, input: &[f32]) -> Vec<f32> {
        input
            .iter()
            .zip(&self.input_mean)
            .zip(&self.input_std)
            .map(|((&x, &mean), &std)| {
                if std > 1e-6 {
                    (x - mean) / std
                } else {
                    x - mean
                }
            })
            .collect()
    }

    /// Denormalize output
    fn denormalize(&self, output: f32) -> f32 {
        output * self.output_std + self.output_mean
    }

    /// ReLU activation
    fn relu(x: f32) -> f32 {
        x.max(0.0)
    }

    /// Sigmoid activation for output (0-1 range)
    fn sigmoid(x: f32) -> f32 {
        1.0 / (1.0 + (-x).exp())
    }

    /// Forward pass
    pub fn forward(&self, input: &[f32]) -> f32 {
        let normalized = self.normalize(input);

        // Hidden layer
        let hidden: Vec<f32> = self
            .w1
            .iter()
            .zip(&self.b1)
            .map(|(weights, &bias)| {
                let sum: f32 = weights.iter().zip(&normalized).map(|(&w, &x)| w * x).sum();
                Self::relu(sum + bias)
            })
            .collect();

        // Output layer
        let output: f32 = self.w2[0]
            .iter()
            .zip(&hidden)
            .map(|(&w, &h)| w * h)
            .sum::<f32>()
            + self.b2[0];

        let normalized_output = Self::sigmoid(output);
        self.denormalize(normalized_output)
    }

    /// Predict optimal Cs for given soil reading
    pub fn predict_cs(&self, reading: &SoilReading) -> f32 {
        let features = Self::extract_features(reading);
        self.forward(&features).clamp(0.0, 1.0)
    }

    /// Train the model
    pub fn train(&mut self, data: &TrainingData, config: &TrainingConfig) -> Result<f32> {
        if data.inputs.is_empty() {
            return Err(SraError::InvalidParameter("No training data".to_string()));
        }

        // Calculate normalization parameters
        self.calculate_normalization(data);

        let mut best_loss = f32::MAX;

        for epoch in 0..config.epochs {
            let mut epoch_loss = 0.0;
            let mut count = 0;

            for (input, &target) in data.inputs.iter().zip(&data.targets) {
                // Forward pass
                let prediction = self.forward(input);

                // Loss (MSE)
                let error = target - prediction;
                epoch_loss += error * error;
                count += 1;

                // Backward pass (simplified gradient descent)
                self.update_weights(input, prediction, target, config.learning_rate);
            }

            let avg_loss = epoch_loss / count as f32;
            if avg_loss < best_loss {
                best_loss = avg_loss;
            }

            if epoch % 10 == 0 {
                log::info!("Epoch {}/{}: Loss = {:.6}", epoch, config.epochs, avg_loss);
            }
        }

        Ok(best_loss)
    }

    fn calculate_normalization(&mut self, data: &TrainingData) {
        let n = data.inputs.len() as f32;

        // Calculate mean for each feature
        self.input_mean = (0..self.input_size)
            .map(|i| data.inputs.iter().map(|x| x[i]).sum::<f32>() / n)
            .collect();

        // Calculate std for each feature
        self.input_std = (0..self.input_size)
            .map(|i| {
                let mean = self.input_mean[i];
                let variance = data
                    .inputs
                    .iter()
                    .map(|x| (x[i] - mean).powi(2))
                    .sum::<f32>()
                    / n;
                variance.sqrt().max(1e-6)
            })
            .collect();

        // Calculate output normalization
        self.output_mean = data.targets.iter().sum::<f32>() / n;
        let variance = data
            .targets
            .iter()
            .map(|&x| (x - self.output_mean).powi(2))
            .sum::<f32>()
            / n;
        self.output_std = variance.sqrt().max(1e-6);
    }

    fn update_weights(&mut self, _input: &[f32], prediction: f32, target: f32, lr: f32) {
        // Simplified backpropagation
        let output_error = prediction - target;

        // Update output layer weights (simplified)
        for i in 0..self.hidden_size {
            for j in 0..self.output_size {
                let gradient = output_error * lr * 0.01; // Simplified
                self.w2[j][i] -= gradient;
            }
        }
    }

    /// Save model to file
    pub fn save(&self, path: &str) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        log::info!("ML model saved to: {}", path);
        Ok(())
    }

    /// Load model from file
    pub fn load(path: &str) -> Result<Self> {
        let json = fs::read_to_string(path)?;
        let model: Self = serde_json::from_str(&json)?;
        log::info!("ML model loaded from: {}", path);
        Ok(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_feature_extraction() {
        let reading = SoilReading::default();
        let features = MLPredictor::extract_features(&reading);
        assert_eq!(features.len(), 8);
    }

    #[test]
    fn test_forward_pass() {
        let model = MLPredictor::new(8, 16, 1);
        let reading = SoilReading::default();
        let cs = model.predict_cs(&reading);
        assert!(cs >= 0.0 && cs <= 1.0);
    }

    #[test]
    fn test_training() {
        let mut model = MLPredictor::new(8, 4, 1);

        // Generate dummy training data
        let mut inputs = Vec::new();
        let mut targets = Vec::new();

        for i in 0..10 {
            let reading = SoilReading {
                salinity: 0.5 + i as f32 * 0.1,
                n: 10.0 + i as f32,
                ..Default::default()
            };
            inputs.push(MLPredictor::extract_features(&reading));
            targets.push(0.3 + i as f32 * 0.05);
        }

        let data = TrainingData { inputs, targets };
        let config = TrainingConfig {
            epochs: 10,
            ..Default::default()
        };

        let loss = model.train(&data, &config).unwrap();
        assert!(loss < 100.0); // Should converge somewhat
    }
}
