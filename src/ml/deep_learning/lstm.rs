use serde::{Deserialize, Serialize};

/// LSTM Cell for time-series processing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LSTMCell {
    pub input_size: usize,
    pub hidden_size: usize,

    // Forget gate parameters
    pub w_f: Vec<Vec<f32>>, // [hidden_size][input_size + hidden_size]
    pub b_f: Vec<f32>,

    // Input gate parameters
    pub w_i: Vec<Vec<f32>>,
    pub b_i: Vec<f32>,

    // Cell gate parameters
    pub w_c: Vec<Vec<f32>>,
    pub b_c: Vec<f32>,

    // Output gate parameters
    pub w_o: Vec<Vec<f32>>,
    pub b_o: Vec<f32>,

    // Hidden state and cell state
    #[serde(skip)]
    pub hidden_state: Vec<f32>,
    #[serde(skip)]
    pub cell_state: Vec<f32>,

    // Cached values for backpropagation
    #[serde(skip)]
    pub last_input: Vec<f32>,
    #[serde(skip)]
    pub last_forget_gate: Vec<f32>,
    #[serde(skip)]
    pub last_input_gate: Vec<f32>,
    #[serde(skip)]
    pub last_cell_gate: Vec<f32>,
    #[serde(skip)]
    pub last_output_gate: Vec<f32>,
    #[serde(skip)]
    pub last_cell_state: Vec<f32>,
}

impl LSTMCell {
    pub fn new(input_size: usize, hidden_size: usize) -> Self {
        let combined_size = input_size + hidden_size;

        // Xavier initialization
        let scale = (2.0 / combined_size as f32).sqrt();

        let w_f = Self::initialize_weights(hidden_size, combined_size, scale);
        let w_i = Self::initialize_weights(hidden_size, combined_size, scale);
        let w_c = Self::initialize_weights(hidden_size, combined_size, scale);
        let w_o = Self::initialize_weights(hidden_size, combined_size, scale);

        Self {
            input_size,
            hidden_size,
            w_f,
            b_f: vec![1.0; hidden_size], // Forget gate bias initialized to 1
            w_i,
            b_i: vec![0.0; hidden_size],
            w_c,
            b_c: vec![0.0; hidden_size],
            w_o,
            b_o: vec![0.0; hidden_size],
            hidden_state: vec![0.0; hidden_size],
            cell_state: vec![0.0; hidden_size],
            last_input: Vec::new(),
            last_forget_gate: Vec::new(),
            last_input_gate: Vec::new(),
            last_cell_gate: Vec::new(),
            last_output_gate: Vec::new(),
            last_cell_state: Vec::new(),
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

    /// Sigmoid activation
    fn sigmoid(x: f32) -> f32 {
        1.0 / (1.0 + (-x).exp())
    }

    /// Tanh activation
    fn tanh(x: f32) -> f32 {
        x.tanh()
    }

    /// Forward pass through LSTM cell
    pub fn forward(&mut self, input: &[f32]) -> Vec<f32> {
        assert_eq!(input.len(), self.input_size, "Input size mismatch");

        self.last_input = input.to_vec();
        self.last_cell_state = self.cell_state.clone();

        // Concatenate input and previous hidden state
        let mut combined = input.to_vec();
        combined.extend(&self.hidden_state);

        // Forget gate: f_t = σ(W_f · [h_{t-1}, x_t] + b_f)
        let mut forget_gate = vec![0.0; self.hidden_size];
        for i in 0..self.hidden_size {
            let mut sum = self.b_f[i];
            for j in 0..combined.len() {
                sum += self.w_f[i][j] * combined[j];
            }
            forget_gate[i] = Self::sigmoid(sum);
        }
        self.last_forget_gate = forget_gate.clone();

        // Input gate: i_t = σ(W_i · [h_{t-1}, x_t] + b_i)
        let mut input_gate = vec![0.0; self.hidden_size];
        for i in 0..self.hidden_size {
            let mut sum = self.b_i[i];
            for j in 0..combined.len() {
                sum += self.w_i[i][j] * combined[j];
            }
            input_gate[i] = Self::sigmoid(sum);
        }
        self.last_input_gate = input_gate.clone();

        // Cell gate: g_t = tanh(W_c · [h_{t-1}, x_t] + b_c)
        let mut cell_gate = vec![0.0; self.hidden_size];
        for i in 0..self.hidden_size {
            let mut sum = self.b_c[i];
            for j in 0..combined.len() {
                sum += self.w_c[i][j] * combined[j];
            }
            cell_gate[i] = Self::tanh(sum);
        }
        self.last_cell_gate = cell_gate.clone();

        // Update cell state: C_t = f_t ⊙ C_{t-1} + i_t ⊙ g_t
        for i in 0..self.hidden_size {
            self.cell_state[i] = forget_gate[i] * self.cell_state[i] + input_gate[i] * cell_gate[i];
        }

        // Output gate: o_t = σ(W_o · [h_{t-1}, x_t] + b_o)
        let mut output_gate = vec![0.0; self.hidden_size];
        for i in 0..self.hidden_size {
            let mut sum = self.b_o[i];
            for j in 0..combined.len() {
                sum += self.w_o[i][j] * combined[j];
            }
            output_gate[i] = Self::sigmoid(sum);
        }
        self.last_output_gate = output_gate.clone();

        // Update hidden state: h_t = o_t ⊙ tanh(C_t)
        for i in 0..self.hidden_size {
            self.hidden_state[i] = output_gate[i] * Self::tanh(self.cell_state[i]);
        }

        self.hidden_state.clone()
    }

    /// Reset hidden and cell states
    pub fn reset_state(&mut self) {
        self.hidden_state = vec![0.0; self.hidden_size];
        self.cell_state = vec![0.0; self.hidden_size];
    }

    /// Get current hidden state
    pub fn get_hidden_state(&self) -> &[f32] {
        &self.hidden_state
    }

    /// Get current cell state
    pub fn get_cell_state(&self) -> &[f32] {
        &self.cell_state
    }

    /// Set hidden state (for transfer learning or warm start)
    pub fn set_hidden_state(&mut self, state: Vec<f32>) {
        assert_eq!(state.len(), self.hidden_size, "Hidden state size mismatch");
        self.hidden_state = state;
    }

    /// Set cell state
    pub fn set_cell_state(&mut self, state: Vec<f32>) {
        assert_eq!(state.len(), self.hidden_size, "Cell state size mismatch");
        self.cell_state = state;
    }
}

/// LSTM Layer that processes sequences
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LSTMLayer {
    pub input_size: usize,
    pub hidden_size: usize,
    pub return_sequences: bool,
    pub bidirectional: bool,

    // Forward cell
    pub cell: LSTMCell,

    // Backward cell (for bidirectional LSTM)
    pub backward_cell: Option<LSTMCell>,

    // Cache for sequence processing
    #[serde(skip)]
    pub sequence_outputs: Vec<Vec<f32>>,
}

impl LSTMLayer {
    pub fn new(input_size: usize, hidden_size: usize) -> Self {
        Self {
            input_size,
            hidden_size,
            return_sequences: false,
            bidirectional: false,
            cell: LSTMCell::new(input_size, hidden_size),
            backward_cell: None,
            sequence_outputs: Vec::new(),
        }
    }

    /// Enable returning full sequence instead of just last output
    pub fn with_return_sequences(mut self, return_sequences: bool) -> Self {
        self.return_sequences = return_sequences;
        self
    }

    /// Enable bidirectional processing
    pub fn with_bidirectional(mut self, bidirectional: bool) -> Self {
        self.bidirectional = bidirectional;
        if bidirectional && self.backward_cell.is_none() {
            self.backward_cell = Some(LSTMCell::new(self.input_size, self.hidden_size));
        }
        self
    }

    /// Process a sequence of inputs
    pub fn forward(&mut self, sequence: &[Vec<f32>]) -> Vec<Vec<f32>> {
        assert!(!sequence.is_empty(), "Empty sequence");
        assert_eq!(sequence[0].len(), self.input_size, "Input size mismatch");

        self.sequence_outputs.clear();
        self.cell.reset_state();

        // Forward pass
        let mut forward_outputs = Vec::new();
        for input in sequence {
            let output = self.cell.forward(input);
            forward_outputs.push(output);
        }

        if self.bidirectional {
            // Backward pass
            if let Some(backward_cell) = &mut self.backward_cell {
                backward_cell.reset_state();
                let mut backward_outputs = Vec::new();

                for input in sequence.iter().rev() {
                    let output = backward_cell.forward(input);
                    backward_outputs.push(output);
                }
                backward_outputs.reverse();

                // Concatenate forward and backward outputs
                self.sequence_outputs = forward_outputs
                    .iter()
                    .zip(&backward_outputs)
                    .map(|(f, b)| {
                        let mut combined = f.clone();
                        combined.extend(b);
                        combined
                    })
                    .collect();
            }
        } else {
            self.sequence_outputs = forward_outputs;
        }

        if self.return_sequences {
            self.sequence_outputs.clone()
        } else {
            // Return only the last output
            vec![self.sequence_outputs.last().unwrap().clone()]
        }
    }

    /// Reset internal states
    pub fn reset_state(&mut self) {
        self.cell.reset_state();
        if let Some(backward_cell) = &mut self.backward_cell {
            backward_cell.reset_state();
        }
    }

    /// Get output size (considering bidirectional)
    pub fn output_size(&self) -> usize {
        if self.bidirectional {
            self.hidden_size * 2
        } else {
            self.hidden_size
        }
    }
}

/// Stacked LSTM for deep time-series modeling
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StackedLSTM {
    pub layers: Vec<LSTMLayer>,
}

impl StackedLSTM {
    pub fn new(input_size: usize, hidden_sizes: Vec<usize>) -> Self {
        let mut layers: Vec<LSTMLayer> = Vec::new();

        for (i, &hidden_size) in hidden_sizes.iter().enumerate() {
            let layer_input_size = if i == 0 {
                input_size
            } else {
                layers[i - 1].output_size()
            };

            let mut layer = LSTMLayer::new(layer_input_size, hidden_size);

            // All layers except the last should return sequences
            if i < hidden_sizes.len() - 1 {
                layer = layer.with_return_sequences(true);
            }

            layers.push(layer);
        }

        Self { layers }
    }

    /// Forward pass through all LSTM layers
    pub fn forward(&mut self, sequence: &[Vec<f32>]) -> Vec<Vec<f32>> {
        let mut output = sequence.to_vec();

        for layer in &mut self.layers {
            output = layer.forward(&output);
        }

        output
    }

    /// Reset all layer states
    pub fn reset_state(&mut self) {
        for layer in &mut self.layers {
            layer.reset_state();
        }
    }
}

/// Time-series predictor using LSTM
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LSTMPredictor {
    pub lstm: StackedLSTM,
    pub output_layer: Vec<Vec<f32>>, // Dense layer weights
    pub output_bias: Vec<f32>,
    pub sequence_length: usize,
    pub output_size: usize,

    // Normalization parameters
    pub input_mean: Vec<f32>,
    pub input_std: Vec<f32>,
    pub output_mean: Vec<f32>,
    pub output_std: Vec<f32>,
}

impl LSTMPredictor {
    pub fn new(
        input_size: usize,
        hidden_sizes: Vec<usize>,
        output_size: usize,
        sequence_length: usize,
    ) -> Self {
        let lstm = StackedLSTM::new(input_size, hidden_sizes);

        let last_hidden_size = lstm.layers.last().unwrap().output_size();

        // Initialize output layer
        let scale = (2.0 / last_hidden_size as f32).sqrt();
        let output_layer = (0..output_size)
            .map(|_| {
                (0..last_hidden_size)
                    .map(|_| (rand::random::<f32>() * 2.0 - 1.0) * scale)
                    .collect()
            })
            .collect();

        Self {
            lstm,
            output_layer,
            output_bias: vec![0.0; output_size],
            sequence_length,
            output_size,
            input_mean: vec![0.0; input_size],
            input_std: vec![1.0; input_size],
            output_mean: vec![0.0; output_size],
            output_std: vec![1.0; output_size],
        }
    }

    /// Normalize sequence
    fn normalize_sequence(&self, sequence: &[Vec<f32>]) -> Vec<Vec<f32>> {
        sequence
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
            .collect()
    }

    /// Denormalize output
    fn denormalize_output(&self, output: &[f32]) -> Vec<f32> {
        output
            .iter()
            .enumerate()
            .map(|(i, &x)| x * self.output_std[i] + self.output_mean[i])
            .collect()
    }

    /// Predict next values given a sequence
    pub fn predict(&mut self, sequence: &[Vec<f32>]) -> Vec<f32> {
        assert_eq!(
            sequence.len(),
            self.sequence_length,
            "Sequence length mismatch"
        );

        // Normalize input
        let normalized = self.normalize_sequence(sequence);

        // LSTM forward pass
        let lstm_output = self.lstm.forward(&normalized);
        let last_hidden = &lstm_output[0]; // Get last timestep output

        // Dense output layer
        let mut output = vec![0.0; self.output_size];
        for i in 0..self.output_size {
            let mut sum = self.output_bias[i];
            for j in 0..last_hidden.len() {
                sum += self.output_layer[i][j] * last_hidden[j];
            }
            output[i] = sum;
        }

        // Denormalize output
        self.denormalize_output(&output)
    }

    /// Calculate normalization parameters from training data
    pub fn fit_normalization(&mut self, sequences: &[Vec<Vec<f32>>], targets: &[Vec<f32>]) {
        if sequences.is_empty() {
            return;
        }

        let input_size = sequences[0][0].len();
        let output_size = targets[0].len();

        // Flatten all sequences for input statistics
        let mut all_inputs = Vec::new();
        for seq in sequences {
            for input in seq {
                all_inputs.push(input.clone());
            }
        }

        let n_samples = all_inputs.len() as f32;

        // Calculate input mean
        self.input_mean = (0..input_size)
            .map(|i| all_inputs.iter().map(|x| x[i]).sum::<f32>() / n_samples)
            .collect();

        // Calculate input std
        self.input_std = (0..input_size)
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

        self.output_mean = (0..output_size)
            .map(|i| targets.iter().map(|x| x[i]).sum::<f32>() / n_targets)
            .collect();

        self.output_std = (0..output_size)
            .map(|i| {
                let mean = self.output_mean[i];
                let variance =
                    targets.iter().map(|x| (x[i] - mean).powi(2)).sum::<f32>() / n_targets;
                variance.sqrt().max(1e-6)
            })
            .collect();
    }

    /// Reset LSTM states
    pub fn reset(&mut self) {
        self.lstm.reset_state();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lstm_cell() {
        let mut cell = LSTMCell::new(3, 4);
        let input = vec![1.0, 2.0, 3.0];
        let output = cell.forward(&input);

        assert_eq!(output.len(), 4);
        assert_eq!(cell.hidden_state.len(), 4);
        assert_eq!(cell.cell_state.len(), 4);
    }

    #[test]
    fn test_lstm_layer() {
        let mut layer = LSTMLayer::new(3, 4);
        let sequence = vec![
            vec![1.0, 2.0, 3.0],
            vec![2.0, 3.0, 4.0],
            vec![3.0, 4.0, 5.0],
        ];

        let output = layer.forward(&sequence);
        assert_eq!(output.len(), 1); // return_sequences = false
        assert_eq!(output[0].len(), 4);
    }

    #[test]
    fn test_lstm_layer_return_sequences() {
        let mut layer = LSTMLayer::new(3, 4).with_return_sequences(true);
        let sequence = vec![
            vec![1.0, 2.0, 3.0],
            vec![2.0, 3.0, 4.0],
            vec![3.0, 4.0, 5.0],
        ];

        let output = layer.forward(&sequence);
        assert_eq!(output.len(), 3); // return_sequences = true
        assert_eq!(output[0].len(), 4);
    }

    #[test]
    fn test_bidirectional_lstm() {
        let mut layer = LSTMLayer::new(3, 4).with_bidirectional(true);
        let sequence = vec![
            vec![1.0, 2.0, 3.0],
            vec![2.0, 3.0, 4.0],
            vec![3.0, 4.0, 5.0],
        ];

        let output = layer.forward(&sequence);
        assert_eq!(output.len(), 1);
        assert_eq!(output[0].len(), 8); // 4 * 2 for bidirectional
    }

    #[test]
    fn test_stacked_lstm() {
        let mut lstm = StackedLSTM::new(3, vec![8, 4]);
        let sequence = vec![
            vec![1.0, 2.0, 3.0],
            vec![2.0, 3.0, 4.0],
            vec![3.0, 4.0, 5.0],
        ];

        let output = lstm.forward(&sequence);
        assert_eq!(output.len(), 1);
        assert_eq!(output[0].len(), 4);
    }

    #[test]
    fn test_lstm_predictor() {
        let mut predictor = LSTMPredictor::new(3, vec![8, 4], 2, 5);

        let sequence = vec![
            vec![1.0, 2.0, 3.0],
            vec![2.0, 3.0, 4.0],
            vec![3.0, 4.0, 5.0],
            vec![4.0, 5.0, 6.0],
            vec![5.0, 6.0, 7.0],
        ];

        let prediction = predictor.predict(&sequence);
        assert_eq!(prediction.len(), 2);
    }
}
