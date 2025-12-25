use super::network::DeepNetwork;
use crate::error::{Result, SraError};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Online learning strategy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OnlineLearningStrategy {
    /// Stochastic Gradient Descent (update on each sample)
    SGD { learning_rate: f32 },
    /// Mini-batch online learning
    MiniBatch {
        batch_size: usize,
        learning_rate: f32,
    },
    /// Adaptive learning rate
    Adaptive { initial_lr: f32, decay_rate: f32 },
    /// Incremental learning with memory replay
    MemoryReplay {
        memory_size: usize,
        replay_rate: f32,
        learning_rate: f32,
    },
}

/// Concept drift detection method
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DriftDetectionMethod {
    /// No drift detection
    None,
    /// ADWIN (Adaptive Windowing)
    ADWIN { delta: f32 },
    /// Page-Hinkley Test
    PageHinkley { threshold: f32, alpha: f32 },
    /// DDM (Drift Detection Method)
    DDM {
        warning_level: f32,
        drift_level: f32,
    },
    /// Error rate monitoring
    ErrorRate { window_size: usize, threshold: f32 },
}

/// Drift state
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum DriftState {
    Stable,
    Warning,
    Drift,
}

/// Concept drift detector
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriftDetector {
    pub method: DriftDetectionMethod,
    pub state: DriftState,
    pub drift_count: usize,
    pub warning_count: usize,

    // Statistics tracking
    error_window: VecDeque<f32>,
    cumulative_error: f32,
    min_cumulative: f32,
    sample_count: usize,

    // For DDM
    error_mean: f32,
    error_std: f32,
    min_error_mean: f32,
    min_error_std: f32,
}

impl DriftDetector {
    pub fn new(method: DriftDetectionMethod) -> Self {
        Self {
            method,
            state: DriftState::Stable,
            drift_count: 0,
            warning_count: 0,
            error_window: VecDeque::new(),
            cumulative_error: 0.0,
            min_cumulative: f32::MAX,
            sample_count: 0,
            error_mean: 0.0,
            error_std: 1.0,
            min_error_mean: f32::MAX,
            min_error_std: f32::MAX,
        }
    }

    /// Update detector with prediction error
    pub fn update(&mut self, error: f32) -> DriftState {
        self.sample_count += 1;

        match &self.method {
            DriftDetectionMethod::None => DriftState::Stable,
            DriftDetectionMethod::ADWIN { delta } => self.adwin_update(error, *delta),
            DriftDetectionMethod::PageHinkley { threshold, alpha } => {
                self.page_hinkley_update(error, *threshold, *alpha)
            }
            DriftDetectionMethod::DDM {
                warning_level,
                drift_level,
            } => self.ddm_update(error, *warning_level, *drift_level),
            DriftDetectionMethod::ErrorRate {
                window_size,
                threshold,
            } => self.error_rate_update(error, *window_size, *threshold),
        }
    }

    /// ADWIN drift detection
    fn adwin_update(&mut self, error: f32, _delta: f32) -> DriftState {
        // Simplified ADWIN implementation
        self.error_window.push_back(error);

        if self.error_window.len() > 100 {
            self.error_window.pop_front();
        }

        if self.error_window.len() < 30 {
            return DriftState::Stable;
        }

        // Calculate mean of two windows
        let mid = self.error_window.len() / 2;
        let window1_mean: f32 = self.error_window.iter().take(mid).sum::<f32>() / mid as f32;
        let window2_mean: f32 = self.error_window.iter().skip(mid).sum::<f32>()
            / (self.error_window.len() - mid) as f32;

        let diff = (window1_mean - window2_mean).abs();

        if diff > 0.5 {
            self.drift_count += 1;
            self.state = DriftState::Drift;
            log::warn!("ADWIN detected concept drift (diff: {:.4})", diff);
            DriftState::Drift
        } else if diff > 0.3 {
            self.warning_count += 1;
            self.state = DriftState::Warning;
            DriftState::Warning
        } else {
            self.state = DriftState::Stable;
            DriftState::Stable
        }
    }

    /// Page-Hinkley drift detection
    fn page_hinkley_update(&mut self, error: f32, threshold: f32, alpha: f32) -> DriftState {
        self.cumulative_error += error - alpha;
        self.min_cumulative = self.min_cumulative.min(self.cumulative_error);

        let ph_value = self.cumulative_error - self.min_cumulative;

        if ph_value > threshold {
            self.drift_count += 1;
            self.state = DriftState::Drift;
            self.cumulative_error = 0.0;
            self.min_cumulative = f32::MAX;
            log::warn!("Page-Hinkley detected drift (PH: {:.4})", ph_value);
            DriftState::Drift
        } else if ph_value > threshold * 0.5 {
            self.warning_count += 1;
            self.state = DriftState::Warning;
            DriftState::Warning
        } else {
            self.state = DriftState::Stable;
            DriftState::Stable
        }
    }

    /// DDM (Drift Detection Method)
    fn ddm_update(&mut self, error: f32, warning_level: f32, drift_level: f32) -> DriftState {
        // Update error statistics
        let n = self.sample_count as f32;
        self.error_mean = (self.error_mean * (n - 1.0) + error) / n;

        if self.sample_count > 1 {
            let variance = ((n - 2.0) / (n - 1.0)) * self.error_std.powi(2)
                + (error - self.error_mean).powi(2) / n;
            self.error_std = variance.sqrt();
        }

        // Update minimum statistics
        if self.error_mean + self.error_std < self.min_error_mean + self.min_error_std {
            self.min_error_mean = self.error_mean;
            self.min_error_std = self.error_std;
        }

        // Check for drift
        let warning_threshold = self.min_error_mean + warning_level * self.min_error_std;
        let drift_threshold = self.min_error_mean + drift_level * self.min_error_std;

        if self.error_mean + self.error_std > drift_threshold {
            self.drift_count += 1;
            self.state = DriftState::Drift;
            self.reset_statistics();
            log::warn!("DDM detected drift (mean: {:.4})", self.error_mean);
            DriftState::Drift
        } else if self.error_mean + self.error_std > warning_threshold {
            self.warning_count += 1;
            self.state = DriftState::Warning;
            DriftState::Warning
        } else {
            self.state = DriftState::Stable;
            DriftState::Stable
        }
    }

    /// Error rate drift detection
    fn error_rate_update(&mut self, error: f32, window_size: usize, threshold: f32) -> DriftState {
        self.error_window.push_back(error);

        if self.error_window.len() > window_size {
            self.error_window.pop_front();
        }

        if self.error_window.len() < window_size / 2 {
            return DriftState::Stable;
        }

        let avg_error: f32 = self.error_window.iter().sum::<f32>() / self.error_window.len() as f32;

        if avg_error > threshold {
            self.drift_count += 1;
            self.state = DriftState::Drift;
            log::warn!("Error rate drift detected (error: {:.4})", avg_error);
            DriftState::Drift
        } else if avg_error > threshold * 0.7 {
            self.warning_count += 1;
            self.state = DriftState::Warning;
            DriftState::Warning
        } else {
            self.state = DriftState::Stable;
            DriftState::Stable
        }
    }

    /// Reset statistics after drift
    fn reset_statistics(&mut self) {
        self.error_mean = 0.0;
        self.error_std = 1.0;
        self.min_error_mean = f32::MAX;
        self.min_error_std = f32::MAX;
        self.sample_count = 0;
    }

    /// Get drift state
    pub fn get_state(&self) -> DriftState {
        self.state
    }

    /// Check if drift was detected
    pub fn is_drift(&self) -> bool {
        self.state == DriftState::Drift
    }
}

/// Online learner with drift detection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnlineLearner {
    pub model: DeepNetwork,
    pub strategy: OnlineLearningStrategy,
    pub drift_detector: DriftDetector,

    // Memory replay buffer
    memory_buffer: VecDeque<(Vec<f32>, Vec<f32>)>,
    max_memory_size: usize,

    // Learning statistics
    pub samples_seen: usize,
    pub updates_performed: usize,
    pub drifts_handled: usize,
    pub current_learning_rate: f32,

    // Performance tracking
    recent_losses: VecDeque<f32>,
    running_loss: f32,
}

impl OnlineLearner {
    pub fn new(
        model: DeepNetwork,
        strategy: OnlineLearningStrategy,
        drift_method: DriftDetectionMethod,
    ) -> Self {
        let max_memory_size = match &strategy {
            OnlineLearningStrategy::MemoryReplay { memory_size, .. } => *memory_size,
            _ => 1000,
        };

        let current_learning_rate = match &strategy {
            OnlineLearningStrategy::SGD { learning_rate } => *learning_rate,
            OnlineLearningStrategy::MiniBatch { learning_rate, .. } => *learning_rate,
            OnlineLearningStrategy::Adaptive { initial_lr, .. } => *initial_lr,
            OnlineLearningStrategy::MemoryReplay { learning_rate, .. } => *learning_rate,
        };

        Self {
            model,
            strategy,
            drift_detector: DriftDetector::new(drift_method),
            memory_buffer: VecDeque::new(),
            max_memory_size,
            samples_seen: 0,
            updates_performed: 0,
            drifts_handled: 0,
            current_learning_rate,
            recent_losses: VecDeque::new(),
            running_loss: 0.0,
        }
    }

    /// Partial fit on a single sample (online learning)
    pub fn partial_fit(&mut self, input: &[f32], target: &[f32]) -> Result<f32> {
        self.samples_seen += 1;

        // Forward pass
        let prediction = self.model.forward(input);

        // Calculate loss
        let loss = self.model.calculate_loss(&prediction, target);

        // Update drift detector
        let drift_state = self.drift_detector.update(loss);

        // Handle drift
        if drift_state == DriftState::Drift {
            self.handle_drift()?;
        }

        // Update model based on strategy
        // Clone strategy parameters to avoid borrow issues
        let strategy = self.strategy.clone();

        match &strategy {
            OnlineLearningStrategy::SGD { .. } => {
                self.update_model_sgd(input, target)?;
            }
            OnlineLearningStrategy::MiniBatch { batch_size, .. } => {
                let batch_size = *batch_size;
                self.add_to_memory(input.to_vec(), target.to_vec());
                if self.memory_buffer.len() >= batch_size {
                    self.update_model_minibatch(batch_size)?;
                }
            }
            OnlineLearningStrategy::Adaptive {
                initial_lr,
                decay_rate,
            } => {
                let initial_lr = *initial_lr;
                let decay_rate = *decay_rate;
                self.update_learning_rate(initial_lr, decay_rate);
                self.update_model_sgd(input, target)?;
            }
            OnlineLearningStrategy::MemoryReplay { replay_rate, .. } => {
                let replay_rate = *replay_rate;
                self.add_to_memory(input.to_vec(), target.to_vec());
                self.update_model_sgd(input, target)?;

                // Replay from memory
                if rand::random::<f32>() < replay_rate {
                    self.replay_from_memory()?;
                }
            }
        }

        // Track loss
        self.recent_losses.push_back(loss);
        if self.recent_losses.len() > 100 {
            self.recent_losses.pop_front();
        }
        self.running_loss =
            self.recent_losses.iter().sum::<f32>() / self.recent_losses.len() as f32;

        Ok(loss)
    }

    /// Update model with SGD
    fn update_model_sgd(&mut self, input: &[f32], target: &[f32]) -> Result<()> {
        let prediction = self.model.forward(input);
        let loss_gradient = self.model.loss_function.gradient(&prediction, target);
        self.model.backward(&loss_gradient);
        self.updates_performed += 1;
        Ok(())
    }

    /// Update model with mini-batch
    fn update_model_minibatch(&mut self, batch_size: usize) -> Result<()> {
        let batch: Vec<(Vec<f32>, Vec<f32>)> = self
            .memory_buffer
            .iter()
            .take(batch_size)
            .cloned()
            .collect();

        for (input, target) in &batch {
            let prediction = self.model.forward(input);
            let loss_gradient = self.model.loss_function.gradient(&prediction, target);
            self.model.backward(&loss_gradient);
        }

        // Clear batch from buffer
        for _ in 0..batch_size.min(self.memory_buffer.len()) {
            self.memory_buffer.pop_front();
        }

        self.updates_performed += 1;
        Ok(())
    }

    /// Add sample to memory buffer
    fn add_to_memory(&mut self, input: Vec<f32>, target: Vec<f32>) {
        self.memory_buffer.push_back((input, target));

        if self.memory_buffer.len() > self.max_memory_size {
            self.memory_buffer.pop_front();
        }
    }

    /// Replay samples from memory
    fn replay_from_memory(&mut self) -> Result<()> {
        if self.memory_buffer.is_empty() {
            return Ok(());
        }

        let idx = rand::random::<usize>() % self.memory_buffer.len();
        if let Some((input, target)) = self.memory_buffer.get(idx) {
            let prediction = self.model.forward(input);
            let loss_gradient = self.model.loss_function.gradient(&prediction, target);
            self.model.backward(&loss_gradient);
        }

        Ok(())
    }

    /// Update learning rate adaptively
    fn update_learning_rate(&mut self, initial_lr: f32, decay_rate: f32) {
        self.current_learning_rate = initial_lr / (1.0 + decay_rate * self.samples_seen as f32);
    }

    /// Handle concept drift
    fn handle_drift(&mut self) -> Result<()> {
        self.drifts_handled += 1;

        log::warn!(
            "Handling concept drift #{} at sample {}",
            self.drifts_handled,
            self.samples_seen
        );

        match &self.strategy {
            OnlineLearningStrategy::MemoryReplay { .. } => {
                // Clear old memory
                let keep_size = self.memory_buffer.len() / 4;
                while self.memory_buffer.len() > keep_size {
                    self.memory_buffer.pop_front();
                }
                log::info!("Cleared memory buffer, kept {} recent samples", keep_size);
            }
            _ => {
                // Reset learning rate for other strategies
                self.current_learning_rate *= 2.0;
                log::info!(
                    "Increased learning rate to {:.6}",
                    self.current_learning_rate
                );
            }
        }

        Ok(())
    }

    /// Predict on new input
    pub fn predict(&mut self, input: &[f32]) -> Vec<f32> {
        self.model.predict(input)
    }

    /// Get current model performance
    pub fn get_performance(&self) -> f32 {
        self.running_loss
    }

    /// Get drift statistics
    pub fn get_drift_stats(&self) -> (usize, usize, DriftState) {
        (
            self.drift_detector.drift_count,
            self.drift_detector.warning_count,
            self.drift_detector.state,
        )
    }

    /// Reset learner (useful after major drift)
    pub fn reset(&mut self) {
        self.memory_buffer.clear();
        self.recent_losses.clear();
        self.samples_seen = 0;
        self.updates_performed = 0;
        log::info!("Online learner reset");
    }

    /// Get summary
    pub fn summary(&self) -> String {
        let mut summary = String::new();
        summary.push_str("\n╔════════════════════════════════════════════════════════╗\n");
        summary.push_str("║          Online Learning Summary                      ║\n");
        summary.push_str("╚════════════════════════════════════════════════════════╝\n\n");

        summary.push_str(&format!("Strategy: {:?}\n", self.strategy));
        summary.push_str(&format!("Samples seen: {}\n", self.samples_seen));
        summary.push_str(&format!("Updates performed: {}\n", self.updates_performed));
        summary.push_str(&format!(
            "Current learning rate: {:.6}\n",
            self.current_learning_rate
        ));
        summary.push_str(&format!("Running loss: {:.6}\n", self.running_loss));
        summary.push_str(&format!(
            "Memory buffer size: {}\n",
            self.memory_buffer.len()
        ));

        summary.push_str("\n🔄 Drift Detection:\n");
        summary.push_str(&format!("  Method: {:?}\n", self.drift_detector.method));
        summary.push_str(&format!("  State: {:?}\n", self.drift_detector.state));
        summary.push_str(&format!(
            "  Drifts detected: {}\n",
            self.drift_detector.drift_count
        ));
        summary.push_str(&format!(
            "  Warnings: {}\n",
            self.drift_detector.warning_count
        ));
        summary.push_str(&format!("  Drifts handled: {}\n", self.drifts_handled));

        summary
    }
}

/// Stream processor for continuous learning
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamProcessor {
    pub learners: Vec<OnlineLearner>,
    pub ensemble_method: EnsembleMethod,
    pub samples_processed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EnsembleMethod {
    Voting,
    Weighted,
    BestPerformer,
}

impl StreamProcessor {
    pub fn new(learners: Vec<OnlineLearner>, ensemble_method: EnsembleMethod) -> Self {
        Self {
            learners,
            ensemble_method,
            samples_processed: 0,
        }
    }

    /// Process stream sample
    pub fn process(&mut self, input: &[f32], target: &[f32]) -> Result<Vec<f32>> {
        self.samples_processed += 1;

        // Update all learners
        for learner in &mut self.learners {
            learner.partial_fit(input, target)?;
        }

        // Make ensemble prediction
        self.predict(input)
    }

    /// Ensemble prediction
    pub fn predict(&mut self, input: &[f32]) -> Result<Vec<f32>> {
        let predictions: Vec<Vec<f32>> =
            self.learners.iter_mut().map(|l| l.predict(input)).collect();

        if predictions.is_empty() {
            return Err(SraError::InvalidParameter(
                "No learners available".to_string(),
            ));
        }

        let output_size = predictions[0].len();
        let mut ensemble_pred = vec![0.0; output_size];

        match self.ensemble_method {
            EnsembleMethod::Voting | EnsembleMethod::Weighted => {
                // Average predictions
                for pred in &predictions {
                    for i in 0..output_size {
                        ensemble_pred[i] += pred[i];
                    }
                }
                for i in 0..output_size {
                    ensemble_pred[i] /= predictions.len() as f32;
                }
            }
            EnsembleMethod::BestPerformer => {
                // Use prediction from best performing learner
                let best_idx = self
                    .learners
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        a.get_performance()
                            .partial_cmp(&b.get_performance())
                            .unwrap()
                    })
                    .map(|(idx, _)| idx)
                    .unwrap_or(0);
                ensemble_pred = predictions[best_idx].clone();
            }
        }

        Ok(ensemble_pred)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ml::deep_learning::{Activation, LossFunction};

    #[test]
    fn test_drift_detector() {
        let mut detector = DriftDetector::new(DriftDetectionMethod::ErrorRate {
            window_size: 10,
            threshold: 0.5,
        });

        // Low errors - should be stable
        for _ in 0..10 {
            let state = detector.update(0.1);
            assert_eq!(state, DriftState::Stable);
        }

        // High errors - should detect drift
        for _ in 0..10 {
            detector.update(0.9);
        }
        assert!(detector.drift_count > 0);
    }

    #[test]
    fn test_online_learner() {
        let model = DeepNetwork::new(4, 2, LossFunction::MSE)
            .add_dense(8, Activation::ReLU)
            .add_dense(2, Activation::Linear);

        let strategy = OnlineLearningStrategy::SGD {
            learning_rate: 0.01,
        };

        let mut learner = OnlineLearner::new(model, strategy, DriftDetectionMethod::None);

        let input = vec![1.0, 2.0, 3.0, 4.0];
        let target = vec![0.5, 0.7];

        let loss = learner.partial_fit(&input, &target).unwrap();
        assert!(loss >= 0.0);
        assert_eq!(learner.samples_seen, 1);
    }

    #[test]
    fn test_memory_replay() {
        let model = DeepNetwork::new(4, 2, LossFunction::MSE)
            .add_dense(8, Activation::ReLU)
            .add_dense(2, Activation::Linear);

        let strategy = OnlineLearningStrategy::MemoryReplay {
            memory_size: 10,
            replay_rate: 0.5,
            learning_rate: 0.01,
        };

        let mut learner = OnlineLearner::new(model, strategy, DriftDetectionMethod::None);

        for i in 0..20 {
            let input = vec![i as f32; 4];
            let target = vec![i as f32 * 0.5; 2];
            learner.partial_fit(&input, &target).unwrap();
        }

        assert!(learner.memory_buffer.len() <= 10);
        assert_eq!(learner.samples_seen, 20);
    }

    #[test]
    fn test_adaptive_learning_rate() {
        let model = DeepNetwork::new(4, 2, LossFunction::MSE)
            .add_dense(8, Activation::ReLU)
            .add_dense(2, Activation::Linear);

        let strategy = OnlineLearningStrategy::Adaptive {
            initial_lr: 0.1,
            decay_rate: 0.01,
        };

        let mut learner = OnlineLearner::new(model, strategy, DriftDetectionMethod::None);

        let initial_lr = learner.current_learning_rate;

        for i in 0..50 {
            let input = vec![i as f32; 4];
            let target = vec![i as f32 * 0.5; 2];
            learner.partial_fit(&input, &target).unwrap();
        }

        // Learning rate should have decayed
        assert!(learner.current_learning_rate < initial_lr);
    }

    #[test]
    fn test_stream_processor() {
        let model1 = DeepNetwork::new(4, 2, LossFunction::MSE)
            .add_dense(8, Activation::ReLU)
            .add_dense(2, Activation::Linear);

        let model2 = model1.clone();

        let learner1 = OnlineLearner::new(
            model1,
            OnlineLearningStrategy::SGD {
                learning_rate: 0.01,
            },
            DriftDetectionMethod::None,
        );

        let learner2 = OnlineLearner::new(
            model2,
            OnlineLearningStrategy::SGD {
                learning_rate: 0.001,
            },
            DriftDetectionMethod::None,
        );

        let mut processor = StreamProcessor::new(vec![learner1, learner2], EnsembleMethod::Voting);

        let input = vec![1.0, 2.0, 3.0, 4.0];
        let target = vec![0.5, 0.7];

        let prediction = processor.process(&input, &target).unwrap();
        assert_eq!(prediction.len(), 2);
        assert_eq!(processor.samples_processed, 1);
    }
}
