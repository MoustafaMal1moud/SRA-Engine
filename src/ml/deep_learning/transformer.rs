use super::attention::{MultiHeadAttention, PositionalEncoding};
use super::layers::{Activation, DenseLayer, LayerNormLayer};
use serde::{Deserialize, Serialize};

/// Feed-Forward Network used in transformer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedForwardNetwork {
    pub d_model: usize,
    pub d_ff: usize,
    pub dense1: DenseLayer,
    pub dense2: DenseLayer,
    pub dropout_rate: f32,

    #[serde(skip)]
    pub dropout_mask: Vec<bool>,
    #[serde(skip)]
    pub training: bool,
}

impl FeedForwardNetwork {
    pub fn new(d_model: usize, d_ff: usize, dropout_rate: f32) -> Self {
        let dense1 = DenseLayer::new(d_model, d_ff, Activation::ReLU);
        let dense2 = DenseLayer::new(d_ff, d_model, Activation::Linear);

        Self {
            d_model,
            d_ff,
            dense1,
            dense2,
            dropout_rate,
            dropout_mask: Vec::new(),
            training: true,
        }
    }

    pub fn forward(&mut self, input: &[Vec<f32>]) -> Vec<Vec<f32>> {
        let _seq_len = input.len();

        // First dense layer with ReLU
        let mut hidden: Vec<Vec<f32>> = input.iter().map(|x| self.dense1.forward(x)).collect();

        // Apply dropout if training
        if self.training && self.dropout_rate > 0.0 {
            self.dropout_mask = (0..hidden.len() * hidden[0].len())
                .map(|_| rand::random::<f32>() > self.dropout_rate)
                .collect();

            let scale = 1.0 / (1.0 - self.dropout_rate);
            let d_ff = self.d_ff;
            for i in 0..hidden.len() {
                for j in 0..hidden[i].len() {
                    if !self.dropout_mask[i * d_ff + j] {
                        hidden[i][j] = 0.0;
                    } else {
                        hidden[i][j] *= scale;
                    }
                }
            }
        }

        // Second dense layer
        hidden.iter().map(|x| self.dense2.forward(x)).collect()
    }

    pub fn set_training(&mut self, training: bool) {
        self.training = training;
    }
}

/// Transformer Encoder Layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformerEncoderLayer {
    pub d_model: usize,
    pub num_heads: usize,
    pub d_ff: usize,
    pub dropout_rate: f32,

    pub self_attention: MultiHeadAttention,
    pub feed_forward: FeedForwardNetwork,
    pub layer_norm1: LayerNormLayer,
    pub layer_norm2: LayerNormLayer,
}

impl TransformerEncoderLayer {
    pub fn new(d_model: usize, num_heads: usize, d_ff: usize, dropout_rate: f32) -> Self {
        Self {
            d_model,
            num_heads,
            d_ff,
            dropout_rate,
            self_attention: MultiHeadAttention::new(d_model, num_heads),
            feed_forward: FeedForwardNetwork::new(d_model, d_ff, dropout_rate),
            layer_norm1: LayerNormLayer::new(d_model),
            layer_norm2: LayerNormLayer::new(d_model),
        }
    }

    pub fn forward(&mut self, input: &[Vec<f32>]) -> Vec<Vec<f32>> {
        // Self-attention with residual connection and layer norm
        let attention_output = self.self_attention.forward(input, input, input);

        let mut residual1: Vec<Vec<f32>> = input
            .iter()
            .zip(&attention_output)
            .map(|(inp, attn)| inp.iter().zip(attn).map(|(&i, &a)| i + a).collect())
            .collect();

        // Layer norm after residual
        for i in 0..residual1.len() {
            residual1[i] = self.layer_norm1.forward(&residual1[i]);
        }

        // Feed-forward with residual connection and layer norm
        let ff_output = self.feed_forward.forward(&residual1);

        let mut residual2: Vec<Vec<f32>> = residual1
            .iter()
            .zip(&ff_output)
            .map(|(res, ff)| res.iter().zip(ff).map(|(&r, &f)| r + f).collect())
            .collect();

        // Layer norm after residual
        for i in 0..residual2.len() {
            residual2[i] = self.layer_norm2.forward(&residual2[i]);
        }

        residual2
    }

    pub fn set_training(&mut self, training: bool) {
        self.feed_forward.set_training(training);
    }
}

/// Transformer Decoder Layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformerDecoderLayer {
    pub d_model: usize,
    pub num_heads: usize,
    pub d_ff: usize,
    pub dropout_rate: f32,

    pub self_attention: MultiHeadAttention,
    pub cross_attention: MultiHeadAttention,
    pub feed_forward: FeedForwardNetwork,
    pub layer_norm1: LayerNormLayer,
    pub layer_norm2: LayerNormLayer,
    pub layer_norm3: LayerNormLayer,
}

impl TransformerDecoderLayer {
    pub fn new(d_model: usize, num_heads: usize, d_ff: usize, dropout_rate: f32) -> Self {
        Self {
            d_model,
            num_heads,
            d_ff,
            dropout_rate,
            self_attention: MultiHeadAttention::new(d_model, num_heads),
            cross_attention: MultiHeadAttention::new(d_model, num_heads),
            feed_forward: FeedForwardNetwork::new(d_model, d_ff, dropout_rate),
            layer_norm1: LayerNormLayer::new(d_model),
            layer_norm2: LayerNormLayer::new(d_model),
            layer_norm3: LayerNormLayer::new(d_model),
        }
    }

    pub fn forward(&mut self, target: &[Vec<f32>], encoder_output: &[Vec<f32>]) -> Vec<Vec<f32>> {
        // Masked self-attention on target
        let self_attn_output = self.self_attention.forward(target, target, target);

        let mut residual1: Vec<Vec<f32>> = target
            .iter()
            .zip(&self_attn_output)
            .map(|(tgt, attn)| tgt.iter().zip(attn).map(|(&t, &a)| t + a).collect())
            .collect();

        for i in 0..residual1.len() {
            residual1[i] = self.layer_norm1.forward(&residual1[i]);
        }

        // Cross-attention with encoder output
        let cross_attn_output =
            self.cross_attention
                .forward(&residual1, encoder_output, encoder_output);

        let mut residual2: Vec<Vec<f32>> = residual1
            .iter()
            .zip(&cross_attn_output)
            .map(|(res, attn)| res.iter().zip(attn).map(|(&r, &a)| r + a).collect())
            .collect();

        for i in 0..residual2.len() {
            residual2[i] = self.layer_norm2.forward(&residual2[i]);
        }

        // Feed-forward
        let ff_output = self.feed_forward.forward(&residual2);

        let mut residual3: Vec<Vec<f32>> = residual2
            .iter()
            .zip(&ff_output)
            .map(|(res, ff)| res.iter().zip(ff).map(|(&r, &f)| r + f).collect())
            .collect();

        for i in 0..residual3.len() {
            residual3[i] = self.layer_norm3.forward(&residual3[i]);
        }

        residual3
    }

    pub fn set_training(&mut self, training: bool) {
        self.feed_forward.set_training(training);
    }
}

/// Complete Transformer Encoder
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformerEncoder {
    pub num_layers: usize,
    pub d_model: usize,
    pub num_heads: usize,
    pub d_ff: usize,
    pub dropout_rate: f32,
    pub max_seq_len: usize,

    pub layers: Vec<TransformerEncoderLayer>,
    pub positional_encoding: PositionalEncoding,
}

impl TransformerEncoder {
    pub fn new(
        num_layers: usize,
        d_model: usize,
        num_heads: usize,
        d_ff: usize,
        dropout_rate: f32,
        max_seq_len: usize,
    ) -> Self {
        let layers = (0..num_layers)
            .map(|_| TransformerEncoderLayer::new(d_model, num_heads, d_ff, dropout_rate))
            .collect();

        let positional_encoding = PositionalEncoding::new(d_model, max_seq_len);

        Self {
            num_layers,
            d_model,
            num_heads,
            d_ff,
            dropout_rate,
            max_seq_len,
            layers,
            positional_encoding,
        }
    }

    pub fn forward(&mut self, input: &[Vec<f32>]) -> Vec<Vec<f32>> {
        // Add positional encoding
        let mut output = self.positional_encoding.encode(input);

        // Pass through all encoder layers
        for layer in &mut self.layers {
            output = layer.forward(&output);
        }

        output
    }

    pub fn set_training(&mut self, training: bool) {
        for layer in &mut self.layers {
            layer.set_training(training);
        }
    }
}

/// Complete Transformer Decoder
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformerDecoder {
    pub num_layers: usize,
    pub d_model: usize,
    pub num_heads: usize,
    pub d_ff: usize,
    pub dropout_rate: f32,
    pub max_seq_len: usize,

    pub layers: Vec<TransformerDecoderLayer>,
    pub positional_encoding: PositionalEncoding,
}

impl TransformerDecoder {
    pub fn new(
        num_layers: usize,
        d_model: usize,
        num_heads: usize,
        d_ff: usize,
        dropout_rate: f32,
        max_seq_len: usize,
    ) -> Self {
        let layers = (0..num_layers)
            .map(|_| TransformerDecoderLayer::new(d_model, num_heads, d_ff, dropout_rate))
            .collect();

        let positional_encoding = PositionalEncoding::new(d_model, max_seq_len);

        Self {
            num_layers,
            d_model,
            num_heads,
            d_ff,
            dropout_rate,
            max_seq_len,
            layers,
            positional_encoding,
        }
    }

    pub fn forward(&mut self, target: &[Vec<f32>], encoder_output: &[Vec<f32>]) -> Vec<Vec<f32>> {
        // Add positional encoding
        let mut output = self.positional_encoding.encode(target);

        // Pass through all decoder layers
        for layer in &mut self.layers {
            output = layer.forward(&output, encoder_output);
        }

        output
    }

    pub fn set_training(&mut self, training: bool) {
        for layer in &mut self.layers {
            layer.set_training(training);
        }
    }
}

/// Complete Transformer Model
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transformer {
    pub encoder: TransformerEncoder,
    pub decoder: TransformerDecoder,
    pub d_model: usize,
    pub vocab_size_src: usize,
    pub vocab_size_tgt: usize,

    // Input/output projection layers
    pub input_projection: Vec<Vec<f32>>,
    pub output_projection: Vec<Vec<f32>>,
}

impl Transformer {
    pub fn new(
        num_encoder_layers: usize,
        num_decoder_layers: usize,
        d_model: usize,
        num_heads: usize,
        d_ff: usize,
        dropout_rate: f32,
        max_seq_len: usize,
        vocab_size_src: usize,
        vocab_size_tgt: usize,
    ) -> Self {
        let encoder = TransformerEncoder::new(
            num_encoder_layers,
            d_model,
            num_heads,
            d_ff,
            dropout_rate,
            max_seq_len,
        );

        let decoder = TransformerDecoder::new(
            num_decoder_layers,
            d_model,
            num_heads,
            d_ff,
            dropout_rate,
            max_seq_len,
        );

        // Initialize projection layers
        let scale = (2.0 / vocab_size_src as f32).sqrt();
        let input_projection = (0..vocab_size_src)
            .map(|_| {
                (0..d_model)
                    .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                    .collect()
            })
            .collect();

        let scale = (2.0 / d_model as f32).sqrt();
        let output_projection = (0..d_model)
            .map(|_| {
                (0..vocab_size_tgt)
                    .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                    .collect()
            })
            .collect();

        Self {
            encoder,
            decoder,
            d_model,
            vocab_size_src,
            vocab_size_tgt,
            input_projection,
            output_projection,
        }
    }

    /// Project input tokens to d_model dimension
    fn project_input(&self, input: &[Vec<f32>]) -> Vec<Vec<f32>> {
        input
            .iter()
            .map(|token| {
                (0..self.d_model)
                    .map(|j| {
                        (0..token.len())
                            .map(|i| token[i] * self.input_projection[i][j])
                            .sum()
                    })
                    .collect()
            })
            .collect()
    }

    /// Project output to vocabulary dimension
    fn project_output(&self, output: &[Vec<f32>]) -> Vec<Vec<f32>> {
        output
            .iter()
            .map(|hidden| {
                (0..self.vocab_size_tgt)
                    .map(|j| {
                        (0..self.d_model)
                            .map(|i| hidden[i] * self.output_projection[i][j])
                            .sum()
                    })
                    .collect()
            })
            .collect()
    }

    pub fn forward(&mut self, src: &[Vec<f32>], tgt: &[Vec<f32>]) -> Vec<Vec<f32>> {
        // Project inputs
        let src_embedded = self.project_input(src);
        let tgt_embedded = self.project_input(tgt);

        // Encode source
        let encoder_output = self.encoder.forward(&src_embedded);

        // Decode target
        let decoder_output = self.decoder.forward(&tgt_embedded, &encoder_output);

        // Project to output vocabulary
        self.project_output(&decoder_output)
    }

    pub fn encode(&mut self, src: &[Vec<f32>]) -> Vec<Vec<f32>> {
        let src_embedded = self.project_input(src);
        self.encoder.forward(&src_embedded)
    }

    pub fn decode(&mut self, tgt: &[Vec<f32>], encoder_output: &[Vec<f32>]) -> Vec<Vec<f32>> {
        let tgt_embedded = self.project_input(tgt);
        let decoder_output = self.decoder.forward(&tgt_embedded, encoder_output);
        self.project_output(&decoder_output)
    }

    pub fn set_training(&mut self, training: bool) {
        self.encoder.set_training(training);
        self.decoder.set_training(training);
    }
}

/// Soil-specific transformer for time-series prediction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoilTransformer {
    pub transformer: Transformer,
    pub input_features: usize,
    pub output_features: usize,
    pub sequence_length: usize,

    // Normalization parameters
    pub input_mean: Vec<f32>,
    pub input_std: Vec<f32>,
    pub output_mean: Vec<f32>,
    pub output_std: Vec<f32>,
}

impl SoilTransformer {
    pub fn new(
        input_features: usize,
        output_features: usize,
        sequence_length: usize,
        d_model: usize,
        num_layers: usize,
        num_heads: usize,
    ) -> Self {
        let d_ff = d_model * 4; // Standard transformer ratio
        let dropout_rate = 0.1;
        let max_seq_len = sequence_length * 2;

        let transformer = Transformer::new(
            num_layers,
            num_layers,
            d_model,
            num_heads,
            d_ff,
            dropout_rate,
            max_seq_len,
            input_features,
            output_features,
        );

        Self {
            transformer,
            input_features,
            output_features,
            sequence_length,
            input_mean: vec![0.0; input_features],
            input_std: vec![1.0; input_features],
            output_mean: vec![0.0; output_features],
            output_std: vec![1.0; output_features],
        }
    }

    pub fn predict(&mut self, sequence: &[Vec<f32>]) -> Vec<f32> {
        // Normalize input
        let normalized: Vec<Vec<f32>> = sequence
            .iter()
            .map(|input| {
                input
                    .iter()
                    .enumerate()
                    .map(|(i, &x)| {
                        if self.input_std[i] > 1e-6 {
                            (x - self.input_mean[i]) / self.input_std[i]
                        } else {
                            x - self.input_mean[i]
                        }
                    })
                    .collect()
            })
            .collect();

        // Encode
        let encoder_output = self.transformer.encode(&normalized);

        // Decode (using last timestep as initial target)
        let target = vec![normalized.last().unwrap().clone()];
        let decoder_output = self.transformer.decode(&target, &encoder_output);

        // Take last timestep and denormalize
        let last_output = &decoder_output[decoder_output.len() - 1];
        last_output
            .iter()
            .take(self.output_features)
            .enumerate()
            .map(|(i, &x)| x * self.output_std[i] + self.output_mean[i])
            .collect()
    }

    pub fn fit_normalization(&mut self, sequences: &[Vec<Vec<f32>>], targets: &[Vec<f32>]) {
        if sequences.is_empty() {
            return;
        }

        // Flatten all sequences
        let mut all_inputs = Vec::new();
        for seq in sequences {
            for input in seq {
                all_inputs.push(input.clone());
            }
        }

        let n_samples = all_inputs.len() as f32;

        // Calculate input statistics
        self.input_mean = (0..self.input_features)
            .map(|i| all_inputs.iter().map(|x| x[i]).sum::<f32>() / n_samples)
            .collect();

        self.input_std = (0..self.input_features)
            .map(|i| {
                let mean = self.input_mean[i];
                let variance = all_inputs
                    .iter()
                    .map(|x| (x[i] - mean).powi(2))
                    .sum::<f32>()
                    / n_samples;
                variance.sqrt().max(1e-6)
            })
            .collect();

        // Calculate output statistics
        let n_targets = targets.len() as f32;

        self.output_mean = (0..self.output_features)
            .map(|i| targets.iter().map(|x| x[i]).sum::<f32>() / n_targets)
            .collect();

        self.output_std = (0..self.output_features)
            .map(|i| {
                let mean = self.output_mean[i];
                let variance =
                    targets.iter().map(|x| (x[i] - mean).powi(2)).sum::<f32>() / n_targets;
                variance.sqrt().max(1e-6)
            })
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_feed_forward_network() {
        let mut ffn = FeedForwardNetwork::new(64, 256, 0.1);
        let input = vec![vec![0.5; 64]; 10];
        let output = ffn.forward(&input);
        assert_eq!(output.len(), 10);
        assert_eq!(output[0].len(), 64);
    }

    #[test]
    fn test_transformer_encoder_layer() {
        let mut layer = TransformerEncoderLayer::new(64, 4, 256, 0.1);
        let input = vec![vec![0.5; 64]; 10];
        let output = layer.forward(&input);
        assert_eq!(output.len(), 10);
        assert_eq!(output[0].len(), 64);
    }

    #[test]
    fn test_transformer_decoder_layer() {
        let mut layer = TransformerDecoderLayer::new(64, 4, 256, 0.1);
        let target = vec![vec![0.5; 64]; 5];
        let encoder_output = vec![vec![0.3; 64]; 10];
        let output = layer.forward(&target, &encoder_output);
        assert_eq!(output.len(), 5);
        assert_eq!(output[0].len(), 64);
    }

    #[test]
    fn test_transformer_encoder() {
        let mut encoder = TransformerEncoder::new(2, 64, 4, 256, 0.1, 100);
        let input = vec![vec![0.5; 64]; 10];
        let output = encoder.forward(&input);
        assert_eq!(output.len(), 10);
        assert_eq!(output[0].len(), 64);
    }

    #[test]
    fn test_transformer_decoder() {
        let mut decoder = TransformerDecoder::new(2, 64, 4, 256, 0.1, 100);
        let target = vec![vec![0.5; 64]; 5];
        let encoder_output = vec![vec![0.3; 64]; 10];
        let output = decoder.forward(&target, &encoder_output);
        assert_eq!(output.len(), 5);
        assert_eq!(output[0].len(), 64);
    }

    #[test]
    fn test_complete_transformer() {
        let mut transformer = Transformer::new(2, 2, 64, 4, 256, 0.1, 100, 8, 8);
        let src = vec![vec![1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]; 10];
        let tgt = vec![vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]; 5];
        let output = transformer.forward(&src, &tgt);
        assert_eq!(output.len(), 5);
        assert_eq!(output[0].len(), 8);
    }

    #[test]
    fn test_soil_transformer() {
        let mut soil_transformer = SoilTransformer::new(8, 2, 10, 64, 2, 4);
        let sequence = vec![vec![0.5; 8]; 10];
        let prediction = soil_transformer.predict(&sequence);
        assert_eq!(prediction.len(), 2);
    }
}
