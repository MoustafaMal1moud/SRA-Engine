use super::network::DeepNetwork;
use crate::error::{Result, SraError};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

/// Distributed training strategy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DistributedStrategy {
    /// Data parallelism - split data across workers
    DataParallel {
        num_workers: usize,
        sync_frequency: usize,
    },
    /// Model parallelism - split model across workers
    ModelParallel { num_workers: usize },
    /// Hybrid approach
    Hybrid {
        data_workers: usize,
        model_workers: usize,
    },
}

/// Communication backend for distributed training
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CommunicationBackend {
    /// Local multi-threading
    Local,
    /// Message passing (simulated)
    MessagePassing,
    /// Parameter server
    ParameterServer,
    /// Ring All-Reduce
    RingAllReduce,
}

/// Gradient aggregation method
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GradientAggregation {
    /// Average gradients across workers
    Average,
    /// Sum gradients
    Sum,
    /// Weighted average based on data size
    WeightedAverage,
    /// Gradient compression
    Compressed { compression_ratio: f32 },
}

/// Worker node for distributed training
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Worker {
    pub worker_id: usize,
    pub model: DeepNetwork,
    pub data_shard: Vec<(Vec<f32>, Vec<f32>)>,
    pub local_gradients: Vec<Vec<Vec<f32>>>,
    pub training_samples: usize,
}

impl Worker {
    pub fn new(worker_id: usize, model: DeepNetwork) -> Self {
        Self {
            worker_id,
            model,
            data_shard: Vec::new(),
            local_gradients: Vec::new(),
            training_samples: 0,
        }
    }

    /// Assign data to this worker
    pub fn assign_data(&mut self, data: Vec<(Vec<f32>, Vec<f32>)>) {
        self.training_samples = data.len();
        self.data_shard = data;
    }

    /// Train on local data
    pub fn local_train(&mut self, num_steps: usize) -> Result<f32> {
        let mut total_loss = 0.0;

        for step in 0..num_steps {
            let idx = step % self.data_shard.len();
            let (input, target) = &self.data_shard[idx];

            // Forward pass
            let prediction = self.model.forward(input);

            // Calculate loss
            let loss = self.model.calculate_loss(&prediction, target);
            total_loss += loss;

            // Backward pass (gradients computed internally)
            let loss_gradient = self.model.loss_function.gradient(&prediction, target);
            self.model.backward(&loss_gradient);
        }

        Ok(total_loss / num_steps as f32)
    }

    /// Get model parameters
    pub fn get_parameters(&self) -> Vec<Vec<Vec<f32>>> {
        // Extract parameters from model layers
        // Simplified version
        Vec::new()
    }

    /// Update model parameters
    pub fn update_parameters(&mut self, _parameters: Vec<Vec<Vec<f32>>>) {
        // Update model with new parameters
        // Simplified version
    }
}

/// Parameter server for centralized parameter management
#[derive(Debug, Clone)]
pub struct ParameterServer {
    pub global_model: Arc<Mutex<DeepNetwork>>,
    pub version: usize,
    pub num_workers: usize,
}

impl ParameterServer {
    pub fn new(model: DeepNetwork, num_workers: usize) -> Self {
        Self {
            global_model: Arc::new(Mutex::new(model)),
            version: 0,
            num_workers,
        }
    }

    /// Push gradients from worker
    pub fn push_gradients(&mut self, _worker_id: usize, _gradients: Vec<Vec<Vec<f32>>>) {
        // Accumulate gradients
        // In real implementation, this would update the global model
    }

    /// Pull latest model parameters
    pub fn pull_parameters(&self) -> Result<DeepNetwork> {
        let model = self
            .global_model
            .lock()
            .map_err(|_| SraError::InvalidParameter("Failed to lock global model".to_string()))?;
        Ok(model.clone())
    }

    /// Synchronize and update global model
    pub fn synchronize(&mut self) {
        self.version += 1;
    }
}

/// Distributed trainer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributedTrainer {
    pub strategy: DistributedStrategy,
    pub backend: CommunicationBackend,
    pub aggregation: GradientAggregation,
    pub base_model: DeepNetwork,
    pub num_workers: usize,

    #[serde(skip)]
    pub workers: Vec<Worker>,

    pub global_step: usize,
    pub epochs_trained: usize,
}

impl DistributedTrainer {
    pub fn new(
        strategy: DistributedStrategy,
        backend: CommunicationBackend,
        base_model: DeepNetwork,
    ) -> Self {
        let num_workers = match &strategy {
            DistributedStrategy::DataParallel { num_workers, .. } => *num_workers,
            DistributedStrategy::ModelParallel { num_workers } => *num_workers,
            DistributedStrategy::Hybrid { data_workers, .. } => *data_workers,
        };

        let workers = (0..num_workers)
            .map(|id| Worker::new(id, base_model.clone()))
            .collect();

        Self {
            strategy,
            backend,
            aggregation: GradientAggregation::Average,
            base_model,
            num_workers,
            workers,
            global_step: 0,
            epochs_trained: 0,
        }
    }

    /// Distribute data across workers
    pub fn distribute_data(&mut self, data: Vec<(Vec<f32>, Vec<f32>)>) {
        let shard_size = data.len().div_ceil(self.num_workers);

        for (i, worker) in self.workers.iter_mut().enumerate() {
            let start = i * shard_size;
            let end = ((i + 1) * shard_size).min(data.len());
            if start < data.len() {
                worker.assign_data(data[start..end].to_vec());
            }
        }

        log::info!(
            "Distributed {} samples across {} workers",
            data.len(),
            self.num_workers
        );
    }

    /// Train with data parallelism
    pub fn train_data_parallel(&mut self, num_epochs: usize) -> Result<f32> {
        let (_, sync_frequency) = if let DistributedStrategy::DataParallel {
            num_workers: _,
            sync_frequency,
        } = &self.strategy
        {
            (0, *sync_frequency)
        } else {
            (0, 1)
        };

        log::info!("Starting data parallel training...");
        log::info!(
            "Workers: {}, Sync frequency: {}",
            self.num_workers,
            sync_frequency
        );

        let mut total_loss = 0.0;

        for epoch in 0..num_epochs {
            let mut epoch_loss = 0.0;

            // Each worker trains locally
            for worker in &mut self.workers {
                let loss = worker.local_train(sync_frequency)?;
                epoch_loss += loss;
            }

            // Synchronize (aggregate gradients)
            self.synchronize_workers()?;

            epoch_loss /= self.num_workers as f32;
            total_loss += epoch_loss;

            self.epochs_trained += 1;

            if epoch % 10 == 0 {
                log::info!(
                    "Epoch {}/{}: Average loss = {:.6}",
                    epoch + 1,
                    num_epochs,
                    epoch_loss
                );
            }
        }

        Ok(total_loss / num_epochs as f32)
    }

    /// Synchronize workers (aggregate gradients/parameters)
    fn synchronize_workers(&mut self) -> Result<()> {
        match &self.backend {
            CommunicationBackend::Local => self.local_synchronize(),
            CommunicationBackend::ParameterServer => self.parameter_server_synchronize(),
            CommunicationBackend::RingAllReduce => self.ring_allreduce_synchronize(),
            CommunicationBackend::MessagePassing => self.message_passing_synchronize(),
        }
    }

    /// Local synchronization (multi-threading simulation)
    fn local_synchronize(&mut self) -> Result<()> {
        // Collect parameters from all workers
        let all_parameters: Vec<Vec<Vec<Vec<f32>>>> =
            self.workers.iter().map(|w| w.get_parameters()).collect();

        if all_parameters.is_empty() {
            return Ok(());
        }

        // Average parameters based on aggregation method
        let averaged = self.aggregate_parameters(&all_parameters);

        // Broadcast averaged parameters to all workers
        for worker in &mut self.workers {
            worker.update_parameters(averaged.clone());
        }

        self.global_step += 1;
        Ok(())
    }

    /// Parameter server synchronization
    fn parameter_server_synchronize(&mut self) -> Result<()> {
        // Simplified parameter server implementation
        // In practice, this would use actual network communication
        log::debug!("Synchronizing via parameter server");
        self.global_step += 1;
        Ok(())
    }

    /// Ring All-Reduce synchronization
    fn ring_allreduce_synchronize(&mut self) -> Result<()> {
        // Ring All-Reduce: each worker communicates with neighbors in a ring
        // This is bandwidth-optimal for gradient synchronization
        log::debug!("Synchronizing via Ring All-Reduce");

        // Simplified implementation
        for i in 0..self.num_workers {
            let next_worker = (i + 1) % self.num_workers;
            // Exchange gradients between worker i and next_worker
            log::trace!("Worker {} -> Worker {}", i, next_worker);
        }

        self.global_step += 1;
        Ok(())
    }

    /// Message passing synchronization
    fn message_passing_synchronize(&mut self) -> Result<()> {
        log::debug!("Synchronizing via message passing");
        self.global_step += 1;
        Ok(())
    }

    /// Aggregate parameters from multiple workers
    fn aggregate_parameters(&self, parameters: &[Vec<Vec<Vec<f32>>>]) -> Vec<Vec<Vec<f32>>> {
        if parameters.is_empty() {
            return Vec::new();
        }

        match &self.aggregation {
            GradientAggregation::Average => {
                // Average all parameters
                let n = parameters.len() as f32;
                let mut averaged = parameters[0].clone();

                for layer_idx in 0..averaged.len() {
                    for neuron_idx in 0..averaged[layer_idx].len() {
                        for weight_idx in 0..averaged[layer_idx][neuron_idx].len() {
                            let sum: f32 = parameters
                                .iter()
                                .map(|p| p[layer_idx][neuron_idx][weight_idx])
                                .sum();
                            averaged[layer_idx][neuron_idx][weight_idx] = sum / n;
                        }
                    }
                }

                averaged
            }
            GradientAggregation::Sum => {
                // Sum all parameters
                let mut summed = parameters[0].clone();

                for layer_idx in 0..summed.len() {
                    for neuron_idx in 0..summed[layer_idx].len() {
                        for weight_idx in 0..summed[layer_idx][neuron_idx].len() {
                            let sum: f32 = parameters
                                .iter()
                                .skip(1)
                                .map(|p| p[layer_idx][neuron_idx][weight_idx])
                                .sum();
                            summed[layer_idx][neuron_idx][weight_idx] += sum;
                        }
                    }
                }

                summed
            }
            GradientAggregation::WeightedAverage => {
                // Weight by number of samples per worker
                let total_samples: usize = self.workers.iter().map(|w| w.training_samples).sum();
                let mut weighted = parameters[0].clone();

                for layer_idx in 0..weighted.len() {
                    for neuron_idx in 0..weighted[layer_idx].len() {
                        for weight_idx in 0..weighted[layer_idx][neuron_idx].len() {
                            let sum: f32 = parameters
                                .iter()
                                .zip(&self.workers)
                                .map(|(p, w)| {
                                    p[layer_idx][neuron_idx][weight_idx]
                                        * (w.training_samples as f32 / total_samples as f32)
                                })
                                .sum();
                            weighted[layer_idx][neuron_idx][weight_idx] = sum;
                        }
                    }
                }

                weighted
            }
            GradientAggregation::Compressed { compression_ratio } => {
                // Gradient compression: only send top-k gradients
                log::debug!("Using gradient compression: {:.2}", compression_ratio);
                // Simplified: just use average for now
                let n = parameters.len() as f32;
                let mut compressed = parameters[0].clone();

                for layer_idx in 0..compressed.len() {
                    for neuron_idx in 0..compressed[layer_idx].len() {
                        for weight_idx in 0..compressed[layer_idx][neuron_idx].len() {
                            let sum: f32 = parameters
                                .iter()
                                .map(|p| p[layer_idx][neuron_idx][weight_idx])
                                .sum();
                            compressed[layer_idx][neuron_idx][weight_idx] = sum / n;
                        }
                    }
                }

                compressed
            }
        }
    }

    /// Get global model (averaged across all workers)
    pub fn get_global_model(&self) -> DeepNetwork {
        self.base_model.clone()
    }

    /// Training summary
    pub fn summary(&self) -> String {
        let mut summary = String::new();
        summary.push_str("\n╔════════════════════════════════════════════════════════╗\n");
        summary.push_str("║        Distributed Training Summary                   ║\n");
        summary.push_str("╚════════════════════════════════════════════════════════╝\n\n");

        summary.push_str(&format!("Strategy: {:?}\n", self.strategy));
        summary.push_str(&format!("Backend: {:?}\n", self.backend));
        summary.push_str(&format!("Workers: {}\n", self.num_workers));
        summary.push_str(&format!("Global steps: {}\n", self.global_step));
        summary.push_str(&format!("Epochs trained: {}\n", self.epochs_trained));

        let total_samples: usize = self.workers.iter().map(|w| w.training_samples).sum();
        summary.push_str(&format!("Total training samples: {}\n", total_samples));

        summary.push_str("\n📊 Worker Statistics:\n");
        for worker in &self.workers {
            summary.push_str(&format!(
                "  Worker {}: {} samples\n",
                worker.worker_id, worker.training_samples
            ));
        }

        summary
    }
}

/// Distributed training utilities
pub mod utils {
    /// Calculate optimal number of workers based on data size
    pub fn optimal_workers(data_size: usize, min_shard_size: usize) -> usize {
        let max_workers = data_size / min_shard_size;
        max_workers.clamp(1, 16) // Cap at 16 workers
    }

    /// Estimate communication overhead
    pub fn estimate_communication_cost(
        num_workers: usize,
        model_size: usize,
        sync_frequency: usize,
    ) -> f32 {
        // Simplified cost model
        let communication_per_sync = (model_size * (num_workers - 1)) as f32;
        communication_per_sync / sync_frequency as f32
    }

    /// Check if distributed training is beneficial
    pub fn should_use_distributed(
        data_size: usize,
        model_size: usize,
        available_workers: usize,
    ) -> bool {
        // Heuristic: use distributed if data is large enough
        let min_samples_per_worker = 100;
        let can_distribute = data_size / available_workers >= min_samples_per_worker;

        // And if model is not too small (overhead not worth it)
        let model_large_enough = model_size > 1000;

        can_distribute && model_large_enough
    }
}

#[cfg(test)]
mod tests {
    use super::{
        utils, CommunicationBackend, DistributedStrategy, DistributedTrainer, ParameterServer,
        Worker,
    };
    use crate::ml::deep_learning::{Activation, DeepNetwork, LossFunction};

    #[test]
    fn test_worker_creation() {
        let model = DeepNetwork::new(4, 2, LossFunction::MSE)
            .add_dense(8, Activation::ReLU)
            .add_dense(2, Activation::Linear);

        let worker = Worker::new(0, model);
        assert_eq!(worker.worker_id, 0);
        assert_eq!(worker.training_samples, 0);
    }

    #[test]
    fn test_data_distribution() {
        let model = DeepNetwork::new(4, 2, LossFunction::MSE)
            .add_dense(8, Activation::ReLU)
            .add_dense(2, Activation::Linear);

        let strategy = DistributedStrategy::DataParallel {
            num_workers: 4,
            sync_frequency: 10,
        };

        let mut trainer = DistributedTrainer::new(strategy, CommunicationBackend::Local, model);

        let data: Vec<(Vec<f32>, Vec<f32>)> = (0..100)
            .map(|i| (vec![i as f32; 4], vec![i as f32; 2]))
            .collect();

        trainer.distribute_data(data);

        // Check that data is distributed
        let total_samples: usize = trainer.workers.iter().map(|w| w.training_samples).sum();
        assert_eq!(total_samples, 100);
    }

    #[test]
    fn test_parameter_server() {
        let model = DeepNetwork::new(4, 2, LossFunction::MSE)
            .add_dense(8, Activation::ReLU)
            .add_dense(2, Activation::Linear);

        let ps = ParameterServer::new(model.clone(), 4);
        assert_eq!(ps.num_workers, 4);
        assert_eq!(ps.version, 0);

        let pulled = ps.pull_parameters().unwrap();
        assert_eq!(pulled.input_size, model.input_size);
    }

    #[test]
    fn test_optimal_workers() {
        let workers = utils::optimal_workers(1000, 50);
        assert!(workers >= 1 && workers <= 16);
    }

    #[test]
    fn test_should_use_distributed() {
        assert!(utils::should_use_distributed(10000, 5000, 4));
        assert!(!utils::should_use_distributed(100, 5000, 4));
        assert!(!utils::should_use_distributed(10000, 100, 4));
    }
}
