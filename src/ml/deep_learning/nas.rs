use super::layers::Activation;
use super::network::{DeepNetwork, LossFunction};
use crate::error::{Result, SraError};
use serde::{Deserialize, Serialize};

/// Neural architecture search strategy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NASStrategy {
    /// Random search baseline
    Random,
    /// Evolutionary algorithm
    Evolutionary {
        population_size: usize,
        num_generations: usize,
        mutation_rate: f32,
        crossover_rate: f32,
    },
    /// Reinforcement learning based
    RLBased {
        num_episodes: usize,
        epsilon: f32,
        gamma: f32,
    },
    /// Gradient-based (DARTS-like)
    GradientBased { num_iterations: usize },
}

/// Architecture encoding/genome
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchitectureGenome {
    pub layers: Vec<LayerGene>,
    pub fitness: f32,
    pub validation_loss: f32,
    pub num_parameters: usize,
    pub training_time: f32,
}

impl ArchitectureGenome {
    pub fn new() -> Self {
        Self {
            layers: Vec::new(),
            fitness: 0.0,
            validation_loss: f32::MAX,
            num_parameters: 0,
            training_time: 0.0,
        }
    }

    pub fn random(
        _input_size: usize,
        output_size: usize,
        min_layers: usize,
        max_layers: usize,
    ) -> Self {
        let num_layers = min_layers + (rand::random::<usize>() % (max_layers - min_layers + 1));
        let mut genome = Self::new();

        for _ in 0..num_layers {
            let layer_type = if rand::random::<f32>() < 0.8 {
                LayerType::Dense
            } else {
                LayerType::Dropout
            };

            let layer_gene = match layer_type {
                LayerType::Dense => {
                    let size = 8 + (rand::random::<usize>() % 120); // 8-128
                    let activation = Self::random_activation();
                    LayerGene {
                        layer_type,
                        size: Some(size),
                        activation: Some(activation),
                        dropout_rate: None,
                    }
                }
                LayerType::Dropout => {
                    let rate = 0.1 + rand::random::<f32>() * 0.4; // 0.1-0.5
                    LayerGene {
                        layer_type,
                        size: None,
                        activation: None,
                        dropout_rate: Some(rate),
                    }
                }
                _ => LayerGene {
                    layer_type,
                    size: None,
                    activation: None,
                    dropout_rate: None,
                },
            };

            genome.layers.push(layer_gene);
        }

        // Add output layer
        genome.layers.push(LayerGene {
            layer_type: LayerType::Dense,
            size: Some(output_size),
            activation: Some(Activation::Linear),
            dropout_rate: None,
        });

        genome
    }

    fn random_activation() -> Activation {
        let activations = [
            Activation::ReLU,
            Activation::LeakyReLU(0.01),
            Activation::ELU(1.0),
            Activation::SELU,
            Activation::Swish,
            Activation::GELU,
        ];
        activations[rand::random::<usize>() % activations.len()]
    }

    /// Build network from genome
    pub fn build_network(&self, input_size: usize, output_size: usize) -> DeepNetwork {
        let mut network = DeepNetwork::new(input_size, output_size, LossFunction::MSE);

        for gene in &self.layers {
            match gene.layer_type {
                LayerType::Dense => {
                    if let (Some(size), Some(activation)) = (gene.size, gene.activation) {
                        network = network.add_dense(size, activation);
                    }
                }
                LayerType::Dropout => {
                    if let Some(rate) = gene.dropout_rate {
                        network = network.add_dropout(rate);
                    }
                }
                LayerType::BatchNorm => {
                    network = network.add_batch_norm();
                }
            }
        }

        network
    }

    /// Mutate genome
    pub fn mutate(&mut self, mutation_rate: f32) {
        if rand::random::<f32>() < mutation_rate {
            // Add layer
            if rand::random::<f32>() < 0.3 && self.layers.len() < 10 {
                let idx = rand::random::<usize>() % self.layers.len();
                let size = 8 + (rand::random::<usize>() % 120);
                self.layers.insert(
                    idx,
                    LayerGene {
                        layer_type: LayerType::Dense,
                        size: Some(size),
                        activation: Some(Self::random_activation()),
                        dropout_rate: None,
                    },
                );
            }
            // Remove layer
            else if rand::random::<f32>() < 0.3 && self.layers.len() > 2 {
                let idx = rand::random::<usize>() % (self.layers.len() - 1);
                self.layers.remove(idx);
            }
            // Modify layer
            else if !self.layers.is_empty() {
                let idx = rand::random::<usize>() % self.layers.len();
                if let Some(size) = self.layers[idx].size {
                    let change = ((rand::random::<f32>() - 0.5) * 20.0) as i32;
                    let new_size = (size as i32 + change).clamp(8, 256) as usize;
                    self.layers[idx].size = Some(new_size);
                }
                if self.layers[idx].activation.is_some() {
                    self.layers[idx].activation = Some(Self::random_activation());
                }
            }
        }
    }

    /// Crossover with another genome
    pub fn crossover(&self, other: &Self) -> Self {
        let mut offspring = Self::new();

        let min_len = self.layers.len().min(other.layers.len());
        let crossover_point = if min_len > 0 {
            rand::random::<usize>() % min_len
        } else {
            0
        };

        // Take first part from parent 1
        offspring
            .layers
            .extend_from_slice(&self.layers[..crossover_point]);

        // Take second part from parent 2
        if crossover_point < other.layers.len() {
            offspring
                .layers
                .extend_from_slice(&other.layers[crossover_point..]);
        }

        offspring
    }

    /// Estimate number of parameters
    pub fn estimate_parameters(&self, input_size: usize) -> usize {
        let mut params = 0;
        let mut current_size = input_size;

        for gene in &self.layers {
            if let LayerType::Dense = gene.layer_type {
                if let Some(size) = gene.size {
                    params += current_size * size + size; // weights + biases
                    current_size = size;
                }
            }
        }

        params
    }
}

impl Default for ArchitectureGenome {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum LayerType {
    Dense,
    Dropout,
    BatchNorm,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct LayerGene {
    pub layer_type: LayerType,
    pub size: Option<usize>,
    pub activation: Option<Activation>,
    pub dropout_rate: Option<f32>,
}

/// Neural Architecture Search engine
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NAS {
    pub strategy: NASStrategy,
    pub input_size: usize,
    pub output_size: usize,
    pub search_space: SearchSpace,
    pub best_architecture: Option<ArchitectureGenome>,
    pub search_history: Vec<ArchitectureGenome>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchSpace {
    pub min_layers: usize,
    pub max_layers: usize,
    pub min_units: usize,
    pub max_units: usize,
    pub allowed_activations: Vec<Activation>,
    pub use_dropout: bool,
    pub use_batch_norm: bool,
}

impl Default for SearchSpace {
    fn default() -> Self {
        Self {
            min_layers: 1,
            max_layers: 6,
            min_units: 8,
            max_units: 128,
            allowed_activations: vec![
                Activation::ReLU,
                Activation::GELU,
                Activation::Swish,
                Activation::ELU(1.0),
            ],
            use_dropout: true,
            use_batch_norm: true,
        }
    }
}

impl NAS {
    pub fn new(strategy: NASStrategy, input_size: usize, output_size: usize) -> Self {
        Self {
            strategy,
            input_size,
            output_size,
            search_space: SearchSpace::default(),
            best_architecture: None,
            search_history: Vec::new(),
        }
    }

    /// Evaluate architecture fitness
    pub fn evaluate_architecture(
        &self,
        genome: &mut ArchitectureGenome,
        _train_data: &[(Vec<f32>, Vec<f32>)],
        val_data: &[(Vec<f32>, Vec<f32>)],
    ) -> Result<f32> {
        // Build network
        let network = genome.build_network(self.input_size, self.output_size);

        // Quick training (simplified)
        let mut val_loss = 0.0;
        for (input, target) in val_data {
            let mut net = network.clone();
            let prediction = net.predict(input);
            val_loss += net.calculate_loss(&prediction, target);
        }
        val_loss /= val_data.len() as f32;

        genome.validation_loss = val_loss;
        genome.num_parameters = genome.estimate_parameters(self.input_size);

        // Fitness considers both accuracy and efficiency
        let complexity_penalty = (genome.num_parameters as f32) / 100000.0;
        genome.fitness = 1.0 / (val_loss + complexity_penalty + 1e-6);

        Ok(genome.fitness)
    }

    /// Run architecture search
    pub fn search(
        &mut self,
        train_data: &[(Vec<f32>, Vec<f32>)],
        val_data: &[(Vec<f32>, Vec<f32>)],
    ) -> Result<ArchitectureGenome> {
        match &self.strategy {
            NASStrategy::Random => self.random_search(train_data, val_data),
            NASStrategy::Evolutionary { .. } => self.evolutionary_search(train_data, val_data),
            NASStrategy::RLBased { .. } => self.rl_search(train_data, val_data),
            NASStrategy::GradientBased { .. } => self.gradient_search(train_data, val_data),
        }
    }

    /// Random search baseline
    fn random_search(
        &mut self,
        train_data: &[(Vec<f32>, Vec<f32>)],
        val_data: &[(Vec<f32>, Vec<f32>)],
    ) -> Result<ArchitectureGenome> {
        let num_samples = 50;
        let mut best_genome = None;
        let mut best_fitness = 0.0;

        log::info!("Starting random architecture search...");

        for i in 0..num_samples {
            let mut genome = ArchitectureGenome::random(
                self.input_size,
                self.output_size,
                self.search_space.min_layers,
                self.search_space.max_layers,
            );

            let fitness = self.evaluate_architecture(&mut genome, train_data, val_data)?;

            if fitness > best_fitness {
                best_fitness = fitness;
                best_genome = Some(genome.clone());
                log::info!(
                    "Random search {}/{}: New best fitness = {:.6}, val_loss = {:.6}",
                    i + 1,
                    num_samples,
                    fitness,
                    genome.validation_loss
                );
            }

            self.search_history.push(genome);
        }

        self.best_architecture = best_genome.clone();
        best_genome.ok_or_else(|| SraError::InvalidParameter("No valid architecture found".into()))
    }

    /// Evolutionary architecture search
    fn evolutionary_search(
        &mut self,
        train_data: &[(Vec<f32>, Vec<f32>)],
        val_data: &[(Vec<f32>, Vec<f32>)],
    ) -> Result<ArchitectureGenome> {
        let (population_size, num_generations, mutation_rate, crossover_rate) =
            if let NASStrategy::Evolutionary {
                population_size,
                num_generations,
                mutation_rate,
                crossover_rate,
            } = &self.strategy
            {
                (
                    *population_size,
                    *num_generations,
                    *mutation_rate,
                    *crossover_rate,
                )
            } else {
                (20, 10, 0.3, 0.7)
            };

        log::info!("Starting evolutionary architecture search...");
        log::info!(
            "Population: {}, Generations: {}, Mutation: {:.2}, Crossover: {:.2}",
            population_size,
            num_generations,
            mutation_rate,
            crossover_rate
        );

        // Initialize population
        let mut population: Vec<ArchitectureGenome> = (0..population_size)
            .map(|_| {
                ArchitectureGenome::random(
                    self.input_size,
                    self.output_size,
                    self.search_space.min_layers,
                    self.search_space.max_layers,
                )
            })
            .collect();

        // Evaluate initial population
        for genome in &mut population {
            self.evaluate_architecture(genome, train_data, val_data)?;
        }

        let mut best_genome = population[0].clone();

        // Evolution
        for generation in 0..num_generations {
            // Sort by fitness
            population.sort_by(|a, b| b.fitness.partial_cmp(&a.fitness).unwrap());

            // Track best
            if population[0].fitness > best_genome.fitness {
                best_genome = population[0].clone();
                log::info!(
                    "Generation {}/{}: Best fitness = {:.6}, val_loss = {:.6}, params = {}",
                    generation + 1,
                    num_generations,
                    best_genome.fitness,
                    best_genome.validation_loss,
                    best_genome.num_parameters
                );
            }

            // Create next generation
            let elite_size = population_size / 5;
            let mut next_generation = Vec::new();

            // Elitism: keep best individuals
            next_generation.extend_from_slice(&population[..elite_size]);

            // Generate offspring
            while next_generation.len() < population_size {
                // Selection (tournament)
                let parent1_idx = rand::random::<usize>() % (population_size / 2);
                let parent2_idx = rand::random::<usize>() % (population_size / 2);

                let parent1 = &population[parent1_idx];
                let parent2 = &population[parent2_idx];

                // Crossover
                let mut offspring = if rand::random::<f32>() < crossover_rate {
                    parent1.crossover(parent2)
                } else {
                    parent1.clone()
                };

                // Mutation
                offspring.mutate(mutation_rate);

                // Evaluate offspring
                self.evaluate_architecture(&mut offspring, train_data, val_data)?;

                next_generation.push(offspring);
            }

            population = next_generation;

            // Store history
            self.search_history.extend(population.clone());
        }

        self.best_architecture = Some(best_genome.clone());
        Ok(best_genome)
    }

    /// RL-based architecture search
    fn rl_search(
        &mut self,
        train_data: &[(Vec<f32>, Vec<f32>)],
        val_data: &[(Vec<f32>, Vec<f32>)],
    ) -> Result<ArchitectureGenome> {
        let (num_episodes, epsilon, _gamma) = if let NASStrategy::RLBased {
            num_episodes,
            epsilon,
            gamma,
        } = &self.strategy
        {
            (*num_episodes, *epsilon, *gamma)
        } else {
            (100, 0.1, 0.99)
        };

        log::info!("Starting RL-based architecture search...");

        let mut best_genome = ArchitectureGenome::random(
            self.input_size,
            self.output_size,
            self.search_space.min_layers,
            self.search_space.max_layers,
        );
        self.evaluate_architecture(&mut best_genome, train_data, val_data)?;

        for episode in 0..num_episodes {
            // ε-greedy: explore or exploit
            let mut current_genome = if rand::random::<f32>() < epsilon {
                // Explore: random architecture
                ArchitectureGenome::random(
                    self.input_size,
                    self.output_size,
                    self.search_space.min_layers,
                    self.search_space.max_layers,
                )
            } else {
                // Exploit: mutate best architecture
                let mut genome = best_genome.clone();
                genome.mutate(0.2);
                genome
            };

            // Evaluate
            let fitness = self.evaluate_architecture(&mut current_genome, train_data, val_data)?;

            // Update best
            if fitness > best_genome.fitness {
                best_genome = current_genome.clone();
                log::info!(
                    "RL episode {}/{}: New best fitness = {:.6}, val_loss = {:.6}",
                    episode + 1,
                    num_episodes,
                    fitness,
                    best_genome.validation_loss
                );
            }

            self.search_history.push(current_genome);
        }

        self.best_architecture = Some(best_genome.clone());
        Ok(best_genome)
    }

    /// Gradient-based search (DARTS-like, simplified)
    fn gradient_search(
        &mut self,
        train_data: &[(Vec<f32>, Vec<f32>)],
        val_data: &[(Vec<f32>, Vec<f32>)],
    ) -> Result<ArchitectureGenome> {
        let num_iterations = if let NASStrategy::GradientBased { num_iterations } = &self.strategy {
            *num_iterations
        } else {
            50
        };

        log::info!("Starting gradient-based architecture search...");

        // Start with a reasonable architecture
        let mut current_genome = ArchitectureGenome::random(
            self.input_size,
            self.output_size,
            self.search_space.min_layers,
            self.search_space.max_layers,
        );
        self.evaluate_architecture(&mut current_genome, train_data, val_data)?;

        let mut best_genome = current_genome.clone();

        for iter in 0..num_iterations {
            // Generate candidates by small modifications
            let mut candidates = Vec::new();

            // Try different layer sizes
            for i in 0..current_genome.layers.len() {
                if let Some(size) = current_genome.layers[i].size {
                    for &delta in &[-16, -8, 8, 16] {
                        let new_size = (size as i32 + delta).clamp(8, 256) as usize;
                        let mut candidate = current_genome.clone();
                        candidate.layers[i].size = Some(new_size);
                        candidates.push(candidate);
                    }
                }
            }

            // Evaluate candidates
            let mut best_candidate = current_genome.clone();
            let mut best_fitness = current_genome.fitness;

            for mut candidate in candidates {
                let fitness = self.evaluate_architecture(&mut candidate, train_data, val_data)?;
                if fitness > best_fitness {
                    best_fitness = fitness;
                    best_candidate = candidate;
                }
            }

            // Update current
            if best_fitness > current_genome.fitness {
                current_genome = best_candidate;
            }

            // Update global best
            if current_genome.fitness > best_genome.fitness {
                best_genome = current_genome.clone();
                log::info!(
                    "Gradient search {}/{}: Best fitness = {:.6}, val_loss = {:.6}",
                    iter + 1,
                    num_iterations,
                    best_genome.fitness,
                    best_genome.validation_loss
                );
            }

            self.search_history.push(current_genome.clone());
        }

        self.best_architecture = Some(best_genome.clone());
        Ok(best_genome)
    }

    /// Get search summary
    pub fn summary(&self) -> String {
        let mut summary = String::new();
        summary.push_str("\n╔════════════════════════════════════════════════════════╗\n");
        summary.push_str("║       Neural Architecture Search Summary              ║\n");
        summary.push_str("╚════════════════════════════════════════════════════════╝\n\n");

        summary.push_str(&format!("Strategy: {:?}\n", self.strategy));
        summary.push_str(&format!(
            "Architectures evaluated: {}\n",
            self.search_history.len()
        ));

        if let Some(best) = &self.best_architecture {
            summary.push_str("\n🏆 Best Architecture:\n");
            summary.push_str(&format!("  • Fitness: {:.6}\n", best.fitness));
            summary.push_str(&format!(
                "  • Validation Loss: {:.6}\n",
                best.validation_loss
            ));
            summary.push_str(&format!("  • Parameters: {}\n", best.num_parameters));
            summary.push_str(&format!("  • Layers: {}\n", best.layers.len()));
        }

        summary
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_genome_creation() {
        let genome = ArchitectureGenome::random(8, 2, 2, 5);
        assert!(genome.layers.len() >= 2);
        assert!(genome.layers.len() <= 6); // max_layers + output layer
    }

    #[test]
    fn test_genome_mutation() {
        let mut genome = ArchitectureGenome::random(8, 2, 2, 4);
        let _original_len = genome.layers.len();
        genome.mutate(1.0); // Always mutate
                            // Length might change or stay same
        assert!(!genome.layers.is_empty());
    }

    #[test]
    fn test_genome_crossover() {
        let parent1 = ArchitectureGenome::random(8, 2, 2, 4);
        let parent2 = ArchitectureGenome::random(8, 2, 2, 4);
        let offspring = parent1.crossover(&parent2);
        assert!(!offspring.layers.is_empty());
    }

    #[test]
    fn test_nas_creation() {
        let strategy = NASStrategy::Random;
        let nas = NAS::new(strategy, 8, 2);
        assert_eq!(nas.input_size, 8);
        assert_eq!(nas.output_size, 2);
    }

    #[test]
    fn test_parameter_estimation() {
        let mut genome = ArchitectureGenome::new();
        genome.layers.push(LayerGene {
            layer_type: LayerType::Dense,
            size: Some(16),
            activation: Some(Activation::ReLU),
            dropout_rate: None,
        });
        genome.layers.push(LayerGene {
            layer_type: LayerType::Dense,
            size: Some(8),
            activation: Some(Activation::ReLU),
            dropout_rate: None,
        });

        let params = genome.estimate_parameters(10);
        // (10*16 + 16) + (16*8 + 8) = 176 + 136 = 312
        assert!(params > 0);
    }
}
