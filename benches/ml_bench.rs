use ::sra_engine::*;
use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};

// ============================================================================
// ML Predictor Benchmarks
// ============================================================================

fn benchmark_predictor_training(c: &mut Criterion) {
    let mut group = c.benchmark_group("predictor_training");

    for &training_size in &[10, 50, 100, 500] {
        let engine_cfg = EngineConfig::default();
        let noise_cfg = NoiseConfig::default();
        let sim_cfg = SimulationConfig::default();
        let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
        let mut sim = SimulationGenerator::new(42);

        // Create training data
        let mut inputs = Vec::new();
        let mut targets = Vec::new();

        for i in 0..training_size {
            let reading = sim.generate_reading(i);
            let result = engine.step(&reading).unwrap();

            // Create feature vector from reading
            let features = vec![
                reading.moisture,
                reading.temperature,
                reading.n,
                reading.p,
                reading.k,
                reading.salinity,
                reading.humidity,
            ];

            inputs.push(features);
            targets.push(result.cs);
        }

        let training_data = TrainingData { inputs, targets };
        let config = TrainingConfig::default();

        group.throughput(Throughput::Elements(training_size as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(training_size),
            &training_data,
            |b, data| {
                b.iter(|| {
                    let mut predictor = MLPredictor::new(7, 16, 1);
                    predictor.train(black_box(data), black_box(&config)).ok();
                });
            },
        );
    }
    group.finish();
}

fn benchmark_predictor_single_prediction(c: &mut Criterion) {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(42);

    // Train predictor
    let mut inputs = Vec::new();
    let mut targets = Vec::new();

    for i in 0..100 {
        let reading = sim.generate_reading(i);
        let result = engine.step(&reading).unwrap();

        let features = vec![
            reading.moisture,
            reading.temperature,
            reading.n,
            reading.p,
            reading.k,
            reading.salinity,
            reading.humidity,
        ];

        inputs.push(features);
        targets.push(result.cs);
    }

    let training_data = TrainingData { inputs, targets };
    let config = TrainingConfig::default();

    let mut predictor = MLPredictor::new(7, 16, 1);
    predictor.train(&training_data, &config).ok();

    let test_reading = sim.generate_reading(200);

    c.bench_function("predictor_single_prediction", |b| {
        b.iter(|| predictor.predict_cs(black_box(&test_reading)));
    });
}

fn benchmark_predictor_batch_prediction(c: &mut Criterion) {
    let mut group = c.benchmark_group("predictor_batch_prediction");

    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(42);

    // Train predictor
    let mut inputs = Vec::new();
    let mut targets = Vec::new();

    for i in 0..100 {
        let reading = sim.generate_reading(i);
        let result = engine.step(&reading).unwrap();

        let features = vec![
            reading.moisture,
            reading.temperature,
            reading.n,
            reading.p,
            reading.k,
            reading.salinity,
            reading.humidity,
        ];

        inputs.push(features);
        targets.push(result.cs);
    }

    let training_data = TrainingData { inputs, targets };
    let config = TrainingConfig::default();

    let mut predictor = MLPredictor::new(7, 16, 1);
    predictor.train(&training_data, &config).ok();

    for &batch_size in &[10, 50, 100, 500] {
        let test_readings: Vec<SoilReading> = (200..200 + batch_size)
            .map(|i| sim.generate_reading(i))
            .collect();

        group.throughput(Throughput::Elements(batch_size as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(batch_size),
            &test_readings,
            |b, readings| {
                b.iter(|| {
                    for reading in readings {
                        black_box(predictor.predict_cs(reading));
                    }
                });
            },
        );
    }
    group.finish();
}

// ============================================================================
// Anomaly Detection Benchmarks
// ============================================================================

fn benchmark_anomaly_detector_training(c: &mut Criterion) {
    let mut group = c.benchmark_group("anomaly_detector_training");

    for &window_size in &[10, 50, 100, 500] {
        let mut sim = SimulationGenerator::new(42);
        let readings: Vec<SoilReading> =
            (0..window_size).map(|i| sim.generate_reading(i)).collect();

        group.throughput(Throughput::Elements(window_size as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(window_size),
            &readings,
            |b, readings| {
                b.iter(|| {
                    let mut detector = AnomalyDetector::new(window_size);
                    for reading in readings {
                        detector.update(black_box(reading), 100.0, 0.5);
                    }
                });
            },
        );
    }
    group.finish();
}

fn benchmark_anomaly_detection_single(c: &mut Criterion) {
    let mut sim = SimulationGenerator::new(42);
    let mut detector = AnomalyDetector::new(100);

    // Train with normal data
    for i in 0..100 {
        let reading = sim.generate_reading(i);
        detector.update(&reading, 100.0, 0.5);
    }

    let normal_reading = sim.generate_reading(101);

    c.bench_function("detect_normal_reading", |b| {
        b.iter(|| {
            let anomalies = detector.detect(black_box(&normal_reading));
            black_box(anomalies);
        });
    });

    let anomalous_reading = SoilReading {
        moisture: 95.0,    // Very high
        temperature: 45.0, // Very high
        n: 200.0,          // Very high
        ..Default::default()
    };

    c.bench_function("detect_anomalous_reading", |b| {
        b.iter(|| {
            let anomalies = detector.detect(black_box(&anomalous_reading));
            black_box(anomalies);
        });
    });
}

fn benchmark_anomaly_detection_batch(c: &mut Criterion) {
    let mut group = c.benchmark_group("anomaly_detection_batch");

    let mut sim = SimulationGenerator::new(42);
    let mut detector = AnomalyDetector::new(100);

    // Train with normal data
    for i in 0..100 {
        let reading = sim.generate_reading(i);
        detector.update(&reading, 100.0, 0.5);
    }

    for &batch_size in &[10, 50, 100, 500] {
        let test_readings: Vec<SoilReading> = (200..200 + batch_size)
            .map(|i| sim.generate_reading(i))
            .collect();

        group.throughput(Throughput::Elements(batch_size as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(batch_size),
            &test_readings,
            |b, readings| {
                b.iter(|| {
                    for reading in readings {
                        let anomalies = detector.detect(reading);
                        black_box(anomalies);
                    }
                });
            },
        );
    }
    group.finish();
}

fn benchmark_anomaly_detector_update(c: &mut Criterion) {
    let mut sim = SimulationGenerator::new(42);
    let mut detector = AnomalyDetector::new(100);

    // Initialize with some data
    for i in 0..50 {
        let reading = sim.generate_reading(i);
        detector.update(&reading, 100.0, 0.5);
    }

    let new_reading = sim.generate_reading(100);

    c.bench_function("anomaly_detector_update", |b| {
        b.iter(|| detector.update(black_box(&new_reading), black_box(100.0), black_box(0.5)));
    });
}

// ============================================================================
// Hyperparameter Tuning Benchmarks
// ============================================================================

fn benchmark_hyperparameter_single_evaluation(c: &mut Criterion) {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(42);

    // Prepare training data
    let mut inputs = Vec::new();
    let mut targets = Vec::new();

    for i in 0..100 {
        let reading = sim.generate_reading(i);
        let result = engine.step(&reading).unwrap();

        let features = vec![
            reading.moisture,
            reading.temperature,
            reading.n,
            reading.p,
            reading.k,
            reading.salinity,
            reading.humidity,
        ];

        inputs.push(features);
        targets.push(result.cs);
    }

    let training_data = TrainingData { inputs, targets };

    let train_cfg = TrainingConfig {
        learning_rate: 0.01,
        epochs: 10,
        batch_size: 10,
        hidden_size: 16,
    };

    c.bench_function("hyperparameter_single_evaluation", |b| {
        b.iter(|| {
            let mut predictor = MLPredictor::new(7, 16, 1);
            predictor
                .train(black_box(&training_data), black_box(&train_cfg))
                .ok();
        });
    });
}

fn benchmark_hyperparameter_grid_search(c: &mut Criterion) {
    let mut group = c.benchmark_group("hyperparameter_grid_search");
    group.sample_size(10); // Reduce sample size as this is expensive

    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(42);

    let mut inputs = Vec::new();
    let mut targets = Vec::new();

    for i in 0..100 {
        let reading = sim.generate_reading(i);
        let result = engine.step(&reading).unwrap();

        let features = vec![
            reading.moisture,
            reading.temperature,
            reading.n,
            reading.p,
            reading.k,
            reading.salinity,
            reading.humidity,
        ];

        inputs.push(features);
        targets.push(result.cs);
    }

    let training_data = TrainingData { inputs, targets };

    for &grid_size in &[4, 9] {
        group.bench_with_input(
            BenchmarkId::from_parameter(grid_size),
            &grid_size,
            |b, _| {
                b.iter(|| {
                    // Simulate grid search by training multiple configs
                    let sqrt_size = (grid_size as f32).sqrt() as usize;
                    for lr_idx in 0..sqrt_size {
                        for ep_idx in 0..sqrt_size {
                            let config = TrainingConfig {
                                learning_rate: 0.001 * (1.0 + lr_idx as f32),
                                epochs: 5 + ep_idx * 5,
                                batch_size: 10,
                                hidden_size: 16,
                            };
                            let mut predictor = MLPredictor::new(7, 16, 1);
                            predictor.train(&training_data, &config).ok();
                        }
                    }
                });
            },
        );
    }
    group.finish();
}

// ============================================================================
// Feature Engineering Benchmarks
// ============================================================================

fn benchmark_feature_extraction(c: &mut Criterion) {
    let reading = SoilReading::default();

    c.bench_function("extract_features_from_reading", |b| {
        b.iter(|| {
            // Simulate feature extraction
            let features = vec![
                black_box(&reading).moisture,
                black_box(&reading).temperature,
                black_box(&reading).n,
                black_box(&reading).p,
                black_box(&reading).k,
                black_box(&reading).salinity,
                black_box(&reading).humidity,
                black_box(&reading).soil_type.retention_factor(),
            ];
            black_box(features);
        });
    });
}

fn benchmark_feature_normalization(c: &mut Criterion) {
    let mut sim = SimulationGenerator::new(42);
    let readings: Vec<SoilReading> = (0..100).map(|i| sim.generate_reading(i)).collect();

    c.bench_function("normalize_features_batch", |b| {
        b.iter(|| {
            // Calculate mean and std
            let mut means = vec![0.0; 7];
            let stds = [0.0; 7];

            for reading in &readings {
                let features = [
                    reading.moisture,
                    reading.temperature,
                    reading.n,
                    reading.p,
                    reading.k,
                    reading.salinity,
                    reading.humidity,
                ];

                for (i, &f) in features.iter().enumerate() {
                    means[i] += f;
                }
            }

            for mean in &mut means {
                *mean /= readings.len() as f32;
            }

            black_box((means, stds));
        });
    });
}

// ============================================================================
// Model Evaluation Benchmarks
// ============================================================================

fn benchmark_rmse_calculation(c: &mut Criterion) {
    let predictions: Vec<f32> = (0..1000).map(|i| i as f32 * 0.1).collect();
    let actuals: Vec<f32> = (0..1000).map(|i| i as f32 * 0.1 + 0.5).collect();

    c.bench_function("calculate_rmse_1000_samples", |b| {
        b.iter(|| {
            let mse: f32 = predictions
                .iter()
                .zip(actuals.iter())
                .map(|(&p, &a)| (p - a).powi(2))
                .sum::<f32>()
                / predictions.len() as f32;
            black_box(mse.sqrt());
        });
    });
}

fn benchmark_mae_calculation(c: &mut Criterion) {
    let predictions: Vec<f32> = (0..1000).map(|i| i as f32 * 0.1).collect();
    let actuals: Vec<f32> = (0..1000).map(|i| i as f32 * 0.1 + 0.5).collect();

    c.bench_function("calculate_mae_1000_samples", |b| {
        b.iter(|| {
            let mae: f32 = predictions
                .iter()
                .zip(actuals.iter())
                .map(|(&p, &a)| (p - a).abs())
                .sum::<f32>()
                / predictions.len() as f32;
            black_box(mae);
        });
    });
}

fn benchmark_r2_calculation(c: &mut Criterion) {
    let predictions: Vec<f32> = (0..1000).map(|i| i as f32 * 0.1).collect();
    let actuals: Vec<f32> = (0..1000).map(|i| i as f32 * 0.1 + 0.5).collect();

    c.bench_function("calculate_r2_1000_samples", |b| {
        b.iter(|| {
            let mean: f32 = actuals.iter().sum::<f32>() / actuals.len() as f32;
            let ss_tot: f32 = actuals.iter().map(|&a| (a - mean).powi(2)).sum();
            let ss_res: f32 = predictions
                .iter()
                .zip(actuals.iter())
                .map(|(&p, &a)| (a - p).powi(2))
                .sum();
            let r2 = 1.0 - (ss_res / ss_tot);
            black_box(r2);
        });
    });
}

// ============================================================================
// Configuration
// ============================================================================

criterion_group!(
    predictor_benches,
    benchmark_predictor_training,
    benchmark_predictor_single_prediction,
    benchmark_predictor_batch_prediction,
);

criterion_group!(
    anomaly_benches,
    benchmark_anomaly_detector_training,
    benchmark_anomaly_detection_single,
    benchmark_anomaly_detection_batch,
    benchmark_anomaly_detector_update,
);

criterion_group!(
    tuning_benches,
    benchmark_hyperparameter_single_evaluation,
    benchmark_hyperparameter_grid_search,
);

criterion_group!(
    feature_benches,
    benchmark_feature_extraction,
    benchmark_feature_normalization,
);

criterion_group!(
    evaluation_benches,
    benchmark_rmse_calculation,
    benchmark_mae_calculation,
    benchmark_r2_calculation,
);

criterion_main!(
    predictor_benches,
    anomaly_benches,
    tuning_benches,
    feature_benches,
    evaluation_benches,
);
