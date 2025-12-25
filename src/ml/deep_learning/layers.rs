use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

/// Activation functions for neural networks
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Activation {
    Linear,
    ReLU,
    LeakyReLU(f32), // alpha parameter
    ELU(f32),       // alpha parameter
    SELU,
    Sigmoid,
    Tanh,
    Softmax,
    Swish,
    GELU,
}

impl Activation {
    /// Apply activation function
    pub fn activate(&self, x: f32) -> f32 {
        match self {
            Activation::Linear => x,
            Activation::ReLU => x.max(0.0),
            Activation::LeakyReLU(alpha) => {
                if x > 0.0 {
                    x
                } else {
                    alpha * x
                }
            }
            Activation::ELU(alpha) => {
                if x > 0.0 {
                    x
                } else {
                    alpha * (x.exp() - 1.0)
                }
            }
            Activation::SELU => {
                let alpha = 1.6732632423543772;
                let scale = 1.0507009873554805;
                if x > 0.0 {
                    scale * x
                } else {
                    scale * alpha * (x.exp() - 1.0)
                }
            }
            Activation::Sigmoid => 1.0 / (1.0 + (-x).exp()),
            Activation::Tanh => x.tanh(),
            Activation::Softmax => x.exp(), // Applied at layer level
            Activation::Swish => x * (1.0 / (1.0 + (-x).exp())),
            Activation::GELU => {
                // Gaussian Error Linear Unit
                0.5 * x * (1.0 + ((2.0 / PI).sqrt() * (x + 0.044715 * x.powi(3))).tanh())
            }
        }
    }

    /// Derivative of activation function
    pub fn derivative(&self, x: f32, activated: f32) -> f32 {
        match self {
            Activation::Linear => 1.0,
            Activation::ReLU => {
                if x > 0.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Activation::LeakyReLU(alpha) => {
                if x > 0.0 {
                    1.0
                } else {
                    *alpha
                }
            }
            Activation::ELU(alpha) => {
                if x > 0.0 {
                    1.0
                } else {
                    alpha * x.exp()
                }
            }
            Activation::SELU => {
                let alpha = 1.6732632423543772;
                let scale = 1.0507009873554805;
                if x > 0.0 {
                    scale
                } else {
                    scale * alpha * x.exp()
                }
            }
            Activation::Sigmoid => activated * (1.0 - activated),
            Activation::Tanh => 1.0 - activated.powi(2),
            Activation::Softmax => activated * (1.0 - activated),
            Activation::Swish => {
                let sigmoid = 1.0 / (1.0 + (-x).exp());
                sigmoid + x * sigmoid * (1.0 - sigmoid)
            }
            Activation::GELU => {
                let cdf = 0.5 * (1.0 + ((2.0 / PI).sqrt() * (x + 0.044715 * x.powi(3))).tanh());
                let pdf = (2.0 / PI).sqrt() * (-0.5 * x.powi(2)).exp();
                cdf + x * pdf
            }
        }
    }

    /// Apply activation to a vector (for Softmax)
    pub fn activate_vector(&self, x: &[f32]) -> Vec<f32> {
        match self {
            Activation::Softmax => {
                let max = x.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));
                let exp_sum: f32 = x.iter().map(|&v| (v - max).exp()).sum();
                x.iter().map(|&v| (v - max).exp() / exp_sum).collect()
            }
            _ => x.iter().map(|&v| self.activate(v)).collect(),
        }
    }
}

/// Dense (Fully Connected) Layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DenseLayer {
    pub input_size: usize,
    pub output_size: usize,
    pub weights: Vec<Vec<f32>>, // [output_size][input_size]
    pub biases: Vec<f32>,
    pub activation: Activation,

    // Cached values for backpropagation
    #[serde(skip)]
    pub last_input: Vec<f32>,
    #[serde(skip)]
    pub last_output: Vec<f32>,
    #[serde(skip)]
    pub last_pre_activation: Vec<f32>,
}

impl DenseLayer {
    pub fn new(input_size: usize, output_size: usize, activation: Activation) -> Self {
        let weights = Self::initialize_weights(input_size, output_size, activation);
        let biases = vec![0.0; output_size];

        Self {
            input_size,
            output_size,
            weights,
            biases,
            activation,
            last_input: Vec::new(),
            last_output: Vec::new(),
            last_pre_activation: Vec::new(),
        }
    }

    /// Xavier/Glorot initialization
    fn initialize_weights(
        input_size: usize,
        output_size: usize,
        activation: Activation,
    ) -> Vec<Vec<f32>> {
        let scale = match activation {
            Activation::ReLU | Activation::LeakyReLU(_) | Activation::ELU(_) => {
                // He initialization for ReLU-like activations
                (2.0 / input_size as f32).sqrt()
            }
            Activation::SELU => {
                // LeCun initialization for SELU
                (1.0 / input_size as f32).sqrt()
            }
            _ => {
                // Xavier initialization for Sigmoid/Tanh
                (2.0 / (input_size + output_size) as f32).sqrt()
            }
        };

        (0..output_size)
            .map(|_| {
                (0..input_size)
                    .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                    .collect()
            })
            .collect()
    }

    /// Forward pass
    pub fn forward(&mut self, input: &[f32]) -> Vec<f32> {
        assert_eq!(input.len(), self.input_size, "Input size mismatch");

        self.last_input = input.to_vec();

        // Compute pre-activation: z = Wx + b
        let mut pre_activation = vec![0.0; self.output_size];
        for i in 0..self.output_size {
            let mut sum = self.biases[i];
            for j in 0..self.input_size {
                sum += self.weights[i][j] * input[j];
            }
            pre_activation[i] = sum;
        }

        self.last_pre_activation = pre_activation.clone();

        // Apply activation
        let output = self.activation.activate_vector(&pre_activation);
        self.last_output = output.clone();

        output
    }

    /// Backward pass
    pub fn backward(&self, output_gradient: &[f32]) -> Vec<f32> {
        assert_eq!(
            output_gradient.len(),
            self.output_size,
            "Gradient size mismatch"
        );

        // Compute gradient w.r.t. pre-activation
        let mut pre_activation_gradient = vec![0.0; self.output_size];
        for i in 0..self.output_size {
            let derivative = self
                .activation
                .derivative(self.last_pre_activation[i], self.last_output[i]);
            pre_activation_gradient[i] = output_gradient[i] * derivative;
        }

        // Compute gradient w.r.t. input
        let mut input_gradient = vec![0.0; self.input_size];
        for j in 0..self.input_size {
            for i in 0..self.output_size {
                input_gradient[j] += self.weights[i][j] * pre_activation_gradient[i];
            }
        }

        input_gradient
    }

    /// Compute gradients for weights and biases
    pub fn compute_gradients(&self, output_gradient: &[f32]) -> (Vec<Vec<f32>>, Vec<f32>) {
        assert_eq!(
            output_gradient.len(),
            self.output_size,
            "Gradient size mismatch"
        );

        // Compute gradient w.r.t. pre-activation
        let mut pre_activation_gradient = vec![0.0; self.output_size];
        for i in 0..self.output_size {
            let derivative = self
                .activation
                .derivative(self.last_pre_activation[i], self.last_output[i]);
            pre_activation_gradient[i] = output_gradient[i] * derivative;
        }

        // Compute weight gradients
        let mut weight_gradients = vec![vec![0.0; self.input_size]; self.output_size];
        for i in 0..self.output_size {
            for j in 0..self.input_size {
                weight_gradients[i][j] = pre_activation_gradient[i] * self.last_input[j];
            }
        }

        // Bias gradients are just the pre-activation gradients
        let bias_gradients = pre_activation_gradient;

        (weight_gradients, bias_gradients)
    }
}

/// Dropout Layer for regularization
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DropoutLayer {
    pub dropout_rate: f32,
    #[serde(skip)]
    pub mask: Vec<bool>,
    #[serde(skip)]
    pub training: bool,
}

impl DropoutLayer {
    pub fn new(dropout_rate: f32) -> Self {
        assert!(
            dropout_rate >= 0.0 && dropout_rate < 1.0,
            "Dropout rate must be in [0, 1)"
        );
        Self {
            dropout_rate,
            mask: Vec::new(),
            training: true,
        }
    }

    pub fn forward(&mut self, input: &[f32]) -> Vec<f32> {
        if !self.training || self.dropout_rate == 0.0 {
            return input.to_vec();
        }

        let scale = 1.0 / (1.0 - self.dropout_rate);
        self.mask = (0..input.len())
            .map(|_| rand::random::<f32>() > self.dropout_rate)
            .collect();

        input
            .iter()
            .zip(&self.mask)
            .map(|(&x, &keep)| if keep { x * scale } else { 0.0 })
            .collect()
    }

    pub fn backward(&self, output_gradient: &[f32]) -> Vec<f32> {
        if !self.training || self.dropout_rate == 0.0 {
            return output_gradient.to_vec();
        }

        let scale = 1.0 / (1.0 - self.dropout_rate);
        output_gradient
            .iter()
            .zip(&self.mask)
            .map(|(&grad, &keep)| if keep { grad * scale } else { 0.0 })
            .collect()
    }

    pub fn set_training(&mut self, training: bool) {
        self.training = training;
    }
}

/// Batch Normalization Layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchNormLayer {
    pub num_features: usize,
    pub momentum: f32,
    pub epsilon: f32,

    // Learnable parameters
    pub gamma: Vec<f32>, // Scale
    pub beta: Vec<f32>,  // Shift

    // Running statistics
    pub running_mean: Vec<f32>,
    pub running_var: Vec<f32>,

    // Cached values for backprop
    #[serde(skip)]
    pub last_input: Vec<f32>,
    #[serde(skip)]
    pub last_normalized: Vec<f32>,
    #[serde(skip)]
    pub batch_mean: f32,
    #[serde(skip)]
    pub batch_var: f32,
    #[serde(skip)]
    pub training: bool,
}

impl BatchNormLayer {
    pub fn new(num_features: usize) -> Self {
        Self {
            num_features,
            momentum: 0.1,
            epsilon: 1e-5,
            gamma: vec![1.0; num_features],
            beta: vec![0.0; num_features],
            running_mean: vec![0.0; num_features],
            running_var: vec![1.0; num_features],
            last_input: Vec::new(),
            last_normalized: Vec::new(),
            batch_mean: 0.0,
            batch_var: 1.0,
            training: true,
        }
    }

    pub fn forward(&mut self, input: &[f32]) -> Vec<f32> {
        assert_eq!(input.len(), self.num_features, "Input size mismatch");

        self.last_input = input.to_vec();

        if self.training {
            // Calculate batch statistics
            self.batch_mean = input.iter().sum::<f32>() / input.len() as f32;
            self.batch_var = input
                .iter()
                .map(|&x| (x - self.batch_mean).powi(2))
                .sum::<f32>()
                / input.len() as f32;

            // Update running statistics
            for i in 0..self.num_features {
                self.running_mean[i] =
                    (1.0 - self.momentum) * self.running_mean[i] + self.momentum * self.batch_mean;
                self.running_var[i] =
                    (1.0 - self.momentum) * self.running_var[i] + self.momentum * self.batch_var;
            }

            // Normalize
            self.last_normalized = input
                .iter()
                .map(|&x| (x - self.batch_mean) / (self.batch_var + self.epsilon).sqrt())
                .collect();
        } else {
            // Use running statistics
            self.last_normalized = input
                .iter()
                .enumerate()
                .map(|(i, &x)| {
                    (x - self.running_mean[i]) / (self.running_var[i] + self.epsilon).sqrt()
                })
                .collect();
        }

        // Scale and shift
        self.last_normalized
            .iter()
            .enumerate()
            .map(|(i, &x)| self.gamma[i] * x + self.beta[i])
            .collect()
    }

    pub fn set_training(&mut self, training: bool) {
        self.training = training;
    }
}

/// Layer Normalization (alternative to Batch Norm)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerNormLayer {
    pub num_features: usize,
    pub epsilon: f32,
    pub gamma: Vec<f32>,
    pub beta: Vec<f32>,

    #[serde(skip)]
    pub last_input: Vec<f32>,
    #[serde(skip)]
    pub last_normalized: Vec<f32>,
}

impl LayerNormLayer {
    pub fn new(num_features: usize) -> Self {
        Self {
            num_features,
            epsilon: 1e-5,
            gamma: vec![1.0; num_features],
            beta: vec![0.0; num_features],
            last_input: Vec::new(),
            last_normalized: Vec::new(),
        }
    }

    pub fn forward(&mut self, input: &[f32]) -> Vec<f32> {
        assert_eq!(input.len(), self.num_features, "Input size mismatch");

        self.last_input = input.to_vec();

        // Calculate mean and variance across features
        let mean = input.iter().sum::<f32>() / input.len() as f32;
        let var = input.iter().map(|&x| (x - mean).powi(2)).sum::<f32>() / input.len() as f32;

        // Normalize
        self.last_normalized = input
            .iter()
            .map(|&x| (x - mean) / (var + self.epsilon).sqrt())
            .collect();

        // Scale and shift
        self.last_normalized
            .iter()
            .enumerate()
            .map(|(i, &x)| self.gamma[i] * x + self.beta[i])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_activations() {
        let x = 0.5;
        assert!(Activation::ReLU.activate(x) == 0.5);
        assert!(Activation::ReLU.activate(-0.5) == 0.0);

        let sigmoid = Activation::Sigmoid.activate(x);
        assert!(sigmoid > 0.0 && sigmoid < 1.0);

        let tanh = Activation::Tanh.activate(x);
        assert!(tanh > -1.0 && tanh < 1.0);
    }

    #[test]
    fn test_dense_layer() {
        let mut layer = DenseLayer::new(3, 2, Activation::ReLU);
        let input = vec![1.0, 2.0, 3.0];
        let output = layer.forward(&input);
        assert_eq!(output.len(), 2);
    }

    #[test]
    fn test_dropout() {
        let mut dropout = DropoutLayer::new(0.5);
        let input = vec![1.0, 2.0, 3.0, 4.0];

        dropout.set_training(true);
        let output = dropout.forward(&input);
        assert_eq!(output.len(), 4);

        dropout.set_training(false);
        let output = dropout.forward(&input);
        assert_eq!(output, input);
    }

    #[test]
    fn test_batch_norm() {
        let mut bn = BatchNormLayer::new(4);
        let input = vec![1.0, 2.0, 3.0, 4.0];
        let output = bn.forward(&input);
        assert_eq!(output.len(), 4);
    }
}
