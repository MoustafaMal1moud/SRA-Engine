# Deep Learning Module for SRA Engine

## Overview

The SRA Engine now includes a comprehensive **Advanced Deep Learning Module** that enhances machine learning capabilities for intelligent irrigation systems. This module provides state-of-the-art neural network architectures including feedforward networks, LSTM for time-series prediction, and attention mechanisms.

## 🚀 Features

### 1. **Neural Network Layers**
- **Dense Layers**: Fully connected layers with customizable sizes
- **Activation Functions**: 
  - ReLU, LeakyReLU, ELU, SELU
  - Sigmoid, Tanh
  - Swish, GELU (modern activations)
- **Regularization**:
  - Dropout layers (prevents overfitting)
  - Batch Normalization (stabilizes training)
  - Layer Normalization
  - L1/L2 weight regularization

### 2. **Advanced Optimizers**
- **SGD with Momentum**: Classic stochastic gradient descent
- **Adam**: Adaptive moment estimation (recommended default)
- **RMSprop**: Root mean square propagation
- **AdaGrad**: Adaptive gradient algorithm
- **AdaDelta**: Extension of AdaGrad

### 3. **Learning Rate Schedulers**
- **Constant**: Fixed learning rate
- **Step Decay**: Periodic learning rate reduction
- **Exponential Decay**: Smooth exponential decay
- **Cosine Annealing**: Cyclical learning rate
- **Reduce on Plateau**: Adaptive reduction when loss plateaus
- **Warmup + Cosine**: Warmup phase followed by cosine decay

### 4. **LSTM Networks**
- **LSTM Cells**: Long Short-Term Memory units for sequential data
- **Stacked LSTM**: Multiple LSTM layers for deep temporal modeling
- **Bidirectional LSTM**: Process sequences in both directions
- **LSTM Predictor**: Complete time-series prediction system

### 5. **Attention Mechanisms**
- **Scaled Dot-Product Attention**: Core attention mechanism
- **Multi-Head Attention**: Parallel attention with multiple heads
- **Self-Attention**: Attention where Q=K=V
- **Cross-Attention**: Attention between different sequences
- **Positional Encoding**: Add positional information to sequences
- **Attention Feature Extractor**: Extract important features from soil data

### 6. **Loss Functions**
- **MSE** (Mean Squared Error): Standard regression loss
- **MAE** (Mean Absolute Error): Robust to outliers
- **Huber Loss**: Combination of MSE and MAE
- **Cross Entropy**: Classification loss
- **Binary Cross Entropy**: Binary classification

### 7. **Training Features**
- Automatic train/validation split
- Early stopping with patience
- Gradient clipping (by value and norm)
- Mini-batch training
- Training history tracking
- Model checkpointing

## 📦 Architecture Types

### Deep Feedforward Network
Best for: Static feature prediction, non-sequential data

```rust
use sra_engine::ml::{PredictorArchitecture, AdvancedSoilPredictor};

let architecture = PredictorArchitecture::DeepFeedforward {
    hidden_layers: vec![64, 32, 16],
    dropout_rate: 0.2,
    use_batch_norm: true,
};

let mut predictor = AdvancedSoilPredictor::new(architecture);
```

**Architecture:**
```
Input (8 features)
    ↓
Dense(64) + ReLU + BatchNorm + Dropout(0.2)
    ↓
Dense(32) + ReLU + BatchNorm + Dropout(0.2)
    ↓
Dense(16) + ReLU
    ↓
Dense(2) [Output: Cs, Moisture]
```

### LSTM Network
Best for: Time-series prediction, sequential soil data

```rust
let architecture = PredictorArchitecture::LSTM {
    hidden_sizes: vec![32, 16],
    sequence_length: 10,
};

let mut predictor = AdvancedSoilPredictor::new(architecture);
```

**Architecture:**
```
Input Sequence (10 timesteps × 8 features)
    ↓
LSTM(32) → return sequences
    ↓
LSTM(16) → return last
    ↓
Dense(2) [Output: Cs, Moisture]
```

### Hybrid Architecture
Best for: Complex patterns, combining temporal and spatial features

```rust
let architecture = PredictorArchitecture::Hybrid {
    lstm_hidden: vec![32, 16],
    attention_heads: 4,
    dense_hidden: vec![32, 16],
    sequence_length: 10,
};

let mut predictor = AdvancedSoilPredictor::new(architecture);
```

**Architecture:**
```
Input Sequence
    ↓
LSTM Layers
    ↓
Multi-Head Attention (4 heads)
    ↓
Dense Layers [32, 16]
    ↓
Output
```

## 🎯 Quick Start

### Basic Usage

```rust
use sra_engine::ml::{
    AdvancedSoilPredictor, 
    PredictorArchitecture,
    DeepTrainingConfig
};
use sra_engine::soil_data::SoilReading;

// Create predictor
let mut predictor = AdvancedSoilPredictor::new(
    PredictorArchitecture::DeepFeedforward {
        hidden_layers: vec![64, 32, 16],
        dropout_rate: 0.2,
        use_batch_norm: true,
    }
);

// Prepare training data
let mut inputs = Vec::new();
let mut targets = Vec::new();

for reading in soil_readings {
    let features = predictor.extract_features(&reading);
    inputs.push(features);
    
    // Target values: optimal Cs and predicted moisture
    targets.push(vec![optimal_cs, future_moisture]);
}

// Configure training
let config = DeepTrainingConfig {
    epochs: 100,
    batch_size: 32,
    validation_split: 0.2,
    early_stopping_patience: 10,
    min_delta: 1e-4,
    shuffle: true,
    verbose: true,
};

// Train the model
predictor.train(inputs, targets, Some(config))?;

// Make predictions
let test_reading = SoilReading { /* ... */ };
let (cs, moisture) = predictor.predict_multiple(&test_reading)?;

println!("Predicted Cs: {:.4}", cs);
println!("Predicted Moisture: {:.2}%", moisture);
```

### Custom Network

```rust
use sra_engine::ml::{
    DeepNetwork, 
    Activation, 
    LossFunction,
    OptimizerType,
    LRScheduler,
    Trainer,
    DeepTrainingConfig
};

// Build custom architecture
let network = DeepNetwork::new(8, 2, LossFunction::MSE)
    .add_dense(64, Activation::GELU)
    .add_batch_norm()
    .add_dropout(0.3)
    .add_dense(32, Activation::GELU)
    .add_dropout(0.2)
    .add_dense(16, Activation::ReLU)
    .add_dense(2, Activation::Linear)
    .with_l2(0.001); // L2 regularization

// Configure optimizer
let optimizer = OptimizerType::Adam {
    learning_rate: 0.001,
    beta1: 0.9,
    beta2: 0.999,
    epsilon: 1e-8,
};

// Configure learning rate scheduler
let scheduler = LRScheduler::CosineAnnealing {
    t_max: 100,
    eta_min: 1e-6,
};

// Create trainer
let config = DeepTrainingConfig::default();
let mut trainer = Trainer::new(network, optimizer, scheduler, config);

// Train
let history = trainer.train(&x_train, &y_train)?;
println!("Best validation loss: {:.6}", history.best_val_loss);
```

### LSTM Time-Series

```rust
use sra_engine::ml::LSTMPredictor;

// Create LSTM predictor
let mut lstm = LSTMPredictor::new(
    8,              // input features
    vec![32, 16],   // hidden sizes
    2,              // output size
    10              // sequence length
);

// Prepare sequence data
let mut sequences = Vec::new();
let mut targets = Vec::new();

for window in soil_data_windows {
    sequences.push(window.features);
    targets.push(window.target);
}

// Fit normalization
lstm.fit_normalization(&sequences, &targets);

// Predict
let prediction = lstm.predict(&test_sequence);
```

## 📊 Training Configuration

### Training Parameters

| Parameter | Description | Default | Recommended Range |
|-----------|-------------|---------|-------------------|
| `epochs` | Number of training epochs | 100 | 50-500 |
| `batch_size` | Mini-batch size | 32 | 8-128 |
| `validation_split` | Fraction for validation | 0.2 | 0.1-0.3 |
| `early_stopping_patience` | Epochs to wait before stopping | 10 | 5-20 |
| `min_delta` | Minimum loss improvement | 1e-4 | 1e-5 to 1e-3 |
| `shuffle` | Shuffle training data | true | true |
| `verbose` | Print training progress | true | true/false |

### Optimizer Comparison

| Optimizer | Speed | Memory | Convergence | Best For |
|-----------|-------|--------|-------------|----------|
| SGD + Momentum | ⚡⚡⚡ | 💾 | ⭐⭐ | Simple problems |
| Adam | ⚡⚡ | 💾💾 | ⭐⭐⭐⭐⭐ | General purpose (recommended) |
| RMSprop | ⚡⚡ | 💾💾 | ⭐⭐⭐⭐ | RNNs, noisy gradients |
| AdaGrad | ⚡⚡ | 💾💾 | ⭐⭐⭐ | Sparse features |
| AdaDelta | ⚡⚡ | 💾💾 | ⭐⭐⭐ | No learning rate needed |

### Activation Functions Guide

| Activation | Range | Characteristics | Use Case |
|------------|-------|-----------------|----------|
| ReLU | [0, ∞) | Fast, may cause dead neurons | General purpose |
| LeakyReLU | (-∞, ∞) | Prevents dead neurons | When ReLU fails |
| ELU | (-α, ∞) | Smooth, negative values | Deep networks |
| SELU | (-λα, ∞) | Self-normalizing | Very deep networks |
| Sigmoid | (0, 1) | Bounded, saturates | Binary output |
| Tanh | (-1, 1) | Zero-centered | Hidden layers |
| Swish | (-∞, ∞) | Smooth, unbounded | Modern networks |
| GELU | (-∞, ∞) | Used in transformers | NLP-inspired models |

## 🔧 Advanced Features

### Gradient Clipping

Prevent exploding gradients:

```rust
use sra_engine::ml::GradientClipper;

let clipper = GradientClipper::new()
    .with_max_norm(5.0)      // Clip by global norm
    .with_max_value(1.0);    // Clip by value
```

### Custom Loss Functions

```rust
use sra_engine::ml::LossFunction;

// Mean Squared Error
let loss = LossFunction::MSE;

// Mean Absolute Error (robust to outliers)
let loss = LossFunction::MAE;

// Huber loss (best of both worlds)
let loss = LossFunction::Huber(1.0);
```

### Attention Mechanisms

```rust
use sra_engine::ml::{SelfAttention, MultiHeadAttention};

// Self-attention layer
let mut self_attn = SelfAttention::new(
    64,  // d_model
    8    // num_heads
);

let output = self_attn.forward(&input);

// Get attention weights for visualization
let weights = self_attn.get_attention_weights();
```

### Bidirectional LSTM

```rust
use sra_engine::ml::LSTMLayer;

let mut lstm = LSTMLayer::new(8, 32)
    .with_bidirectional(true)
    .with_return_sequences(true);

let output = lstm.forward(&sequence);
// Output size: 32 * 2 = 64 (forward + backward)
```

## 📈 Model Performance Tips

### 1. **Prevent Overfitting**
- Use dropout (0.2-0.5)
- Apply L2 regularization (0.0001-0.01)
- Enable batch normalization
- Increase training data
- Use early stopping

### 2. **Improve Convergence**
- Use Adam optimizer as default
- Apply learning rate scheduling
- Normalize input features
- Use appropriate activation functions
- Clip gradients for RNNs

### 3. **Handle Time-Series Data**
- Use LSTM for sequential patterns
- Apply appropriate sequence length (5-20)
- Consider bidirectional processing
- Add attention for long sequences

### 4. **Hyperparameter Tuning**
```rust
// Start with these defaults and tune
let config = DeepTrainingConfig {
    epochs: 100,
    batch_size: 32,
    validation_split: 0.2,
    early_stopping_patience: 10,
    min_delta: 1e-4,
    shuffle: true,
    verbose: true,
};

// Adam with cosine annealing
let optimizer = OptimizerType::Adam {
    learning_rate: 0.001,  // Try: 0.0001 - 0.01
    beta1: 0.9,
    beta2: 0.999,
    epsilon: 1e-8,
};

let scheduler = LRScheduler::CosineAnnealing {
    t_max: 100,
    eta_min: 1e-6,
};
```

## 💾 Model Persistence

### Save Model

```rust
// Save predictor
predictor.save("models/soil_predictor.json")?;

// Save custom network
network.save("models/custom_network.json")?;
```

### Load Model

```rust
// Load predictor
let predictor = AdvancedSoilPredictor::load("models/soil_predictor.json")?;

// Load network
let network = DeepNetwork::load("models/custom_network.json")?;
```

## 📚 Examples

Run the comprehensive examples:

```bash
cargo run --example deep_learning_example
```

This demonstrates:
1. Deep feedforward network training
2. LSTM time-series prediction
3. Advanced soil predictor with multiple architectures
4. Custom network architectures with different activations
5. Learning rate scheduling strategies

## 🎓 Theory and Background

### Neural Networks
Deep neural networks learn hierarchical representations of data through multiple layers of non-linear transformations.

### LSTM Networks
LSTMs use gating mechanisms (forget, input, output gates) to maintain long-term dependencies in sequential data, solving the vanishing gradient problem of traditional RNNs.

### Attention Mechanisms
Attention allows the model to focus on relevant parts of the input, inspired by human visual attention. Multi-head attention enables learning different representation subspaces.

### Optimization
Modern optimizers like Adam use adaptive learning rates for each parameter, combining momentum and RMSprop for fast and stable convergence.

## 🔬 Research and Future Work

### Potential Enhancements
- [ ] Transformer encoder/decoder architecture
- [ ] Graph Neural Networks for field topology
- [ ] Variational Autoencoders for anomaly detection
- [ ] Reinforcement Learning for irrigation control
- [ ] Federated Learning for distributed training
- [ ] Neural Architecture Search (NAS)
- [ ] Quantization and pruning for edge deployment

## 📖 References

### Papers
- "Attention Is All You Need" (Vaswani et al., 2017)
- "Long Short-Term Memory" (Hochreiter & Schmidhuber, 1997)
- "Adam: A Method for Stochastic Optimization" (Kingma & Ba, 2014)
- "Batch Normalization" (Ioffe & Szegedy, 2015)
- "Dropout: A Simple Way to Prevent Neural Networks from Overfitting" (Srivastava et al., 2014)

### Deep Learning Resources
- Deep Learning Book by Ian Goodfellow
- Stanford CS231n: Convolutional Neural Networks
- Stanford CS224n: Natural Language Processing with Deep Learning

## 🤝 Contributing

Contributions to the deep learning module are welcome! Areas of interest:
- New activation functions
- Additional optimizer implementations
- Advanced architectures (Transformers, GNNs)
- Performance optimizations
- Better documentation and examples

## 📄 License

MIT License - See LICENSE file for details

---

**Built with 🌱 for sustainable agriculture through AI**