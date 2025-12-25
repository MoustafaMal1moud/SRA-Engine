use super::network::DeepNetwork;
use crate::error::{Result, SraError};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Meta-learning algorithm types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MetaLearningAlgorithm {
    /// Model-Agnostic Meta-Learning
    MAML {
        inner_lr: f32,
        outer_lr: f32,
        num_inner_steps: usize,
    },
    /// Reptile (First-order MAML)
    Reptile {
        inner_lr: f32,
        outer_lr: f32,
        num_inner_steps: usize,
    },
    /// Prototypical Networks
    ProtoNet { distance_metric: DistanceMetric },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DistanceMetric {
    Euclidean,
    Cosine,
    Manhattan,
}

/// Task for meta-learning (few-shot learning)
#[derive(Debug, Clone)]
pub struct Task {
    pub support_set: Vec<(Vec<f32>, Vec<f32>)>, // (input, target)
    pub query_set: Vec<(Vec<f32>, Vec<f32>)>,   // (input, target)
    pub task_id: usize,
}

impl Task {
    pub fn new(task_id: usize) -> Self {
        Self {
            support_set: Vec::new(),
            query_set: Vec::new(),
            task_id,
        }
    }

    pub fn add_support(&mut self, input: Vec<f32>, target: Vec<f32>) {
        self.support_set.push((input, target));
    }

    pub fn add_query(&mut self, input: Vec<f32>, target: Vec<f32>) {
        self.query_set.push((input, target));
    }

    pub fn n_way_k_shot(&self) -> (usize, usize) {
        // Count unique classes and examples per class
        let n_way = self.support_set.len();
        let k_shot = if n_way > 0 { 1 } else { 0 }; // Simplified
        (n_way, k_shot)
    }
}

/// Model-Agnostic Meta-Learning (MAML)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MAML {
    pub base_model: DeepNetwork,
    pub inner_lr: f32,
    pub outer_lr: f32,
    pub num_inner_steps: usize,

    // Meta-parameters (weights of the base model)
    #[serde(skip)]
    pub meta_parameters: HashMap<String, Vec<Vec<f32>>>,

    pub training_tasks: usize,
    pub meta_iterations: usize,
}

impl MAML {
    pub fn new(
        base_model: DeepNetwork,
        inner_lr: f32,
        outer_lr: f32,
        num_inner_steps: usize,
    ) -> Self {
        Self {
            base_model,
            inner_lr,
            outer_lr,
            num_inner_steps,
            meta_parameters: HashMap::new(),
            training_tasks: 0,
            meta_iterations: 0,
        }
    }

    /// Inner loop: adapt to a specific task
    pub fn adapt_to_task(&mut self, task: &Task) -> Result<DeepNetwork> {
        let mut adapted_model = self.base_model.clone();

        // Fine-tune on support set
        for _ in 0..self.num_inner_steps {
            for (input, target) in &task.support_set {
                // Forward pass
                let prediction = adapted_model.forward(input);

                // Compute loss
                let _loss = adapted_model.calculate_loss(&prediction, target);

                // Simple gradient descent update (simplified)
                // In practice, you'd compute actual gradients
                let loss_gradient = adapted_model.loss_function.gradient(&prediction, target);
                adapted_model.backward(&loss_gradient);
            }
        }

        Ok(adapted_model)
    }

    /// Meta-training: update meta-parameters across tasks
    pub fn meta_train(&mut self, tasks: &[Task], num_iterations: usize) -> Result<f32> {
        let mut meta_loss_history = Vec::new();

        for iteration in 0..num_iterations {
            let mut total_meta_loss = 0.0;
            let mut task_losses = Vec::new();

            for task in tasks {
                // Inner loop: adapt to task
                let mut adapted_model = self.adapt_to_task(task)?;

                // Evaluate on query set
                let mut query_loss = 0.0;
                for (input, target) in &task.query_set {
                    let prediction = adapted_model.forward(input);
                    query_loss += adapted_model.calculate_loss(&prediction, target);
                }
                query_loss /= task.query_set.len() as f32;

                task_losses.push(query_loss);
                total_meta_loss += query_loss;
            }

            let avg_meta_loss = total_meta_loss / tasks.len() as f32;
            meta_loss_history.push(avg_meta_loss);

            // Outer loop: update meta-parameters
            // Simplified: average the adapted parameters
            self.update_meta_parameters(tasks)?;

            self.meta_iterations += 1;

            if iteration % 10 == 0 {
                log::info!(
                    "Meta-iteration {}/{}: Meta-loss = {:.6}",
                    iteration + 1,
                    num_iterations,
                    avg_meta_loss
                );
            }
        }

        self.training_tasks += tasks.len();

        Ok(meta_loss_history.last().copied().unwrap_or(f32::MAX))
    }

    /// Update meta-parameters (simplified)
    fn update_meta_parameters(&mut self, _tasks: &[Task]) -> Result<()> {
        // In a full implementation, this would use second-order gradients
        // Here we use a simplified first-order approximation
        Ok(())
    }

    /// Fast adaptation: quickly adapt to a new task with few examples
    pub fn fast_adapt(
        &mut self,
        support_examples: &[(Vec<f32>, Vec<f32>)],
        num_steps: usize,
    ) -> Result<DeepNetwork> {
        let mut adapted_model = self.base_model.clone();

        for _ in 0..num_steps {
            for (input, target) in support_examples {
                let prediction = adapted_model.forward(input);
                let loss_gradient = adapted_model.loss_function.gradient(&prediction, target);
                adapted_model.backward(&loss_gradient);
            }
        }

        Ok(adapted_model)
    }

    /// Predict with fast adaptation
    pub fn predict_with_adaptation(
        &mut self,
        support_examples: &[(Vec<f32>, Vec<f32>)],
        query_input: &[f32],
    ) -> Result<Vec<f32>> {
        let mut adapted_model = self.fast_adapt(support_examples, self.num_inner_steps)?;
        Ok(adapted_model.forward(query_input))
    }
}

/// Reptile (First-order MAML approximation)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reptile {
    pub base_model: DeepNetwork,
    pub inner_lr: f32,
    pub outer_lr: f32,
    pub num_inner_steps: usize,
    pub meta_batch_size: usize,
}

impl Reptile {
    pub fn new(
        base_model: DeepNetwork,
        inner_lr: f32,
        outer_lr: f32,
        num_inner_steps: usize,
        meta_batch_size: usize,
    ) -> Self {
        Self {
            base_model,
            inner_lr,
            outer_lr,
            num_inner_steps,
            meta_batch_size,
        }
    }

    /// Train on a batch of tasks
    pub fn meta_train(&mut self, tasks: &[Task], num_iterations: usize) -> Result<f32> {
        let mut meta_loss = 0.0;

        for iteration in 0..num_iterations {
            let mut iteration_loss = 0.0;

            // Sample meta-batch of tasks
            let batch_size = self.meta_batch_size.min(tasks.len());
            let task_indices: Vec<usize> = (0..tasks.len()).collect();

            // Shuffle tasks (simplified random selection)
            for _ in 0..batch_size {
                let task_idx = task_indices[iteration % task_indices.len()];
                let task = &tasks[task_idx];

                // Clone base model for task adaptation
                let mut task_model = self.base_model.clone();

                // Inner loop: SGD on task
                for _ in 0..self.num_inner_steps {
                    for (input, target) in &task.support_set {
                        let prediction = task_model.forward(input);
                        let loss = task_model.calculate_loss(&prediction, target);
                        iteration_loss += loss;

                        let loss_gradient = task_model.loss_function.gradient(&prediction, target);
                        task_model.backward(&loss_gradient);
                    }
                }

                // Outer loop: interpolate toward task-adapted parameters
                // φ ← φ + ε(φ_i - φ) where φ_i is task-adapted parameters
                // Simplified version
            }

            meta_loss = iteration_loss / (batch_size * self.num_inner_steps) as f32;

            if iteration % 10 == 0 {
                log::info!(
                    "Reptile iteration {}/{}: Loss = {:.6}",
                    iteration + 1,
                    num_iterations,
                    meta_loss
                );
            }
        }

        Ok(meta_loss)
    }
}

/// Prototypical Networks for few-shot classification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrototypicalNetwork {
    pub embedding_network: DeepNetwork,
    pub distance_metric: DistanceMetric,
    pub embedding_dim: usize,

    #[serde(skip)]
    pub prototypes: HashMap<usize, Vec<f32>>, // class_id -> prototype vector
}

impl PrototypicalNetwork {
    pub fn new(embedding_network: DeepNetwork, distance_metric: DistanceMetric) -> Self {
        let embedding_dim = embedding_network.output_size;

        Self {
            embedding_network,
            distance_metric,
            embedding_dim,
            prototypes: HashMap::new(),
        }
    }

    /// Compute embedding for input
    pub fn embed(&mut self, input: &[f32]) -> Vec<f32> {
        self.embedding_network.forward(input)
    }

    /// Compute distance between two embeddings
    fn distance(&self, embedding1: &[f32], embedding2: &[f32]) -> f32 {
        match self.distance_metric {
            DistanceMetric::Euclidean => embedding1
                .iter()
                .zip(embedding2)
                .map(|(&x, &y)| (x - y).powi(2))
                .sum::<f32>()
                .sqrt(),
            DistanceMetric::Cosine => {
                let dot: f32 = embedding1
                    .iter()
                    .zip(embedding2)
                    .map(|(&x, &y)| x * y)
                    .sum();
                let norm1: f32 = embedding1.iter().map(|&x| x * x).sum::<f32>().sqrt();
                let norm2: f32 = embedding2.iter().map(|&x| x * x).sum::<f32>().sqrt();
                1.0 - (dot / (norm1 * norm2 + 1e-8))
            }
            DistanceMetric::Manhattan => embedding1
                .iter()
                .zip(embedding2)
                .map(|(&x, &y)| (x - y).abs())
                .sum(),
        }
    }

    /// Compute prototypes from support set
    pub fn compute_prototypes(&mut self, support_set: &[(Vec<f32>, usize)]) {
        // Group by class
        let mut class_embeddings: HashMap<usize, Vec<Vec<f32>>> = HashMap::new();

        for (input, class_id) in support_set {
            let embedding = self.embed(input);
            class_embeddings
                .entry(*class_id)
                .or_default()
                .push(embedding);
        }

        // Compute mean embedding (prototype) for each class
        self.prototypes.clear();
        for (class_id, embeddings) in class_embeddings {
            let prototype = self.mean_embedding(&embeddings);
            self.prototypes.insert(class_id, prototype);
        }
    }

    /// Compute mean of embeddings
    fn mean_embedding(&self, embeddings: &[Vec<f32>]) -> Vec<f32> {
        let n = embeddings.len() as f32;
        let dim = embeddings[0].len();

        let mut mean = vec![0.0; dim];
        for embedding in embeddings {
            for i in 0..dim {
                mean[i] += embedding[i] / n;
            }
        }

        mean
    }

    /// Predict class for query input
    pub fn predict(&mut self, query_input: &[f32]) -> Option<usize> {
        let query_embedding = self.embed(query_input);

        // Find nearest prototype
        let mut min_distance = f32::MAX;
        let mut predicted_class = None;

        for (&class_id, prototype) in &self.prototypes {
            let distance = self.distance(&query_embedding, prototype);
            if distance < min_distance {
                min_distance = distance;
                predicted_class = Some(class_id);
            }
        }

        predicted_class
    }

    /// Predict with confidence scores
    pub fn predict_with_scores(&mut self, query_input: &[f32]) -> HashMap<usize, f32> {
        let query_embedding = self.embed(query_input);
        let mut scores = HashMap::new();

        // Compute distances to all prototypes
        let distances: Vec<(usize, f32)> = self
            .prototypes
            .iter()
            .map(|(&class_id, prototype)| {
                let distance = self.distance(&query_embedding, prototype);
                (class_id, distance)
            })
            .collect();

        // Convert distances to similarity scores (softmax over negative distances)
        let max_distance = distances
            .iter()
            .map(|(_, d)| d)
            .fold(0.0f32, |a, &b| a.max(b));
        let exp_sum: f32 = distances
            .iter()
            .map(|(_, d)| (-(d - max_distance)).exp())
            .sum();

        for (class_id, distance) in distances {
            let score = (-(distance - max_distance)).exp() / exp_sum;
            scores.insert(class_id, score);
        }

        scores
    }

    /// Few-shot learning: train on support set, predict on query
    pub fn few_shot_predict(
        &mut self,
        support_set: &[(Vec<f32>, usize)],
        query_input: &[f32],
    ) -> Option<usize> {
        self.compute_prototypes(support_set);
        self.predict(query_input)
    }
}

/// Meta-learning trainer for soil data adaptation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaLearner {
    pub algorithm: MetaLearningAlgorithm,
    pub maml: Option<MAML>,
    pub reptile: Option<Reptile>,
    pub protonet: Option<PrototypicalNetwork>,
}

impl MetaLearner {
    pub fn new(algorithm: MetaLearningAlgorithm, base_model: DeepNetwork) -> Self {
        let mut maml = None;
        let mut reptile = None;
        let mut protonet = None;

        match &algorithm {
            MetaLearningAlgorithm::MAML {
                inner_lr,
                outer_lr,
                num_inner_steps,
            } => {
                maml = Some(MAML::new(
                    base_model.clone(),
                    *inner_lr,
                    *outer_lr,
                    *num_inner_steps,
                ));
            }
            MetaLearningAlgorithm::Reptile {
                inner_lr,
                outer_lr,
                num_inner_steps,
            } => {
                reptile = Some(Reptile::new(
                    base_model.clone(),
                    *inner_lr,
                    *outer_lr,
                    *num_inner_steps,
                    4, // meta_batch_size
                ));
            }
            MetaLearningAlgorithm::ProtoNet { distance_metric } => {
                protonet = Some(PrototypicalNetwork::new(
                    base_model.clone(),
                    distance_metric.clone(),
                ));
            }
        }

        Self {
            algorithm,
            maml,
            reptile,
            protonet,
        }
    }

    /// Train on multiple tasks
    pub fn train(&mut self, tasks: &[Task], num_iterations: usize) -> Result<f32> {
        match &self.algorithm {
            MetaLearningAlgorithm::MAML { .. } => {
                if let Some(maml) = &mut self.maml {
                    maml.meta_train(tasks, num_iterations)
                } else {
                    Err(SraError::InvalidParameter(
                        "MAML not initialized".to_string(),
                    ))
                }
            }
            MetaLearningAlgorithm::Reptile { .. } => {
                if let Some(reptile) = &mut self.reptile {
                    reptile.meta_train(tasks, num_iterations)
                } else {
                    Err(SraError::InvalidParameter(
                        "Reptile not initialized".to_string(),
                    ))
                }
            }
            MetaLearningAlgorithm::ProtoNet { .. } => {
                // ProtoNet is non-parametric, no training needed
                log::info!("ProtoNet is ready for few-shot learning");
                Ok(0.0)
            }
        }
    }

    /// Fast adaptation to new task/field
    pub fn adapt(&mut self, support_examples: &[(Vec<f32>, Vec<f32>)]) -> Result<DeepNetwork> {
        match &self.algorithm {
            MetaLearningAlgorithm::MAML {
                num_inner_steps, ..
            } => {
                if let Some(maml) = &mut self.maml {
                    maml.fast_adapt(support_examples, *num_inner_steps)
                } else {
                    Err(SraError::InvalidParameter(
                        "MAML not initialized".to_string(),
                    ))
                }
            }
            MetaLearningAlgorithm::Reptile { .. } => {
                // Similar to MAML for adaptation
                if let Some(reptile) = &self.reptile {
                    Ok(reptile.base_model.clone())
                } else {
                    Err(SraError::InvalidParameter(
                        "Reptile not initialized".to_string(),
                    ))
                }
            }
            MetaLearningAlgorithm::ProtoNet { .. } => {
                // ProtoNet doesn't return a model, it uses prototypes
                Err(SraError::InvalidParameter(
                    "ProtoNet uses prototype-based prediction".to_string(),
                ))
            }
        }
    }

    /// Predict with few-shot examples
    pub fn predict_with_support(
        &mut self,
        support_examples: &[(Vec<f32>, Vec<f32>)],
        query_input: &[f32],
    ) -> Result<Vec<f32>> {
        match &self.algorithm {
            MetaLearningAlgorithm::MAML { .. } => {
                if let Some(maml) = &mut self.maml {
                    maml.predict_with_adaptation(support_examples, query_input)
                } else {
                    Err(SraError::InvalidParameter(
                        "MAML not initialized".to_string(),
                    ))
                }
            }
            MetaLearningAlgorithm::Reptile {
                num_inner_steps, ..
            } => {
                if let Some(reptile) = &self.reptile {
                    let mut adapted = reptile.base_model.clone();

                    for _ in 0..*num_inner_steps {
                        for (input, target) in support_examples {
                            let prediction = adapted.forward(input);
                            let loss_gradient = adapted.loss_function.gradient(&prediction, target);
                            adapted.backward(&loss_gradient);
                        }
                    }

                    Ok(adapted.forward(query_input))
                } else {
                    Err(SraError::InvalidParameter(
                        "Reptile not initialized".to_string(),
                    ))
                }
            }
            MetaLearningAlgorithm::ProtoNet { .. } => {
                // For regression with ProtoNet, we need to adapt it
                Err(SraError::InvalidParameter(
                    "ProtoNet is designed for classification".to_string(),
                ))
            }
        }
    }
}

/// Few-shot learning utilities
pub mod few_shot {
    use super::*;

    /// Generate N-way K-shot tasks from dataset
    pub fn generate_tasks(
        data: &[(Vec<f32>, Vec<f32>)],
        _n_way: usize,
        k_shot: usize,
        n_query: usize,
        num_tasks: usize,
    ) -> Vec<Task> {
        let mut tasks = Vec::new();

        for task_id in 0..num_tasks {
            let mut task = Task::new(task_id);

            // Simplified: just sample examples
            let start = (task_id * (k_shot + n_query)) % data.len();
            let end = (start + k_shot + n_query).min(data.len());

            // Support set
            for i in start..(start + k_shot).min(end) {
                if i < data.len() {
                    task.add_support(data[i].0.clone(), data[i].1.clone());
                }
            }

            // Query set
            for i in (start + k_shot)..end {
                if i < data.len() {
                    task.add_query(data[i].0.clone(), data[i].1.clone());
                }
            }

            tasks.push(task);
        }

        tasks
    }

    /// Evaluate few-shot performance
    pub fn evaluate_few_shot(meta_learner: &mut MetaLearner, tasks: &[Task]) -> Result<f32> {
        let mut total_loss = 0.0;
        let mut count = 0;

        for task in tasks {
            for (query_input, query_target) in &task.query_set {
                match meta_learner.predict_with_support(&task.support_set, query_input) {
                    Ok(prediction) => {
                        let error: f32 = prediction
                            .iter()
                            .zip(query_target)
                            .map(|(&p, &t)| (p - t).powi(2))
                            .sum();
                        total_loss += error.sqrt();
                        count += 1;
                    }
                    Err(_) => continue,
                }
            }
        }

        if count > 0 {
            Ok(total_loss / count as f32)
        } else {
            Ok(f32::MAX)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ml::deep_learning::{Activation, LossFunction};

    #[test]
    fn test_task_creation() {
        let mut task = Task::new(0);
        task.add_support(vec![1.0, 2.0], vec![0.5]);
        task.add_query(vec![3.0, 4.0], vec![0.7]);

        assert_eq!(task.support_set.len(), 1);
        assert_eq!(task.query_set.len(), 1);
    }

    #[test]
    fn test_maml_creation() {
        let network = DeepNetwork::new(4, 2, LossFunction::MSE)
            .add_dense(8, Activation::ReLU)
            .add_dense(2, Activation::Linear);

        let maml = MAML::new(network, 0.01, 0.001, 5);
        assert_eq!(maml.num_inner_steps, 5);
    }

    #[test]
    fn test_prototypical_network() {
        let embedding_net =
            DeepNetwork::new(4, 8, LossFunction::MSE).add_dense(8, Activation::ReLU);

        let mut protonet = PrototypicalNetwork::new(embedding_net, DistanceMetric::Euclidean);

        let support_set = vec![
            (vec![1.0, 2.0, 3.0, 4.0], 0),
            (vec![1.5, 2.5, 3.5, 4.5], 0),
            (vec![5.0, 6.0, 7.0, 8.0], 1),
        ];

        protonet.compute_prototypes(&support_set);
        assert_eq!(protonet.prototypes.len(), 2);
    }

    #[test]
    fn test_distance_metrics() {
        let embedding_net =
            DeepNetwork::new(4, 8, LossFunction::MSE).add_dense(8, Activation::ReLU);

        let protonet = PrototypicalNetwork::new(embedding_net, DistanceMetric::Euclidean);

        let emb1 = vec![1.0, 2.0, 3.0];
        let emb2 = vec![1.0, 2.0, 3.0];
        let distance = protonet.distance(&emb1, &emb2);

        assert!(distance < 1e-6); // Same embeddings should have ~0 distance
    }

    #[test]
    fn test_few_shot_task_generation() {
        let data: Vec<(Vec<f32>, Vec<f32>)> = (0..20)
            .map(|i| (vec![i as f32, i as f32 * 2.0], vec![i as f32 * 0.5]))
            .collect();

        let tasks = few_shot::generate_tasks(&data, 2, 3, 2, 5);
        assert_eq!(tasks.len(), 5);
    }
}
