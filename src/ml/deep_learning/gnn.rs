use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Graph structure representing field topology
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Graph {
    pub num_nodes: usize,
    pub num_features: usize,
    pub node_features: Vec<Vec<f32>>,
    pub edges: Vec<(usize, usize)>,
    pub edge_weights: Vec<f32>,
    pub adjacency_matrix: Vec<Vec<f32>>,
}

impl Graph {
    pub fn new(num_nodes: usize, num_features: usize) -> Self {
        Self {
            num_nodes,
            num_features,
            node_features: vec![vec![0.0; num_features]; num_nodes],
            edges: Vec::new(),
            edge_weights: Vec::new(),
            adjacency_matrix: vec![vec![0.0; num_nodes]; num_nodes],
        }
    }

    /// Add an edge between two nodes
    pub fn add_edge(&mut self, src: usize, dst: usize, weight: f32) {
        assert!(src < self.num_nodes && dst < self.num_nodes);
        self.edges.push((src, dst));
        self.edge_weights.push(weight);
        self.adjacency_matrix[src][dst] = weight;
    }

    /// Add undirected edge
    pub fn add_undirected_edge(&mut self, node1: usize, node2: usize, weight: f32) {
        self.add_edge(node1, node2, weight);
        self.add_edge(node2, node1, weight);
    }

    /// Get neighbors of a node
    pub fn get_neighbors(&self, node: usize) -> Vec<usize> {
        (0..self.num_nodes)
            .filter(|&i| self.adjacency_matrix[node][i] > 0.0)
            .collect()
    }

    /// Compute degree matrix
    pub fn degree_matrix(&self) -> Vec<f32> {
        (0..self.num_nodes)
            .map(|i| self.adjacency_matrix[i].iter().sum())
            .collect()
    }

    /// Normalize adjacency matrix (for GCN)
    pub fn normalized_adjacency(&self) -> Vec<Vec<f32>> {
        let degrees = self.degree_matrix();
        let mut normalized = vec![vec![0.0; self.num_nodes]; self.num_nodes];

        for i in 0..self.num_nodes {
            for j in 0..self.num_nodes {
                if self.adjacency_matrix[i][j] > 0.0 && degrees[i] > 0.0 && degrees[j] > 0.0 {
                    // Symmetric normalization: D^(-1/2) A D^(-1/2)
                    normalized[i][j] =
                        self.adjacency_matrix[i][j] / (degrees[i] * degrees[j]).sqrt();
                }
            }
        }

        normalized
    }

    /// Add self-loops to the graph
    pub fn add_self_loops(&mut self) {
        for i in 0..self.num_nodes {
            self.adjacency_matrix[i][i] = 1.0;
        }
    }
}

/// Graph Convolutional Network (GCN) Layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GCNLayer {
    pub input_dim: usize,
    pub output_dim: usize,
    pub weights: Vec<Vec<f32>>,
    pub bias: Vec<f32>,
    pub use_bias: bool,

    #[serde(skip)]
    pub last_input: Vec<Vec<f32>>,
    #[serde(skip)]
    pub last_output: Vec<Vec<f32>>,
}

impl GCNLayer {
    pub fn new(input_dim: usize, output_dim: usize, use_bias: bool) -> Self {
        // Xavier initialization
        let scale = (2.0 / (input_dim + output_dim) as f32).sqrt();
        let weights = (0..input_dim)
            .map(|_| {
                (0..output_dim)
                    .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                    .collect()
            })
            .collect();

        let bias = if use_bias {
            vec![0.0; output_dim]
        } else {
            Vec::new()
        };

        Self {
            input_dim,
            output_dim,
            weights,
            bias,
            use_bias,
            last_input: Vec::new(),
            last_output: Vec::new(),
        }
    }

    /// Forward pass: H' = σ(D^(-1/2) A D^(-1/2) H W)
    pub fn forward(&mut self, node_features: &[Vec<f32>], adj_norm: &[Vec<f32>]) -> Vec<Vec<f32>> {
        let num_nodes = node_features.len();
        self.last_input = node_features.to_vec();

        // Step 1: Linear transformation (H W)
        let mut transformed = vec![vec![0.0; self.output_dim]; num_nodes];
        for i in 0..num_nodes {
            for j in 0..self.output_dim {
                let mut sum = 0.0;
                for k in 0..self.input_dim {
                    sum += node_features[i][k] * self.weights[k][j];
                }
                if self.use_bias {
                    sum += self.bias[j];
                }
                transformed[i][j] = sum;
            }
        }

        // Step 2: Aggregate from neighbors (A H W)
        let mut aggregated = vec![vec![0.0; self.output_dim]; num_nodes];
        for i in 0..num_nodes {
            for j in 0..num_nodes {
                if adj_norm[i][j] != 0.0 {
                    for k in 0..self.output_dim {
                        aggregated[i][k] += adj_norm[i][j] * transformed[j][k];
                    }
                }
            }
        }

        // Step 3: Apply ReLU activation
        for i in 0..num_nodes {
            for j in 0..self.output_dim {
                aggregated[i][j] = aggregated[i][j].max(0.0);
            }
        }

        self.last_output = aggregated.clone();
        aggregated
    }
}

/// Graph Attention Network (GAT) Layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GATLayer {
    pub input_dim: usize,
    pub output_dim: usize,
    pub num_heads: usize,

    // Learnable parameters
    pub weight_matrices: Vec<Vec<Vec<f32>>>, // [num_heads][input_dim][output_dim]
    pub attention_weights: Vec<Vec<f32>>,    // [num_heads][2*output_dim]

    #[serde(skip)]
    pub last_attention_scores: Vec<Vec<Vec<f32>>>, // [num_heads][num_nodes][num_nodes]
}

impl GATLayer {
    pub fn new(input_dim: usize, output_dim: usize, num_heads: usize) -> Self {
        let scale = (2.0 / input_dim as f32).sqrt();

        // Initialize weight matrices for each head
        let weight_matrices = (0..num_heads)
            .map(|_| {
                (0..input_dim)
                    .map(|_| {
                        (0..output_dim)
                            .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                            .collect()
                    })
                    .collect()
            })
            .collect();

        // Initialize attention parameters for each head
        let attention_weights = (0..num_heads)
            .map(|_| {
                (0..2 * output_dim)
                    .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                    .collect()
            })
            .collect();

        Self {
            input_dim,
            output_dim,
            num_heads,
            weight_matrices,
            attention_weights,
            last_attention_scores: Vec::new(),
        }
    }

    /// Compute attention coefficients between nodes
    fn compute_attention(
        &self,
        head: usize,
        transformed_features: &[Vec<f32>],
        adjacency: &[Vec<f32>],
    ) -> Vec<Vec<f32>> {
        let num_nodes = transformed_features.len();
        let mut attention = vec![vec![0.0; num_nodes]; num_nodes];

        for i in 0..num_nodes {
            let mut attention_logits = Vec::new();
            let mut neighbors = Vec::new();

            // Collect neighbors
            for j in 0..num_nodes {
                if adjacency[i][j] > 0.0 || i == j {
                    // Include self
                    neighbors.push(j);

                    // Concatenate features [h_i || h_j]
                    let mut concat = transformed_features[i].clone();
                    concat.extend(&transformed_features[j]);

                    // Compute attention logit: a^T [W h_i || W h_j]
                    let logit: f32 = concat
                        .iter()
                        .zip(&self.attention_weights[head])
                        .map(|(&f, &w)| f * w)
                        .sum();

                    attention_logits.push(logit);
                }
            }

            // Apply softmax over neighbors
            let max_logit = attention_logits
                .iter()
                .fold(f32::NEG_INFINITY, |a, &b| a.max(b));
            let exp_sum: f32 = attention_logits
                .iter()
                .map(|&l| (l - max_logit).exp())
                .sum();

            for (idx, &neighbor) in neighbors.iter().enumerate() {
                attention[i][neighbor] = (attention_logits[idx] - max_logit).exp() / exp_sum;
            }
        }

        attention
    }

    /// Forward pass with multi-head attention
    pub fn forward(&mut self, node_features: &[Vec<f32>], adjacency: &[Vec<f32>]) -> Vec<Vec<f32>> {
        let num_nodes = node_features.len();
        self.last_attention_scores.clear();

        let mut head_outputs = Vec::new();

        for head in 0..self.num_heads {
            // Linear transformation for this head
            let mut transformed = vec![vec![0.0; self.output_dim]; num_nodes];
            for i in 0..num_nodes {
                for j in 0..self.output_dim {
                    let mut sum = 0.0;
                    for k in 0..self.input_dim {
                        sum += node_features[i][k] * self.weight_matrices[head][k][j];
                    }
                    transformed[i][j] = sum;
                }
            }

            // Compute attention
            let attention = self.compute_attention(head, &transformed, adjacency);
            self.last_attention_scores.push(attention.clone());

            // Aggregate with attention
            let mut aggregated = vec![vec![0.0; self.output_dim]; num_nodes];
            for i in 0..num_nodes {
                for j in 0..num_nodes {
                    if attention[i][j] > 0.0 {
                        for k in 0..self.output_dim {
                            aggregated[i][k] += attention[i][j] * transformed[j][k];
                        }
                    }
                }
            }

            // Apply ELU activation
            for i in 0..num_nodes {
                for j in 0..self.output_dim {
                    aggregated[i][j] = if aggregated[i][j] > 0.0 {
                        aggregated[i][j]
                    } else {
                        1.0 * (aggregated[i][j].exp() - 1.0)
                    };
                }
            }

            head_outputs.push(aggregated);
        }

        // Concatenate or average outputs from all heads
        let mut output = vec![vec![0.0; self.output_dim * self.num_heads]; num_nodes];
        for i in 0..num_nodes {
            let mut offset = 0;
            for head_output in &head_outputs {
                for j in 0..self.output_dim {
                    output[i][offset + j] = head_output[i][j];
                }
                offset += self.output_dim;
            }
        }

        output
    }

    /// Get attention scores for visualization
    pub fn get_attention_scores(&self) -> &[Vec<Vec<f32>>] {
        &self.last_attention_scores
    }
}

/// Message Passing Neural Network Layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MPNNLayer {
    pub node_dim: usize,
    pub edge_dim: usize,
    pub message_dim: usize,

    // Message function parameters
    pub message_weights: Vec<Vec<f32>>,
    // Update function parameters
    pub update_weights: Vec<Vec<f32>>,
}

impl MPNNLayer {
    pub fn new(node_dim: usize, edge_dim: usize, message_dim: usize) -> Self {
        let scale = (2.0 / (node_dim + edge_dim) as f32).sqrt();

        let message_weights = (0..node_dim + edge_dim)
            .map(|_| {
                (0..message_dim)
                    .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                    .collect()
            })
            .collect();

        let update_weights = (0..node_dim + message_dim)
            .map(|_| {
                (0..node_dim)
                    .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                    .collect()
            })
            .collect();

        Self {
            node_dim,
            edge_dim,
            message_dim,
            message_weights,
            update_weights,
        }
    }

    /// Message function: compute messages from neighbors
    fn message_function(&self, src_features: &[f32], edge_features: &[f32]) -> Vec<f32> {
        // Concatenate source node and edge features
        let mut concat = src_features.to_vec();
        concat.extend(edge_features);

        // Apply linear transformation
        let mut message = vec![0.0; self.message_dim];
        for i in 0..self.message_dim {
            let mut sum = 0.0;
            for j in 0..concat.len() {
                sum += concat[j] * self.message_weights[j][i];
            }
            message[i] = sum.max(0.0); // ReLU
        }

        message
    }

    /// Update function: update node features with aggregated messages
    fn update_function(&self, node_features: &[f32], aggregated_message: &[f32]) -> Vec<f32> {
        // Concatenate node features and aggregated message
        let mut concat = node_features.to_vec();
        concat.extend(aggregated_message);

        // Apply linear transformation
        let mut updated = vec![0.0; self.node_dim];
        for i in 0..self.node_dim {
            let mut sum = 0.0;
            for j in 0..concat.len() {
                sum += concat[j] * self.update_weights[j][i];
            }
            updated[i] = sum.max(0.0); // ReLU
        }

        updated
    }

    /// Forward pass: message passing and node update
    pub fn forward(
        &mut self,
        node_features: &[Vec<f32>],
        graph: &Graph,
        edge_features: &HashMap<(usize, usize), Vec<f32>>,
    ) -> Vec<Vec<f32>> {
        let num_nodes = node_features.len();
        let mut updated_features = vec![vec![0.0; self.node_dim]; num_nodes];

        for target in 0..num_nodes {
            // Aggregate messages from neighbors
            let mut aggregated_message = vec![0.0; self.message_dim];

            for source in 0..num_nodes {
                if graph.adjacency_matrix[source][target] > 0.0 {
                    let default_features = vec![0.0; self.edge_dim];
                    let edge_feat = edge_features
                        .get(&(source, target))
                        .map(|v| v.as_slice())
                        .unwrap_or(&default_features);

                    let message = self.message_function(&node_features[source], edge_feat);

                    // Sum aggregation
                    for i in 0..self.message_dim {
                        aggregated_message[i] += message[i];
                    }
                }
            }

            // Update node features
            updated_features[target] =
                self.update_function(&node_features[target], &aggregated_message);
        }

        updated_features
    }
}

/// Complete Graph Neural Network
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GNN {
    pub architecture: GNNArchitecture,
    pub num_layers: usize,
    pub input_dim: usize,
    pub hidden_dim: usize,
    pub output_dim: usize,

    pub gcn_layers: Vec<GCNLayer>,
    pub gat_layers: Vec<GATLayer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GNNArchitecture {
    GCN,
    GAT { num_heads: usize },
    Hybrid,
}

impl GNN {
    pub fn new(
        architecture: GNNArchitecture,
        num_layers: usize,
        input_dim: usize,
        hidden_dim: usize,
        output_dim: usize,
    ) -> Self {
        let mut gcn_layers = Vec::new();
        let mut gat_layers = Vec::new();

        match &architecture {
            GNNArchitecture::GCN => {
                for i in 0..num_layers {
                    let in_dim = if i == 0 { input_dim } else { hidden_dim };
                    let out_dim = if i == num_layers - 1 {
                        output_dim
                    } else {
                        hidden_dim
                    };
                    gcn_layers.push(GCNLayer::new(in_dim, out_dim, true));
                }
            }
            GNNArchitecture::GAT { num_heads } => {
                for i in 0..num_layers {
                    let in_dim = if i == 0 {
                        input_dim
                    } else {
                        hidden_dim * num_heads
                    };
                    let out_dim = if i == num_layers - 1 {
                        output_dim / num_heads
                    } else {
                        hidden_dim
                    };
                    gat_layers.push(GATLayer::new(in_dim, out_dim, *num_heads));
                }
            }
            GNNArchitecture::Hybrid => {
                // Mix of GCN and GAT layers
                for i in 0..num_layers {
                    let in_dim = if i == 0 { input_dim } else { hidden_dim };
                    let out_dim = if i == num_layers - 1 {
                        output_dim
                    } else {
                        hidden_dim
                    };

                    if i % 2 == 0 {
                        gcn_layers.push(GCNLayer::new(in_dim, out_dim, true));
                    } else {
                        gat_layers.push(GATLayer::new(in_dim, out_dim / 4, 4));
                    }
                }
            }
        }

        Self {
            architecture,
            num_layers,
            input_dim,
            hidden_dim,
            output_dim,
            gcn_layers,
            gat_layers,
        }
    }

    pub fn forward(&mut self, graph: &Graph) -> Vec<Vec<f32>> {
        let mut features = graph.node_features.clone();
        let adj_norm = graph.normalized_adjacency();

        match &self.architecture {
            GNNArchitecture::GCN => {
                for layer in &mut self.gcn_layers {
                    features = layer.forward(&features, &adj_norm);
                }
            }
            GNNArchitecture::GAT { .. } => {
                for layer in &mut self.gat_layers {
                    features = layer.forward(&features, &graph.adjacency_matrix);
                }
            }
            GNNArchitecture::Hybrid => {
                let mut gcn_idx = 0;
                let mut gat_idx = 0;
                for i in 0..self.num_layers {
                    if i % 2 == 0 {
                        features = self.gcn_layers[gcn_idx].forward(&features, &adj_norm);
                        gcn_idx += 1;
                    } else {
                        features =
                            self.gat_layers[gat_idx].forward(&features, &graph.adjacency_matrix);
                        gat_idx += 1;
                    }
                }
            }
        }

        features
    }
}

/// Soil field graph for spatial modeling
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoilFieldGraph {
    pub graph: Graph,
    pub gnn: GNN,
    pub field_width: usize,
    pub field_height: usize,
}

impl SoilFieldGraph {
    /// Create a grid graph for a field
    pub fn new_grid(
        field_width: usize,
        field_height: usize,
        num_features: usize,
        gnn_architecture: GNNArchitecture,
    ) -> Self {
        let num_nodes = field_width * field_height;
        let mut graph = Graph::new(num_nodes, num_features);

        // Add self-loops
        graph.add_self_loops();

        // Connect neighboring cells (4-connectivity)
        for i in 0..field_height {
            for j in 0..field_width {
                let node = i * field_width + j;

                // Right neighbor
                if j < field_width - 1 {
                    let neighbor = i * field_width + (j + 1);
                    graph.add_undirected_edge(node, neighbor, 1.0);
                }

                // Bottom neighbor
                if i < field_height - 1 {
                    let neighbor = (i + 1) * field_width + j;
                    graph.add_undirected_edge(node, neighbor, 1.0);
                }
            }
        }

        let gnn = GNN::new(gnn_architecture, 3, num_features, 32, num_features);

        Self {
            graph,
            gnn,
            field_width,
            field_height,
        }
    }

    /// Update node features with soil readings
    pub fn update_node_features(&mut self, node: usize, features: Vec<f32>) {
        if node < self.graph.num_nodes {
            self.graph.node_features[node] = features;
        }
    }

    /// Propagate information through the graph
    pub fn propagate(&mut self) -> Vec<Vec<f32>> {
        self.gnn.forward(&self.graph)
    }

    /// Get predicted features for a specific node
    pub fn get_node_prediction(&mut self, node: usize) -> Option<Vec<f32>> {
        let predictions = self.propagate();
        if node < predictions.len() {
            Some(predictions[node].clone())
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_graph_creation() {
        let mut graph = Graph::new(5, 3);
        graph.add_edge(0, 1, 1.0);
        graph.add_edge(1, 2, 1.0);
        graph.add_edge(2, 3, 1.0);
        graph.add_edge(3, 4, 1.0);

        assert_eq!(graph.num_nodes, 5);
        assert_eq!(graph.edges.len(), 4);
    }

    #[test]
    fn test_graph_neighbors() {
        let mut graph = Graph::new(4, 2);
        graph.add_undirected_edge(0, 1, 1.0);
        graph.add_undirected_edge(1, 2, 1.0);
        graph.add_undirected_edge(2, 3, 1.0);

        let neighbors = graph.get_neighbors(1);
        assert_eq!(neighbors.len(), 2);
        assert!(neighbors.contains(&0));
        assert!(neighbors.contains(&2));
    }

    #[test]
    fn test_gcn_layer() {
        let mut gcn = GCNLayer::new(8, 16, true);
        let node_features = vec![vec![0.5; 8]; 5];
        let mut graph = Graph::new(5, 8);
        graph.add_self_loops();
        graph.add_undirected_edge(0, 1, 1.0);
        graph.add_undirected_edge(1, 2, 1.0);

        let adj_norm = graph.normalized_adjacency();
        let output = gcn.forward(&node_features, &adj_norm);

        assert_eq!(output.len(), 5);
        assert_eq!(output[0].len(), 16);
    }

    #[test]
    fn test_gat_layer() {
        let mut gat = GATLayer::new(8, 16, 4);
        let node_features = vec![vec![0.5; 8]; 5];
        let mut graph = Graph::new(5, 8);
        graph.add_undirected_edge(0, 1, 1.0);
        graph.add_undirected_edge(1, 2, 1.0);

        let output = gat.forward(&node_features, &graph.adjacency_matrix);

        assert_eq!(output.len(), 5);
        assert_eq!(output[0].len(), 16 * 4); // num_heads * output_dim
    }

    #[test]
    fn test_gnn_gcn() {
        let mut gnn = GNN::new(GNNArchitecture::GCN, 2, 8, 16, 4);
        let mut graph = Graph::new(5, 8);
        graph.node_features = vec![vec![0.5; 8]; 5];
        graph.add_self_loops();
        graph.add_undirected_edge(0, 1, 1.0);

        let output = gnn.forward(&graph);

        assert_eq!(output.len(), 5);
        assert_eq!(output[0].len(), 4);
    }

    #[test]
    fn test_soil_field_graph() {
        let mut field = SoilFieldGraph::new_grid(3, 3, 8, GNNArchitecture::GCN);

        // Update features for center node
        field.update_node_features(4, vec![0.5; 8]);

        let predictions = field.propagate();
        assert_eq!(predictions.len(), 9); // 3x3 grid
    }

    #[test]
    fn test_mpnn_layer() {
        let mut mpnn = MPNNLayer::new(8, 4, 16);
        let node_features = vec![vec![0.5; 8]; 5];
        let mut graph = Graph::new(5, 8);
        graph.add_edge(0, 1, 1.0);
        graph.add_edge(1, 2, 1.0);

        let mut edge_features = HashMap::new();
        edge_features.insert((0, 1), vec![0.3; 4]);
        edge_features.insert((1, 2), vec![0.4; 4]);

        let output = mpnn.forward(&node_features, &graph, &edge_features);

        assert_eq!(output.len(), 5);
        assert_eq!(output[0].len(), 8);
    }
}
