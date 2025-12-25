use super::layers::{Activation, BatchNormLayer, DenseLayer, DropoutLayer};
use super::optimizers::{GradientClipper, LRScheduler, Optimizer, OptimizerType};
use crate::error::{Result, SraError};
use serde::{Deserialize, Serialize};
use std::fs;

/// Loss functions for training
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum LossFunction {
    MSE,          // Mean Squared Error
    MAE,          // Mean Absolute Error
    Huber(f32),   // Huber loss with delta parameter
    CrossEntropy, // For classification
    BinaryCrossEntropy,
}

impl LossFunction {
    /// Calculate loss
    pub fn calculate(&self, predictions: &[f32], targets: &[f32]) -> f32 {
        assert_eq!(predictions.len(), targets.len(), "Size mismatch");

        match self {
            LossFunction::MSE => {
                let sum: f32 = predictions
                    .iter()
                    .zip(targets)
                    .map(|(&pred, &target)| (pred - target).powi(2))
                    .sum();
                sum / predictions.len() as f32
            }
            LossFunction::MAE => {
                let sum: f32 = predictions
                    .iter()
                    .zip(targets)
                    .map(|(&pred, &target)| (pred - target).abs())
                    .sum();
                sum / predictions.len() as f32
            }
            LossFunction::Huber(delta) => {
                let sum: f32 = predictions
                    .iter()
                    .zip(targets)
                    .map(|(&pred, &target)| {
                        let error = (pred - target).abs();
                        if error <= *delta {
                            0.5 * error.powi(2)
                        } else {
                            delta * (error - 0.5 * delta)
                        }
                    })
                    .sum();
                sum / predictions.len() as f32
            }
            LossFunction::CrossEntropy => {
                let sum: f32 = predictions
                    .iter()
                    .zip(targets)
                    .map(|(&pred, &target)| -target * pred.max(1e-7).ln())
                    .sum();
                sum / predictions.len() as f32
            }
            LossFunction::BinaryCrossEntropy => {
                let sum: f32 = predictions
                    .iter()
                    .zip(targets)
                    .map(|(&pred, &target)| {
                        let pred = pred.clamp(1e-7, 1.0 - 1e-7);
                        -target * pred.ln() - (1.0 - target) * (1.0 - pred).ln()
                    })
                    .sum();
                sum / predictions.len() as f32
            }
        }
    }

    /// Calculate gradient
    pub fn gradient(&self, predictions: &[f32], targets: &[f32]) -> Vec<f32> {
        assert_eq!(predictions.len(), targets.len(), "Size mismatch");

        match self {
            LossFunction::MSE => predictions
                .iter()
                .zip(targets)
                .map(|(&pred, &target)| 2.0 * (pred - target) / predictions.len() as f32)
                .collect(),
            LossFunction::MAE => predictions
                .iter()
                .zip(targets)
                .map(|(&pred, &target)| {
                    if pred > target {
                        1.0 / predictions.len() as f32
                    } else if pred < target {
                        -1.0 / predictions.len() as f32
                    } else {
                        0.0
                    }
                })
                .collect(),
            LossFunction::Huber(delta) => predictions
                .iter()
                .zip(targets)
                .map(|(&pred, &target)| {
                    let error = pred - target;
                    let abs_error = error.abs();
                    if abs_error <= *delta {
                        error / predictions.len() as f32
                    } else {
                        delta * error.signum() / predictions.len() as f32
                    }
                })
                .collect(),
            LossFunction::CrossEntropy => predictions
                .iter()
                .zip(targets)
                .map(|(&pred, &target)| -target / pred.max(1e-7) / predictions.len() as f32)
                .collect(),
            LossFunction::BinaryCrossEntropy => predictions
                .iter()
                .zip(targets)
                .map(|(&pred, &target)| {
                    let pred = pred.clamp(1e-7, 1.0 - 1e-7);
                    (-target / pred + (1.0 - target) / (1.0 - pred)) / predictions.len() as f32
                })
                .collect(),
        }
    }
}

/// Layer types in the network
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Layer {
    Dense(DenseLayer),
    Dropout(DropoutLayer),
    BatchNorm(BatchNormLayer),
}

/// Deep neural network
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepNetwork {
    pub layers: Vec<Layer>,
    pub input_size: usize,
    pub output_size: usize,

    // Training configuration
    pub loss_function: LossFunction,

    // Regularization
    pub l1_lambda: f32,
    pub l2_lambda: f32,

    // Training state
    #[serde(skip)]
    pub training: bool,
}

impl DeepNetwork {
    pub fn new(input_size: usize, output_size: usize, loss_function: LossFunction) -> Self {
        Self {
            layers: Vec::new(),
            input_size,
            output_size,
            loss_function,
            l1_lambda: 0.0,
            l2_lambda: 0.0,
            training: false,
        }
    }

    /// Add a dense layer
    pub fn add_dense(mut self, size: usize, activation: Activation) -> Self {
        let input_size = if self.layers.is_empty() {
            self.input_size
        } else {
            self.get_last_output_size()
        };

        let layer = DenseLayer::new(input_size, size, activation);
        self.layers.push(Layer::Dense(layer));
        self
    }

    /// Add dropout layer
    pub fn add_dropout(mut self, rate: f32) -> Self {
        let dropout = DropoutLayer::new(rate);
        self.layers.push(Layer::Dropout(dropout));
        self
    }

    /// Add batch normalization
    pub fn add_batch_norm(mut self) -> Self {
        let size = self.get_last_output_size();
        let bn = BatchNormLayer::new(size);
        self.layers.push(Layer::BatchNorm(bn));
        self
    }

    /// Set L1 regularization
    pub fn with_l1(mut self, lambda: f32) -> Self {
        self.l1_lambda = lambda;
        self
    }

    /// Set L2 regularization
    pub fn with_l2(mut self, lambda: f32) -> Self {
        self.l2_lambda = lambda;
        self
    }

    /// Get output size of last layer
    fn get_last_output_size(&self) -> usize {
        for layer in self.layers.iter().rev() {
            match layer {
                Layer::Dense(dense) => return dense.output_size,
                Layer::Dropout(_) => continue,
                Layer::BatchNorm(bn) => return bn.num_features,
            }
        }
        self.input_size
    }

    /// Set training mode
    pub fn set_training(&mut self, training: bool) {
        self.training = training;
        for layer in &mut self.layers {
            match layer {
                Layer::Dropout(dropout) => dropout.set_training(training),
                Layer::BatchNorm(bn) => bn.set_training(training),
                _ => {}
            }
        }
    }

    /// Forward pass
    pub fn forward(&mut self, input: &[f32]) -> Vec<f32> {
        assert_eq!(input.len(), self.input_size, "Input size mismatch");

        let mut output = input.to_vec();

        for layer in &mut self.layers {
            output = match layer {
                Layer::Dense(dense) => dense.forward(&output),
                Layer::Dropout(dropout) => dropout.forward(&output),
                Layer::BatchNorm(bn) => bn.forward(&output),
            };
        }

        output
    }

    /// Predict (inference mode)
    pub fn predict(&mut self, input: &[f32]) -> Vec<f32> {
        let was_training = self.training;
        self.set_training(false);
        let output = self.forward(input);
        self.set_training(was_training);
        output
    }

    /// Backward pass
    pub fn backward(&mut self, output_gradient: &[f32]) -> Vec<f32> {
        let mut gradient = output_gradient.to_vec();

        for layer in self.layers.iter().rev() {
            gradient = match layer {
                Layer::Dense(dense) => dense.backward(&gradient),
                Layer::Dropout(dropout) => dropout.backward(&gradient),
                Layer::BatchNorm(_) => gradient, // Simplified, full backprop not implemented
            };
        }

        gradient
    }

    /// Calculate loss with regularization
    pub fn calculate_loss(&self, predictions: &[f32], targets: &[f32]) -> f32 {
        let mut loss = self.loss_function.calculate(predictions, targets);

        // Add L1 regularization
        if self.l1_lambda > 0.0 {
            let l1_penalty: f32 = self
                .layers
                .iter()
                .filter_map(|layer| match layer {
                    Layer::Dense(dense) => Some(
                        dense
                            .weights
                            .iter()
                            .flat_map(|row| row.iter())
                            .map(|&w| w.abs())
                            .sum::<f32>(),
                    ),
                    _ => None,
                })
                .sum();
            loss += self.l1_lambda * l1_penalty;
        }

        // Add L2 regularization
        if self.l2_lambda > 0.0 {
            let l2_penalty: f32 = self
                .layers
                .iter()
                .filter_map(|layer| match layer {
                    Layer::Dense(dense) => Some(
                        dense
                            .weights
                            .iter()
                            .flat_map(|row| row.iter())
                            .map(|&w| w * w)
                            .sum::<f32>(),
                    ),
                    _ => None,
                })
                .sum();
            loss += 0.5 * self.l2_lambda * l2_penalty;
        }

        loss
    }

    /// Update weights using optimizer
    pub fn update_weights(&mut self, optimizer: &mut Optimizer, clipper: &GradientClipper) {
        for (layer_id, layer) in self.layers.iter_mut().enumerate() {
            if let Layer::Dense(dense) = layer {
                let output_gradient = vec![1.0; dense.output_size]; // Placeholder
                let (mut weight_grads, mut bias_grads) = dense.compute_gradients(&output_gradient);

                // Add regularization gradients
                if self.l1_lambda > 0.0 {
                    for i in 0..weight_grads.len() {
                        for j in 0..weight_grads[i].len() {
                            weight_grads[i][j] += self.l1_lambda * dense.weights[i][j].signum();
                        }
                    }
                }

                if self.l2_lambda > 0.0 {
                    for i in 0..weight_grads.len() {
                        for j in 0..weight_grads[i].len() {
                            weight_grads[i][j] += self.l2_lambda * dense.weights[i][j];
                        }
                    }
                }

                // Apply gradient clipping
                for grad_row in weight_grads.iter_mut() {
                    clipper.clip_by_norm(grad_row);
                }
                clipper.clip_by_norm(&mut bias_grads);

                // Update weights
                optimizer.step_weights(layer_id, &mut dense.weights, &weight_grads);
                optimizer.step_biases(layer_id, &mut dense.biases, &bias_grads);
            }
        }
    }

    /// Save model to file
    pub fn save(&self, path: &str) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        log::info!("Deep network saved to: {}", path);
        Ok(())
    }

    /// Load model from file
    pub fn load(path: &str) -> Result<Self> {
        let json = fs::read_to_string(path)?;
        let mut model: Self = serde_json::from_str(&json)?;
        model.training = false;
        log::info!("Deep network loaded from: {}", path);
        Ok(model)
    }
}

/// Training configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingConfig {
    pub epochs: usize,
    pub batch_size: usize,
    pub validation_split: f32,
    pub early_stopping_patience: usize,
    pub min_delta: f32,
    pub shuffle: bool,
    pub verbose: bool,
}

impl Default for TrainingConfig {
    fn default() -> Self {
        Self {
            epochs: 100,
            batch_size: 32,
            validation_split: 0.2,
            early_stopping_patience: 10,
            min_delta: 1e-4,
            shuffle: true,
            verbose: true,
        }
    }
}

/// Training history
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingHistory {
    pub train_losses: Vec<f32>,
    pub val_losses: Vec<f32>,
    pub learning_rates: Vec<f32>,
    pub best_epoch: usize,
    pub best_val_loss: f32,
}

impl TrainingHistory {
    pub fn new() -> Self {
        Self {
            train_losses: Vec::new(),
            val_losses: Vec::new(),
            learning_rates: Vec::new(),
            best_epoch: 0,
            best_val_loss: f32::MAX,
        }
    }

    pub fn update(&mut self, epoch: usize, train_loss: f32, val_loss: f32, lr: f32) {
        self.train_losses.push(train_loss);
        self.val_losses.push(val_loss);
        self.learning_rates.push(lr);

        if val_loss < self.best_val_loss {
            self.best_val_loss = val_loss;
            self.best_epoch = epoch;
        }
    }
}

impl Default for TrainingHistory {
    fn default() -> Self {
        Self::new()
    }
}

/// Trainer for deep networks
pub struct Trainer {
    pub network: DeepNetwork,
    pub optimizer: Optimizer,
    pub clipper: GradientClipper,
    pub config: TrainingConfig,
}

impl Trainer {
    pub fn new(
        network: DeepNetwork,
        optimizer_type: OptimizerType,
        scheduler: LRScheduler,
        config: TrainingConfig,
    ) -> Self {
        let optimizer = Optimizer::new(optimizer_type, scheduler);
        let clipper = GradientClipper::new().with_max_norm(5.0);

        Self {
            network,
            optimizer,
            clipper,
            config,
        }
    }

    /// Train the network
    pub fn train(&mut self, x_train: &[Vec<f32>], y_train: &[Vec<f32>]) -> Result<TrainingHistory> {
        if x_train.is_empty() || y_train.is_empty() {
            return Err(SraError::InvalidParameter(
                "Empty training data".to_string(),
            ));
        }

        let n_samples = x_train.len();
        let n_val = (n_samples as f32 * self.config.validation_split) as usize;
        let n_train = n_samples - n_val;

        // Split data
        let (x_train_split, x_val) = x_train.split_at(n_train);
        let (y_train_split, y_val) = y_train.split_at(n_train);

        let mut history = TrainingHistory::new();
        let mut patience_counter = 0;

        log::info!("Starting training...");
        log::info!(
            "Training samples: {}, Validation samples: {}",
            n_train,
            n_val
        );

        for epoch in 0..self.config.epochs {
            self.network.set_training(true);

            // Training phase
            let train_loss = self.train_epoch(x_train_split, y_train_split)?;

            // Validation phase
            self.network.set_training(false);
            let val_loss = self.evaluate(x_val, y_val)?;

            // Update learning rate
            self.optimizer.step_epoch(Some(val_loss));
            let lr = self.optimizer.get_lr();

            history.update(epoch, train_loss, val_loss, lr);

            if self.config.verbose && epoch % 10 == 0 {
                log::info!(
                    "Epoch {}/{}: train_loss={:.6}, val_loss={:.6}, lr={:.6}",
                    epoch + 1,
                    self.config.epochs,
                    train_loss,
                    val_loss,
                    lr
                );
            }

            // Early stopping
            if val_loss < history.best_val_loss - self.config.min_delta {
                patience_counter = 0;
            } else {
                patience_counter += 1;
                if patience_counter >= self.config.early_stopping_patience {
                    log::info!("Early stopping at epoch {}", epoch + 1);
                    break;
                }
            }
        }

        log::info!(
            "Training complete. Best val_loss: {:.6} at epoch {}",
            history.best_val_loss,
            history.best_epoch + 1
        );

        Ok(history)
    }

    /// Train one epoch
    fn train_epoch(&mut self, x_train: &[Vec<f32>], y_train: &[Vec<f32>]) -> Result<f32> {
        let mut epoch_loss = 0.0;
        let n_batches = x_train.len().div_ceil(self.config.batch_size);

        for batch_idx in 0..n_batches {
            let start = batch_idx * self.config.batch_size;
            let end = (start + self.config.batch_size).min(x_train.len());

            let mut batch_loss = 0.0;

            for i in start..end {
                // Forward pass
                let prediction = self.network.forward(&x_train[i]);

                // Calculate loss
                let loss = self.network.calculate_loss(&prediction, &y_train[i]);
                batch_loss += loss;

                // Backward pass
                let loss_gradient = self
                    .network
                    .loss_function
                    .gradient(&prediction, &y_train[i]);
                self.network.backward(&loss_gradient);

                // Update weights
                self.network
                    .update_weights(&mut self.optimizer, &self.clipper);
            }

            epoch_loss += batch_loss;
        }

        Ok(epoch_loss / x_train.len() as f32)
    }

    /// Evaluate on validation/test set
    fn evaluate(&mut self, x_val: &[Vec<f32>], y_val: &[Vec<f32>]) -> Result<f32> {
        let mut total_loss = 0.0;

        for i in 0..x_val.len() {
            let prediction = self.network.forward(&x_val[i]);
            let loss = self.network.calculate_loss(&prediction, &y_val[i]);
            total_loss += loss;
        }

        Ok(total_loss / x_val.len() as f32)
    }

    /// Get reference to network
    pub fn network(&self) -> &DeepNetwork {
        &self.network
    }

    /// Get mutable reference to network
    pub fn network_mut(&mut self) -> &mut DeepNetwork {
        &mut self.network
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_loss_functions() {
        let predictions = vec![1.0, 2.0, 3.0];
        let targets = vec![1.5, 2.5, 2.5];

        let mse = LossFunction::MSE.calculate(&predictions, &targets);
        assert!(mse > 0.0);

        let mae = LossFunction::MAE.calculate(&predictions, &targets);
        assert!(mae > 0.0);
    }

    #[test]
    fn test_network_building() {
        let network = DeepNetwork::new(10, 1, LossFunction::MSE)
            .add_dense(32, Activation::ReLU)
            .add_dropout(0.2)
            .add_dense(16, Activation::ReLU)
            .add_dense(1, Activation::Linear);

        assert_eq!(network.input_size, 10);
        assert_eq!(network.output_size, 1);
        assert_eq!(network.layers.len(), 4);
    }

    #[test]
    fn test_network_forward() {
        let mut network = DeepNetwork::new(3, 2, LossFunction::MSE)
            .add_dense(4, Activation::ReLU)
            .add_dense(2, Activation::Linear);

        let input = vec![1.0, 2.0, 3.0];
        let output = network.predict(&input);

        assert_eq!(output.len(), 2);
    }
}
