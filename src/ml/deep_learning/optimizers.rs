use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Optimizer types for training neural networks
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OptimizerType {
    SGD {
        learning_rate: f32,
        momentum: f32,
    },
    Adam {
        learning_rate: f32,
        beta1: f32,
        beta2: f32,
        epsilon: f32,
    },
    RMSprop {
        learning_rate: f32,
        decay: f32,
        epsilon: f32,
    },
    AdaGrad {
        learning_rate: f32,
        epsilon: f32,
    },
    AdaDelta {
        rho: f32,
        epsilon: f32,
    },
}

impl Default for OptimizerType {
    fn default() -> Self {
        OptimizerType::Adam {
            learning_rate: 0.001,
            beta1: 0.9,
            beta2: 0.999,
            epsilon: 1e-8,
        }
    }
}

/// Learning rate scheduler
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum LRScheduler {
    /// Constant learning rate
    #[default]
    Constant,
    /// Step decay: lr = lr * gamma every step_size epochs
    StepDecay { step_size: usize, gamma: f32 },
    /// Exponential decay: lr = lr * gamma^epoch
    ExponentialDecay { gamma: f32 },
    /// Cosine annealing
    CosineAnnealing { t_max: usize, eta_min: f32 },
    /// Reduce on plateau
    ReduceOnPlateau {
        patience: usize,
        factor: f32,
        min_lr: f32,
    },
    /// Warmup then decay
    WarmupCosine {
        warmup_epochs: usize,
        total_epochs: usize,
    },
}

impl LRScheduler {
    /// Get learning rate for current epoch
    pub fn get_lr(
        &self,
        initial_lr: f32,
        epoch: usize,
        _best_loss: Option<f32>,
        plateau_count: usize,
    ) -> f32 {
        match self {
            LRScheduler::Constant => initial_lr,
            LRScheduler::StepDecay { step_size, gamma } => {
                initial_lr * gamma.powi((epoch / step_size) as i32)
            }
            LRScheduler::ExponentialDecay { gamma } => initial_lr * gamma.powi(epoch as i32),
            LRScheduler::CosineAnnealing { t_max, eta_min } => {
                let t_max = *t_max as f32;
                let epoch = epoch as f32;
                eta_min
                    + (initial_lr - eta_min) * (1.0 + (std::f32::consts::PI * epoch / t_max).cos())
                        / 2.0
            }
            LRScheduler::ReduceOnPlateau {
                patience: _,
                factor,
                min_lr,
            } => {
                let new_lr = initial_lr * factor.powi(plateau_count as i32);
                new_lr.max(*min_lr)
            }
            LRScheduler::WarmupCosine {
                warmup_epochs,
                total_epochs,
            } => {
                if epoch < *warmup_epochs {
                    // Linear warmup
                    initial_lr * (epoch as f32 / *warmup_epochs as f32)
                } else {
                    // Cosine decay
                    let progress =
                        (epoch - warmup_epochs) as f32 / (total_epochs - warmup_epochs) as f32;
                    0.5 * initial_lr * (1.0 + (std::f32::consts::PI * progress).cos())
                }
            }
        }
    }

    /// Check if we should reduce learning rate (for ReduceOnPlateau)
    pub fn should_reduce(&self, current_loss: f32, best_loss: f32, patience_count: usize) -> bool {
        match self {
            LRScheduler::ReduceOnPlateau { patience, .. } => {
                current_loss >= best_loss && patience_count >= *patience
            }
            _ => false,
        }
    }
}

/// Optimizer state for a single parameter
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ParameterState {
    // For momentum-based optimizers
    velocity: Option<f32>,

    // For Adam
    m: Option<f32>, // First moment
    v: Option<f32>, // Second moment

    // For RMSprop/AdaGrad/AdaDelta
    cache: Option<f32>,

    // For AdaDelta
    delta: Option<f32>,
}

/// Optimizer for neural network training
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Optimizer {
    pub optimizer_type: OptimizerType,
    pub scheduler: LRScheduler,
    pub initial_lr: f32,
    pub current_lr: f32,
    pub epoch: usize,
    pub step_count: usize,

    // State for each parameter (indexed by layer_id and parameter_id)
    #[serde(skip)]
    states: HashMap<String, ParameterState>,

    // For ReduceOnPlateau scheduler
    best_loss: f32,
    plateau_count: usize,
}

impl Optimizer {
    pub fn new(optimizer_type: OptimizerType, scheduler: LRScheduler) -> Self {
        let initial_lr = match &optimizer_type {
            OptimizerType::SGD { learning_rate, .. } => *learning_rate,
            OptimizerType::Adam { learning_rate, .. } => *learning_rate,
            OptimizerType::RMSprop { learning_rate, .. } => *learning_rate,
            OptimizerType::AdaGrad { learning_rate, .. } => *learning_rate,
            OptimizerType::AdaDelta { .. } => 1.0, // AdaDelta doesn't use learning rate
        };

        Self {
            optimizer_type,
            scheduler,
            initial_lr,
            current_lr: initial_lr,
            epoch: 0,
            step_count: 0,
            states: HashMap::new(),
            best_loss: f32::MAX,
            plateau_count: 0,
        }
    }

    /// Step the optimizer for a single parameter
    pub fn step(&mut self, param_id: &str, param: f32, grad: f32) -> f32 {
        self.step_count += 1;

        let state = self.states.entry(param_id.to_string()).or_default();

        let current_lr = self.current_lr;
        let step_count = self.step_count;

        match &self.optimizer_type {
            OptimizerType::SGD { momentum, .. } => {
                Self::sgd_step_static(param, grad, *momentum, current_lr, state)
            }
            OptimizerType::Adam {
                beta1,
                beta2,
                epsilon,
                ..
            } => Self::adam_step_static(
                param, grad, *beta1, *beta2, *epsilon, current_lr, step_count, state,
            ),
            OptimizerType::RMSprop { decay, epsilon, .. } => {
                Self::rmsprop_step_static(param, grad, *decay, *epsilon, current_lr, state)
            }
            OptimizerType::AdaGrad { epsilon, .. } => {
                Self::adagrad_step_static(param, grad, *epsilon, current_lr, state)
            }
            OptimizerType::AdaDelta { rho, epsilon } => {
                Self::adadelta_step_static(param, grad, *rho, *epsilon, state)
            }
        }
    }

    /// SGD with momentum
    fn sgd_step_static(
        param: f32,
        grad: f32,
        momentum: f32,
        lr: f32,
        state: &mut ParameterState,
    ) -> f32 {
        let velocity = state.velocity.unwrap_or(0.0);
        let new_velocity = momentum * velocity - lr * grad;
        state.velocity = Some(new_velocity);
        param + new_velocity
    }

    /// Adam optimizer
    fn adam_step_static(
        param: f32,
        grad: f32,
        beta1: f32,
        beta2: f32,
        epsilon: f32,
        lr: f32,
        step_count: usize,
        state: &mut ParameterState,
    ) -> f32 {
        let m = state.m.unwrap_or(0.0);
        let v = state.v.unwrap_or(0.0);

        // Update biased first moment estimate
        let m_new = beta1 * m + (1.0 - beta1) * grad;

        // Update biased second moment estimate
        let v_new = beta2 * v + (1.0 - beta2) * grad * grad;

        // Bias correction
        let t = step_count as f32;
        let m_hat = m_new / (1.0 - beta1.powf(t));
        let v_hat = v_new / (1.0 - beta2.powf(t));

        state.m = Some(m_new);
        state.v = Some(v_new);

        // Update parameter
        param - lr * m_hat / (v_hat.sqrt() + epsilon)
    }

    /// RMSprop optimizer
    fn rmsprop_step_static(
        param: f32,
        grad: f32,
        decay: f32,
        epsilon: f32,
        lr: f32,
        state: &mut ParameterState,
    ) -> f32 {
        let cache = state.cache.unwrap_or(0.0);

        // Update cache (moving average of squared gradients)
        let cache_new = decay * cache + (1.0 - decay) * grad * grad;
        state.cache = Some(cache_new);

        // Update parameter
        param - lr * grad / (cache_new.sqrt() + epsilon)
    }

    /// AdaGrad optimizer
    fn adagrad_step_static(
        param: f32,
        grad: f32,
        epsilon: f32,
        lr: f32,
        state: &mut ParameterState,
    ) -> f32 {
        let cache = state.cache.unwrap_or(0.0);

        // Accumulate squared gradients
        let cache_new = cache + grad * grad;
        state.cache = Some(cache_new);

        // Update parameter
        param - lr * grad / (cache_new.sqrt() + epsilon)
    }

    /// AdaDelta optimizer (doesn't require learning rate)
    fn adadelta_step_static(
        param: f32,
        grad: f32,
        rho: f32,
        epsilon: f32,
        state: &mut ParameterState,
    ) -> f32 {
        let cache = state.cache.unwrap_or(0.0);
        let delta = state.delta.unwrap_or(0.0);

        // Accumulate gradient
        let cache_new = rho * cache + (1.0 - rho) * grad * grad;

        // Compute update
        let update = -grad * ((delta + epsilon) / (cache_new + epsilon)).sqrt();

        // Accumulate updates
        let delta_new = rho * delta + (1.0 - rho) * update * update;

        state.cache = Some(cache_new);
        state.delta = Some(delta_new);

        // Update parameter
        param + update
    }

    /// Step weights matrix
    pub fn step_weights(
        &mut self,
        layer_id: usize,
        weights: &mut Vec<Vec<f32>>,
        gradients: &[Vec<f32>],
    ) {
        for i in 0..weights.len() {
            for j in 0..weights[i].len() {
                let param_id = format!("L{}_W_{}_{}", layer_id, i, j);
                weights[i][j] = self.step(&param_id, weights[i][j], gradients[i][j]);
            }
        }
    }

    /// Step biases
    pub fn step_biases(&mut self, layer_id: usize, biases: &mut Vec<f32>, gradients: &[f32]) {
        for i in 0..biases.len() {
            let param_id = format!("L{}_B_{}", layer_id, i);
            biases[i] = self.step(&param_id, biases[i], gradients[i]);
        }
    }

    /// Update learning rate based on scheduler
    pub fn step_epoch(&mut self, current_loss: Option<f32>) {
        self.epoch += 1;

        // Check for plateau
        if let Some(loss) = current_loss {
            if loss < self.best_loss {
                self.best_loss = loss;
                self.plateau_count = 0;
            } else {
                self.plateau_count += 1;
            }
        }

        // Update learning rate
        self.current_lr = self.scheduler.get_lr(
            self.initial_lr,
            self.epoch,
            current_loss,
            self.plateau_count,
        );
    }

    /// Get current learning rate
    pub fn get_lr(&self) -> f32 {
        self.current_lr
    }

    /// Reset optimizer state
    pub fn reset(&mut self) {
        self.states.clear();
        self.epoch = 0;
        self.step_count = 0;
        self.current_lr = self.initial_lr;
        self.best_loss = f32::MAX;
        self.plateau_count = 0;
    }

    /// Zero gradients (clear state if needed)
    pub fn zero_grad(&mut self) {
        // For most optimizers, we don't need to do anything here
        // as we update state on each step
    }
}

/// Gradient clipping utilities
pub struct GradientClipper {
    pub max_norm: Option<f32>,
    pub max_value: Option<f32>,
}

impl GradientClipper {
    pub fn new() -> Self {
        Self {
            max_norm: None,
            max_value: None,
        }
    }

    pub fn with_max_norm(mut self, max_norm: f32) -> Self {
        self.max_norm = Some(max_norm);
        self
    }

    pub fn with_max_value(mut self, max_value: f32) -> Self {
        self.max_value = Some(max_value);
        self
    }

    /// Clip gradients by value
    pub fn clip_by_value(&self, grad: f32) -> f32 {
        if let Some(max_val) = self.max_value {
            grad.max(-max_val).min(max_val)
        } else {
            grad
        }
    }

    /// Clip gradients by global norm
    pub fn clip_by_norm(&self, gradients: &mut [f32]) {
        if let Some(max_norm) = self.max_norm {
            let norm: f32 = gradients.iter().map(|&g| g * g).sum::<f32>().sqrt();

            if norm > max_norm {
                let scale = max_norm / norm;
                for g in gradients.iter_mut() {
                    *g *= scale;
                }
            }
        }
    }
}

impl Default for GradientClipper {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sgd_optimizer() {
        let mut optimizer = Optimizer::new(
            OptimizerType::SGD {
                learning_rate: 0.1,
                momentum: 0.9,
            },
            LRScheduler::Constant,
        );

        let param = 1.0;
        let grad = 0.5;
        let new_param = optimizer.step("test_param", param, grad);

        assert!(new_param < param); // Should decrease
    }

    #[test]
    fn test_adam_optimizer() {
        let mut optimizer = Optimizer::new(
            OptimizerType::Adam {
                learning_rate: 0.001,
                beta1: 0.9,
                beta2: 0.999,
                epsilon: 1e-8,
            },
            LRScheduler::Constant,
        );

        let param = 1.0;
        let grad = 0.5;
        let new_param = optimizer.step("test_param", param, grad);

        assert!(new_param < param);
    }

    #[test]
    fn test_lr_scheduler_step_decay() {
        let scheduler = LRScheduler::StepDecay {
            step_size: 10,
            gamma: 0.1,
        };

        let lr0 = scheduler.get_lr(0.1, 0, None, 0);
        let lr9 = scheduler.get_lr(0.1, 9, None, 0);
        let lr10 = scheduler.get_lr(0.1, 10, None, 0);

        assert_eq!(lr0, 0.1);
        assert_eq!(lr9, 0.1);
        assert!((lr10 - 0.01).abs() < 1e-6);
    }

    #[test]
    fn test_lr_scheduler_cosine() {
        let scheduler = LRScheduler::CosineAnnealing {
            t_max: 100,
            eta_min: 0.0,
        };

        let lr0 = scheduler.get_lr(0.1, 0, None, 0);
        let lr50 = scheduler.get_lr(0.1, 50, None, 0);
        let lr100 = scheduler.get_lr(0.1, 100, None, 0);

        assert_eq!(lr0, 0.1);
        assert!(lr50 < 0.1);
        assert!(lr100 < lr50);
    }

    #[test]
    fn test_gradient_clipping() {
        let clipper = GradientClipper::new()
            .with_max_value(1.0)
            .with_max_norm(5.0);

        let clipped = clipper.clip_by_value(2.0);
        assert_eq!(clipped, 1.0);

        let clipped = clipper.clip_by_value(-2.0);
        assert_eq!(clipped, -1.0);

        let mut grads = vec![3.0, 4.0, 5.0];
        clipper.clip_by_norm(&mut grads);
        let norm: f32 = grads.iter().map(|&g| g * g).sum::<f32>().sqrt();
        assert!(norm <= 5.0 + 1e-5);
    }
}
