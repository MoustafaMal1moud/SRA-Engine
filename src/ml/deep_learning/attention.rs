use serde::{Deserialize, Serialize};

/// Scaled Dot-Product Attention mechanism
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScaledDotProductAttention {
    pub scale: f32,
    #[serde(skip)]
    pub attention_weights: Vec<Vec<f32>>,
}

impl ScaledDotProductAttention {
    pub fn new(d_k: usize) -> Self {
        Self {
            scale: 1.0 / (d_k as f32).sqrt(),
            attention_weights: Vec::new(),
        }
    }

    /// Compute attention: Attention(Q, K, V) = softmax(QK^T / sqrt(d_k))V
    #[allow(clippy::needless_range_loop)]
    pub fn forward(
        &mut self,
        query: &[Vec<f32>],
        key: &[Vec<f32>],
        value: &[Vec<f32>],
    ) -> Vec<Vec<f32>> {
        let seq_len_q = query.len();
        let seq_len_k = key.len();
        let d_v = value[0].len();

        // Compute attention scores: QK^T
        let mut scores = vec![vec![0.0; seq_len_k]; seq_len_q];
        for i in 0..seq_len_q {
            for j in 0..seq_len_k {
                let mut dot_product = 0.0;
                for k in 0..query[i].len() {
                    dot_product += query[i][k] * key[j][k];
                }
                scores[i][j] = dot_product * self.scale;
            }
        }

        // Apply softmax
        self.attention_weights = self.softmax_2d(&scores);

        // Multiply by values
        let mut output = vec![vec![0.0; d_v]; seq_len_q];
        for i in 0..seq_len_q {
            for j in 0..d_v {
                let mut sum = 0.0;
                for k in 0..seq_len_k {
                    sum += self.attention_weights[i][k] * value[k][j];
                }
                output[i][j] = sum;
            }
        }

        output
    }

    /// Apply softmax to 2D matrix row-wise
    fn softmax_2d(&self, matrix: &[Vec<f32>]) -> Vec<Vec<f32>> {
        matrix
            .iter()
            .map(|row| {
                let max = row.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));
                let exp_sum: f32 = row.iter().map(|&x| (x - max).exp()).sum();
                row.iter().map(|&x| (x - max).exp() / exp_sum).collect()
            })
            .collect()
    }

    /// Get attention weights (for visualization)
    pub fn get_attention_weights(&self) -> &[Vec<f32>] {
        &self.attention_weights
    }
}

/// Multi-Head Attention mechanism
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiHeadAttention {
    pub num_heads: usize,
    pub d_model: usize,
    pub d_k: usize,
    pub d_v: usize,

    // Linear projection weights
    pub w_q: Vec<Vec<Vec<f32>>>, // [num_heads][d_model][d_k]
    pub w_k: Vec<Vec<Vec<f32>>>, // [num_heads][d_model][d_k]
    pub w_v: Vec<Vec<Vec<f32>>>, // [num_heads][d_model][d_v]
    pub w_o: Vec<Vec<f32>>,      // [d_model][num_heads * d_v]

    // Attention mechanisms for each head
    #[serde(skip)]
    pub attention_heads: Vec<ScaledDotProductAttention>,

    // Cached values
    #[serde(skip)]
    pub last_attention_weights: Vec<Vec<Vec<f32>>>,
}

impl MultiHeadAttention {
    pub fn new(d_model: usize, num_heads: usize) -> Self {
        assert_eq!(
            d_model % num_heads,
            0,
            "d_model must be divisible by num_heads"
        );

        let d_k = d_model / num_heads;
        let d_v = d_model / num_heads;

        // Initialize weights using Xavier initialization
        let scale = (2.0 / d_model as f32).sqrt();

        let w_q = (0..num_heads)
            .map(|_| Self::initialize_weights(d_model, d_k, scale))
            .collect();

        let w_k = (0..num_heads)
            .map(|_| Self::initialize_weights(d_model, d_k, scale))
            .collect();

        let w_v = (0..num_heads)
            .map(|_| Self::initialize_weights(d_model, d_v, scale))
            .collect();

        let w_o = Self::initialize_weights(num_heads * d_v, d_model, scale);

        let attention_heads = (0..num_heads)
            .map(|_| ScaledDotProductAttention::new(d_k))
            .collect();

        Self {
            num_heads,
            d_model,
            d_k,
            d_v,
            w_q,
            w_k,
            w_v,
            w_o,
            attention_heads,
            last_attention_weights: Vec::new(),
        }
    }

    fn initialize_weights(rows: usize, cols: usize, scale: f32) -> Vec<Vec<f32>> {
        (0..rows)
            .map(|_| {
                (0..cols)
                    .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                    .collect()
            })
            .collect()
    }

    /// Project input through linear transformation
    fn linear_projection(input: &[Vec<f32>], weights: &[Vec<f32>]) -> Vec<Vec<f32>> {
        input
            .iter()
            .map(|x| {
                (0..weights[0].len())
                    .map(|j| (0..x.len()).map(|i| x[i] * weights[i][j]).sum())
                    .collect()
            })
            .collect()
    }

    /// Forward pass for multi-head attention
    #[allow(clippy::needless_range_loop)]
    pub fn forward(
        &mut self,
        query: &[Vec<f32>],
        key: &[Vec<f32>],
        value: &[Vec<f32>],
    ) -> Vec<Vec<f32>> {
        let seq_len = query.len();
        self.last_attention_weights.clear();

        // Process each head
        let mut head_outputs = Vec::new();

        for h in 0..self.num_heads {
            // Linear projections for Q, K, V
            let q_proj = Self::linear_projection(query, &self.w_q[h]);
            let k_proj = Self::linear_projection(key, &self.w_k[h]);
            let v_proj = Self::linear_projection(value, &self.w_v[h]);

            // Apply scaled dot-product attention
            let head_output = self.attention_heads[h].forward(&q_proj, &k_proj, &v_proj);
            head_outputs.push(head_output);

            // Store attention weights
            self.last_attention_weights
                .push(self.attention_heads[h].get_attention_weights().to_vec());
        }

        // Concatenate all head outputs
        let mut concat = vec![vec![0.0; self.num_heads * self.d_v]; seq_len];
        for i in 0..seq_len {
            let mut offset = 0;
            for h in 0..self.num_heads {
                for j in 0..self.d_v {
                    concat[i][offset + j] = head_outputs[h][i][j];
                }
                offset += self.d_v;
            }
        }

        // Final linear projection
        Self::linear_projection(&concat, &self.w_o)
    }

    /// Get attention weights from all heads
    pub fn get_attention_weights(&self) -> &[Vec<Vec<f32>>] {
        &self.last_attention_weights
    }
}

/// Self-Attention layer (special case of attention where Q=K=V)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfAttention {
    pub multi_head_attention: MultiHeadAttention,
}

impl SelfAttention {
    pub fn new(d_model: usize, num_heads: usize) -> Self {
        Self {
            multi_head_attention: MultiHeadAttention::new(d_model, num_heads),
        }
    }

    /// Forward pass: self-attention where Q=K=V
    pub fn forward(&mut self, input: &[Vec<f32>]) -> Vec<Vec<f32>> {
        self.multi_head_attention.forward(input, input, input)
    }

    /// Get attention weights
    pub fn get_attention_weights(&self) -> &[Vec<Vec<f32>>] {
        self.multi_head_attention.get_attention_weights()
    }
}

/// Cross-Attention layer (Q from one source, K and V from another)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossAttention {
    pub multi_head_attention: MultiHeadAttention,
}

impl CrossAttention {
    pub fn new(d_model: usize, num_heads: usize) -> Self {
        Self {
            multi_head_attention: MultiHeadAttention::new(d_model, num_heads),
        }
    }

    /// Forward pass: cross-attention
    pub fn forward(&mut self, query: &[Vec<f32>], context: &[Vec<f32>]) -> Vec<Vec<f32>> {
        self.multi_head_attention.forward(query, context, context)
    }

    /// Get attention weights
    pub fn get_attention_weights(&self) -> &[Vec<Vec<f32>>] {
        self.multi_head_attention.get_attention_weights()
    }
}

/// Positional Encoding for transformers
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PositionalEncoding {
    pub d_model: usize,
    pub max_seq_len: usize,
    pub encodings: Vec<Vec<f32>>,
}

impl PositionalEncoding {
    pub fn new(d_model: usize, max_seq_len: usize) -> Self {
        let mut encodings = vec![vec![0.0; d_model]; max_seq_len];

        for pos in 0..max_seq_len {
            for i in 0..d_model {
                let angle = pos as f32 / 10000_f32.powf(2.0 * (i / 2) as f32 / d_model as f32);
                if i % 2 == 0 {
                    encodings[pos][i] = angle.sin();
                } else {
                    encodings[pos][i] = angle.cos();
                }
            }
        }

        Self {
            d_model,
            max_seq_len,
            encodings,
        }
    }

    /// Add positional encoding to input sequence
    pub fn encode(&self, sequence: &[Vec<f32>]) -> Vec<Vec<f32>> {
        assert!(
            sequence.len() <= self.max_seq_len,
            "Sequence length exceeds maximum"
        );
        assert_eq!(sequence[0].len(), self.d_model, "Input dimension mismatch");

        sequence
            .iter()
            .enumerate()
            .map(|(pos, input)| {
                input
                    .iter()
                    .zip(&self.encodings[pos])
                    .map(|(&x, &pe)| x + pe)
                    .collect()
            })
            .collect()
    }
}

/// Attention-based feature extractor for soil data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttentionFeatureExtractor {
    pub input_dim: usize,
    pub attention_dim: usize,
    pub self_attention: SelfAttention,

    // Input projection
    pub input_projection: Vec<Vec<f32>>,

    // Output projection
    pub output_projection: Vec<Vec<f32>>,
}

impl AttentionFeatureExtractor {
    pub fn new(input_dim: usize, attention_dim: usize, num_heads: usize) -> Self {
        assert_eq!(
            attention_dim % num_heads,
            0,
            "attention_dim must be divisible by num_heads"
        );

        let scale = (2.0 / input_dim as f32).sqrt();

        let input_projection = (0..input_dim)
            .map(|_| {
                (0..attention_dim)
                    .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                    .collect()
            })
            .collect();

        let output_projection = (0..attention_dim)
            .map(|_| {
                (0..input_dim)
                    .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                    .collect()
            })
            .collect();

        Self {
            input_dim,
            attention_dim,
            self_attention: SelfAttention::new(attention_dim, num_heads),
            input_projection,
            output_projection,
        }
    }

    /// Extract features with attention mechanism
    pub fn extract(&mut self, features: &[Vec<f32>]) -> Vec<Vec<f32>> {
        // Project input to attention dimension
        let projected: Vec<Vec<f32>> = features
            .iter()
            .map(|x| {
                (0..self.attention_dim)
                    .map(|j| {
                        (0..self.input_dim)
                            .map(|i| x[i] * self.input_projection[i][j])
                            .sum()
                    })
                    .collect()
            })
            .collect();

        // Apply self-attention
        let attended = self.self_attention.forward(&projected);

        // Project back to input dimension
        attended
            .iter()
            .map(|x| {
                (0..self.input_dim)
                    .map(|j| {
                        (0..self.attention_dim)
                            .map(|i| x[i] * self.output_projection[i][j])
                            .sum()
                    })
                    .collect()
            })
            .collect()
    }

    /// Get attention weights for interpretation
    pub fn get_attention_weights(&self) -> &[Vec<Vec<f32>>] {
        self.self_attention.get_attention_weights()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scaled_dot_product_attention() {
        let mut attention = ScaledDotProductAttention::new(4);

        let query = vec![vec![1.0, 2.0, 3.0, 4.0]];
        let key = vec![vec![1.0, 2.0, 3.0, 4.0], vec![4.0, 3.0, 2.0, 1.0]];
        let value = vec![vec![5.0, 6.0], vec![7.0, 8.0]];

        let output = attention.forward(&query, &key, &value);

        assert_eq!(output.len(), 1);
        assert_eq!(output[0].len(), 2);
    }

    #[test]
    fn test_multi_head_attention() {
        let mut mha = MultiHeadAttention::new(8, 2);

        let query = vec![vec![1.0; 8], vec![2.0; 8]];
        let key = vec![vec![1.0; 8], vec![2.0; 8]];
        let value = vec![vec![1.0; 8], vec![2.0; 8]];

        let output = mha.forward(&query, &key, &value);

        assert_eq!(output.len(), 2);
        assert_eq!(output[0].len(), 8);
    }

    #[test]
    fn test_self_attention() {
        let mut self_attn = SelfAttention::new(8, 2);

        let input = vec![vec![1.0; 8], vec![2.0; 8], vec![3.0; 8]];
        let output = self_attn.forward(&input);

        assert_eq!(output.len(), 3);
        assert_eq!(output[0].len(), 8);
    }

    #[test]
    fn test_positional_encoding() {
        let pe = PositionalEncoding::new(8, 100);

        let sequence = vec![vec![1.0; 8], vec![2.0; 8]];
        let encoded = pe.encode(&sequence);

        assert_eq!(encoded.len(), 2);
        assert_eq!(encoded[0].len(), 8);
    }

    #[test]
    fn test_cross_attention() {
        let mut cross_attn = CrossAttention::new(8, 2);

        let query = vec![vec![1.0; 8], vec![2.0; 8]];
        let context = vec![vec![3.0; 8], vec![4.0; 8], vec![5.0; 8]];

        let output = cross_attn.forward(&query, &context);

        assert_eq!(output.len(), 2);
        assert_eq!(output[0].len(), 8);
    }

    #[test]
    fn test_attention_feature_extractor() {
        let mut extractor = AttentionFeatureExtractor::new(6, 12, 3);

        let features = vec![
            vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
            vec![2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        ];

        let extracted = extractor.extract(&features);

        assert_eq!(extracted.len(), 2);
        assert_eq!(extracted[0].len(), 6);
    }
}
