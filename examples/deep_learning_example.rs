use sra_engine::ml::{
    Activation, AdvancedSoilPredictor, DeepNetwork, DeepTrainingConfig, LRScheduler, LSTMPredictor,
    LossFunction, OptimizerType, PredictorArchitecture, Trainer,
};
use sra_engine::soil_data::SoilReading;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();

    println!("\n╔════════════════════════════════════════════════════════╗");
    println!("║     SRA Engine - Deep Learning Examples               ║");
    println!("╚════════════════════════════════════════════════════════╝\n");

    // Example 1: Deep Feedforward Network
    println!("📊 Example 1: Deep Feedforward Neural Network");
    println!("─────────────────────────────────────────────────────────");
    example_1_deep_feedforward()?;

    // Example 2: LSTM Time-Series Prediction
    println!("\n📈 Example 2: LSTM Time-Series Prediction");
    println!("─────────────────────────────────────────────────────────");
    example_2_lstm_prediction()?;

    // Example 3: Advanced Soil Predictor
    println!("\n🌱 Example 3: Advanced Soil Predictor");
    println!("─────────────────────────────────────────────────────────");
    example_3_advanced_predictor()?;

    // Example 4: Custom Network Architecture
    println!("\n🏗️  Example 4: Custom Network Architecture");
    println!("─────────────────────────────────────────────────────────");
    example_4_custom_architecture()?;

    // Example 5: Learning Rate Scheduling
    println!("\n⚡ Example 5: Learning Rate Scheduling");
    println!("─────────────────────────────────────────────────────────");
    example_5_lr_scheduling()?;

    println!("\n✅ All examples completed successfully!\n");

    Ok(())
}

/// Example 1: Deep Feedforward Network for Soil Prediction
fn example_1_deep_feedforward() -> Result<(), Box<dyn std::error::Error>> {
    // Create a deep network with multiple layers
    let network = DeepNetwork::new(8, 2, LossFunction::MSE)
        .add_dense(64, Activation::ReLU)
        .add_batch_norm()
        .add_dropout(0.2)
        .add_dense(32, Activation::ReLU)
        .add_batch_norm()
        .add_dropout(0.2)
        .add_dense(16, Activation::ReLU)
        .add_dense(2, Activation::Linear)
        .with_l2(0.001); // L2 regularization

    println!("✓ Created deep network with 4 dense layers");
    println!("  - Input: 8 features (soil properties)");
    println!("  - Hidden: [64, 32, 16] with ReLU activation");
    println!("  - Output: 2 predictions (Cs, moisture)");
    println!("  - Regularization: L2 (λ=0.001), Dropout (0.2)");
    println!("  - Normalization: Batch normalization after dense layers");

    // Generate synthetic training data
    let mut x_train = Vec::new();
    let mut y_train = Vec::new();

    for i in 0..100 {
        let salinity = 0.3 + (i as f32 * 0.01);
        let n = 10.0 + (i as f32 * 0.5);
        let p = 5.0 + (i as f32 * 0.3);
        let k = 15.0 + (i as f32 * 0.4);

        x_train.push(vec![
            salinity, n, p, k, 25.0, // temperature
            60.0, // humidity
            40.0, // moisture
            0.75, // retention factor
        ]);

        // Target: Cs and future moisture
        let cs = (0.5 - salinity * 0.3).clamp(0.0, 1.0);
        let moisture = 45.0 + (n - 10.0) * 0.5;
        y_train.push(vec![cs, moisture]);
    }

    // Configure training
    let config = DeepTrainingConfig {
        epochs: 50,
        batch_size: 16,
        validation_split: 0.2,
        early_stopping_patience: 10,
        min_delta: 1e-4,
        shuffle: true,
        verbose: false,
    };

    // Create optimizer
    let optimizer = OptimizerType::Adam {
        learning_rate: 0.001,
        beta1: 0.9,
        beta2: 0.999,
        epsilon: 1e-8,
    };

    let scheduler = LRScheduler::ReduceOnPlateau {
        patience: 5,
        factor: 0.5,
        min_lr: 1e-6,
    };

    // Train the network
    let mut trainer = Trainer::new(network, optimizer, scheduler, config);
    println!("\n🔄 Training network...");
    let history = trainer.train(&x_train, &y_train)?;

    println!("✓ Training completed!");
    println!("  - Best validation loss: {:.6}", history.best_val_loss);
    println!("  - Best epoch: {}", history.best_epoch + 1);
    println!("  - Total epochs: {}", history.train_losses.len());

    Ok(())
}

/// Example 2: LSTM for Time-Series Soil Prediction
fn example_2_lstm_prediction() -> Result<(), Box<dyn std::error::Error>> {
    let input_size = 8; // Soil features
    let hidden_sizes = vec![32, 16]; // Two LSTM layers
    let output_size = 2; // Predictions
    let sequence_length = 10; // Look back 10 time steps

    let mut lstm = LSTMPredictor::new(input_size, hidden_sizes, output_size, sequence_length);

    println!("✓ Created LSTM predictor");
    println!("  - Architecture: Stacked LSTM [32, 16]");
    println!("  - Sequence length: {}", sequence_length);
    println!("  - Input features: {}", input_size);
    println!("  - Output predictions: {}", output_size);

    // Generate synthetic time-series data
    let mut sequences = Vec::new();
    let mut targets = Vec::new();

    for seq_idx in 0..20 {
        let mut sequence = Vec::new();
        for t in 0..sequence_length {
            let time_factor = (seq_idx * sequence_length + t) as f32 * 0.1;
            sequence.push(vec![
                0.5 + (time_factor * 0.01).sin() * 0.1,   // salinity variation
                10.0 + time_factor * 0.1,                 // n
                5.0 + (time_factor * 0.05).cos() * 2.0,   // p
                15.0 + time_factor * 0.05,                // k
                20.0 + (time_factor * 0.1).sin() * 5.0,   // temperature variation
                50.0 + (time_factor * 0.08).cos() * 10.0, // humidity variation
                40.0 + time_factor * 0.2,                 // moisture trend
                0.75,                                     // retention factor
            ]);
        }
        sequences.push(sequence);

        // Target: predict Cs and moisture at next time step
        let next_cs = 0.6 + (seq_idx as f32 * 0.01).sin() * 0.1;
        let next_moisture = 45.0 + seq_idx as f32 * 0.5;
        targets.push(vec![next_cs, next_moisture]);
    }

    // Fit normalization
    lstm.fit_normalization(&sequences, &targets);
    println!("\n✓ Normalization fitted on {} sequences", sequences.len());

    // Make a prediction
    let test_sequence = &sequences[0];
    lstm.reset();
    let prediction = lstm.predict(test_sequence);

    println!("\n📊 Sample prediction:");
    println!("  - Predicted Cs: {:.4}", prediction[0]);
    println!("  - Predicted moisture: {:.2}%", prediction[1]);
    println!("  - Actual Cs: {:.4}", targets[0][0]);
    println!("  - Actual moisture: {:.2}%", targets[0][1]);

    Ok(())
}

/// Example 3: Advanced Soil Predictor with Multiple Architectures
fn example_3_advanced_predictor() -> Result<(), Box<dyn std::error::Error>> {
    // Test different architectures
    let architectures = vec![
        (
            "Deep Feedforward",
            PredictorArchitecture::DeepFeedforward {
                hidden_layers: vec![64, 32, 16],
                dropout_rate: 0.3,
                use_batch_norm: true,
            },
        ),
        (
            "LSTM",
            PredictorArchitecture::LSTM {
                hidden_sizes: vec![32, 16],
                sequence_length: 5,
            },
        ),
    ];

    for (name, architecture) in architectures {
        println!("\n🧠 Testing architecture: {}", name);

        let mut predictor = AdvancedSoilPredictor::new(architecture.clone());

        // Generate training data
        let mut inputs = Vec::new();
        let mut targets = Vec::new();

        for i in 0..50 {
            let reading = SoilReading {
                salinity: 0.3 + i as f32 * 0.01,
                n: 10.0 + i as f32 * 0.5,
                p: 5.0 + i as f32 * 0.3,
                k: 15.0 + i as f32 * 0.4,
                temperature: 20.0 + (i as f32 * 0.1).sin() * 5.0,
                humidity: 60.0,
                moisture: 40.0,
                ..Default::default()
            };

            let features = predictor.extract_features(&reading);
            inputs.push(features);

            // Synthetic targets
            let cs = (0.6 - reading.salinity * 0.3).clamp(0.0, 1.0);
            let moisture = 45.0 + reading.n * 0.1;
            targets.push(vec![cs, moisture]);
        }

        // Train
        match &architecture {
            PredictorArchitecture::DeepFeedforward { .. } => {
                let config = DeepTrainingConfig {
                    epochs: 30,
                    batch_size: 8,
                    validation_split: 0.2,
                    early_stopping_patience: 10,
                    min_delta: 1e-4,
                    shuffle: true,
                    verbose: false,
                };

                match predictor.train(inputs, targets, Some(config)) {
                    Ok(loss) => {
                        println!("  ✓ Training complete - Loss: {:.6}", loss);

                        // Test prediction
                        let test_reading = SoilReading {
                            salinity: 0.45,
                            n: 15.0,
                            p: 6.0,
                            k: 18.0,
                            temperature: 22.0,
                            humidity: 65.0,
                            moisture: 42.0,
                            ..Default::default()
                        };

                        if let Ok((cs, moisture)) = predictor.predict_multiple(&test_reading) {
                            println!("  📊 Sample prediction:");
                            println!("     - Cs: {:.4}", cs);
                            println!("     - Moisture: {:.2}%", moisture);
                        }
                    }
                    Err(e) => println!("  ✗ Training failed: {}", e),
                }
            }
            PredictorArchitecture::LSTM { .. } => match predictor.train(inputs, targets, None) {
                Ok(_) => println!("  ✓ LSTM prepared with training data"),
                Err(e) => println!("  ✗ Preparation failed: {}", e),
            },
            _ => {}
        }

        // Print summary
        println!("{}", predictor.summary());
    }

    Ok(())
}

/// Example 4: Custom Network Architecture with Different Activations
fn example_4_custom_architecture() -> Result<(), Box<dyn std::error::Error>> {
    println!("Building custom architectures with different activation functions:\n");

    let activations = vec![
        ("ReLU", Activation::ReLU),
        ("LeakyReLU", Activation::LeakyReLU(0.01)),
        ("ELU", Activation::ELU(1.0)),
        ("SELU", Activation::SELU),
        ("Swish", Activation::Swish),
        ("GELU", Activation::GELU),
    ];

    for (name, activation) in activations {
        let _network = DeepNetwork::new(8, 1, LossFunction::MSE)
            .add_dense(32, activation)
            .add_dense(16, activation)
            .add_dense(1, Activation::Linear);

        println!("  ✓ Network with {} activation", name);
        println!("    - Architecture: [8 → 32 → 16 → 1]");
        println!("    - Parameters: ~900 (approximate)");
    }

    println!("\n🎯 Activation function characteristics:");
    println!("  • ReLU: Fast, simple, may have dead neurons");
    println!("  • LeakyReLU: Prevents dead neurons with small negative slope");
    println!("  • ELU: Smooth, negative saturation for regularization");
    println!("  • SELU: Self-normalizing, good for deep networks");
    println!("  • Swish: Smooth, unbounded above, bounded below");
    println!("  • GELU: Used in transformers, smooth approximation");

    Ok(())
}

/// Example 5: Learning Rate Scheduling Strategies
fn example_5_lr_scheduling() -> Result<(), Box<dyn std::error::Error>> {
    println!("Demonstrating learning rate schedulers:\n");

    let schedulers = vec![
        ("Constant", LRScheduler::Constant),
        (
            "Step Decay",
            LRScheduler::StepDecay {
                step_size: 10,
                gamma: 0.5,
            },
        ),
        (
            "Exponential Decay",
            LRScheduler::ExponentialDecay { gamma: 0.95 },
        ),
        (
            "Cosine Annealing",
            LRScheduler::CosineAnnealing {
                t_max: 50,
                eta_min: 1e-6,
            },
        ),
        (
            "Warmup + Cosine",
            LRScheduler::WarmupCosine {
                warmup_epochs: 10,
                total_epochs: 100,
            },
        ),
    ];

    for (name, scheduler) in schedulers {
        println!("📉 {} Scheduler:", name);

        let initial_lr = 0.001;
        println!(
            "   Epoch    0: LR = {:.6}",
            scheduler.get_lr(initial_lr, 0, None, 0)
        );
        println!(
            "   Epoch   10: LR = {:.6}",
            scheduler.get_lr(initial_lr, 10, None, 0)
        );
        println!(
            "   Epoch   50: LR = {:.6}",
            scheduler.get_lr(initial_lr, 50, None, 0)
        );
        println!(
            "   Epoch  100: LR = {:.6}",
            scheduler.get_lr(initial_lr, 100, None, 0)
        );
        println!();
    }

    println!("💡 When to use each scheduler:");
    println!("  • Constant: Baseline, simple problems");
    println!("  • Step Decay: Periodic improvements, stable training");
    println!("  • Exponential: Smooth decay, long training");
    println!("  • Cosine Annealing: Cyclical learning, find better minima");
    println!("  • Warmup + Cosine: Large batches, transformer-style training");

    Ok(())
}
