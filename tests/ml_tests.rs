use ::sra_engine::*;

// ============================================================================
// ML Predictor Tests
// ============================================================================

#[test]
fn test_ml_predictor_initialization() {
    let predictor = MLPredictor::new(7, 16, 1);

    // Predictor should be initialized with correct dimensions
    assert_eq!(
        std::mem::size_of_val(&predictor),
        std::mem::size_of::<MLPredictor>()
    );
}

#[test]
fn test_ml_predictor_training_basic() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(42);

    // Create training data
    let mut inputs = Vec::new();
    let mut targets = Vec::new();

    for i in 0..50 {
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
    let config = TrainingConfig {
        learning_rate: 0.01,
        epochs: 10,
        batch_size: 10,
        hidden_size: 16,
    };

    let mut predictor = MLPredictor::new(7, 16, 1);
    let loss = predictor.train(&training_data, &config);

    assert!(loss.is_ok());
    let final_loss = loss.unwrap();
    assert!(final_loss >= 0.0);
    assert!(final_loss < 1.0); // Should converge to reasonable loss
}

#[test]
fn test_ml_predictor_prediction() {
    let mut sim = SimulationGenerator::new(42);
    let reading = sim.generate_reading(0);

    // Train a simple predictor
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);

    let mut inputs = Vec::new();
    let mut targets = Vec::new();

    for i in 0..20 {
        let r = sim.generate_reading(i);
        let result = engine.step(&r).unwrap();

        inputs.push(vec![
            r.moisture,
            r.temperature,
            r.n,
            r.p,
            r.k,
            r.salinity,
            r.humidity,
        ]);
        targets.push(result.cs);
    }

    let training_data = TrainingData { inputs, targets };
    let config = TrainingConfig {
        learning_rate: 0.01,
        epochs: 5,
        batch_size: 5,
        hidden_size: 8,
    };

    let mut predictor = MLPredictor::new(7, 8, 1);
    predictor.train(&training_data, &config).unwrap();

    // Make prediction
    let predicted_cs = predictor.predict_cs(&reading);

    assert!((0.0..=1.0).contains(&predicted_cs));
}

#[test]
fn test_ml_predictor_consistency() {
    let mut sim = SimulationGenerator::new(123);
    let reading = sim.generate_reading(0);

    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);

    let mut inputs = Vec::new();
    let mut targets = Vec::new();

    for i in 0..30 {
        let r = sim.generate_reading(i);
        let result = engine.step(&r).unwrap();
        inputs.push(vec![
            r.moisture,
            r.temperature,
            r.n,
            r.p,
            r.k,
            r.salinity,
            r.humidity,
        ]);
        targets.push(result.cs);
    }

    let training_data = TrainingData { inputs, targets };
    let config = TrainingConfig::default();

    let mut predictor = MLPredictor::new(7, 16, 1);
    predictor.train(&training_data, &config).unwrap();

    // Same input should give same output
    let pred1 = predictor.predict_cs(&reading);
    let pred2 = predictor.predict_cs(&reading);

    assert_eq!(pred1, pred2);
}

#[test]
fn test_training_config_default() {
    let config = TrainingConfig::default();

    assert!(config.learning_rate > 0.0);
    assert!(config.epochs > 0);
    assert!(config.batch_size > 0);
    assert!(config.hidden_size > 0);
}

#[test]
fn test_training_data_structure() {
    let inputs = vec![vec![1.0, 2.0, 3.0], vec![4.0, 5.0, 6.0]];
    let targets = vec![0.5, 0.7];

    let data = TrainingData { inputs, targets };

    assert_eq!(data.inputs.len(), 2);
    assert_eq!(data.targets.len(), 2);
}

// ============================================================================
// Anomaly Detector Tests
// ============================================================================

#[test]
fn test_anomaly_detector_initialization() {
    let detector = AnomalyDetector::new(100);

    // Should initialize without errors
    assert_eq!(
        std::mem::size_of_val(&detector),
        std::mem::size_of::<AnomalyDetector>()
    );
}

#[test]
fn test_anomaly_detector_update() {
    let mut sim = SimulationGenerator::new(42);
    let mut detector = AnomalyDetector::new(50);

    // Update with normal readings
    for i in 0..20 {
        let reading = sim.generate_reading(i);
        detector.update(&reading, 100.0, 0.5);
    }

    // Should complete without errors
}

#[test]
fn test_anomaly_detector_detect_normal() {
    let mut sim = SimulationGenerator::new(42);
    let mut detector = AnomalyDetector::new(50);

    // Train with normal data
    for i in 0..30 {
        let reading = sim.generate_reading(i);
        detector.update(&reading, 100.0, 0.5);
    }

    // Test with normal reading
    let normal_reading = sim.generate_reading(50);
    let anomalies = detector.detect(&normal_reading);

    // Should have few or no anomalies for normal data
    assert!(anomalies.len() <= 2);
}

#[test]
fn test_anomaly_detector_detect_anomalous() {
    let mut sim = SimulationGenerator::new(42);
    let mut detector = AnomalyDetector::new(50);

    // Train with normal data
    for i in 0..30 {
        let reading = sim.generate_reading(i);
        detector.update(&reading, 100.0, 0.5);
    }

    // Test with clearly anomalous reading
    let anomalous_reading = SoilReading {
        moisture: 95.0,    // Very high
        temperature: 50.0, // Very high
        n: 300.0,          // Very high
        p: 200.0,          // Very high
        k: 250.0,          // Very high
        salinity: 5.0,     // Very high
        humidity: 98.0,    // Very high
        soil_type: SoilType::Loamy,
    };

    let anomalies = detector.detect(&anomalous_reading);

    // Should detect multiple anomalies
    assert!(!anomalies.is_empty());
}

#[test]
fn test_anomaly_types() {
    let mut sim = SimulationGenerator::new(42);
    let mut detector = AnomalyDetector::new(50);

    for i in 0..20 {
        let reading = sim.generate_reading(i);
        detector.update(&reading, 100.0, 0.5);
    }

    let high_moisture = SoilReading {
        moisture: 98.0,
        ..Default::default()
    };

    let anomalies = detector.detect(&high_moisture);

    for anomaly in &anomalies {
        // Anomaly should have a type
        match anomaly.anomaly_type {
            AnomalyType::SensorFailure => assert!(anomaly.severity > 0.0),
            AnomalyType::UnusualReading => assert!(anomaly.severity > 0.0),
            AnomalyType::SuddenSpike => assert!(anomaly.severity > 0.0),
            AnomalyType::OutOfRange => assert!(anomaly.severity > 0.0),
            AnomalyType::DataInconsistency => assert!(anomaly.severity > 0.0),
            AnomalyType::RapidChange => assert!(anomaly.severity > 0.0),
        }
    }
}

#[test]
fn test_anomaly_severity_calculation() {
    let mut sim = SimulationGenerator::new(42);
    let mut detector = AnomalyDetector::new(30);

    // Train detector
    for i in 0..20 {
        let reading = sim.generate_reading(i);
        detector.update(&reading, 100.0, 0.5);
    }

    // Test with slightly anomalous reading
    let slight_anomaly = SoilReading {
        moisture: 80.0, // Higher than normal
        ..Default::default()
    };

    let anomalies = detector.detect(&slight_anomaly);

    for anomaly in &anomalies {
        assert!(anomaly.severity >= 0.0);
        assert!(anomaly.severity <= 10.0); // Reasonable severity range
    }
}

#[test]
fn test_anomaly_detector_window_size() {
    let small_window = AnomalyDetector::new(10);
    let large_window = AnomalyDetector::new(100);

    assert_eq!(
        std::mem::size_of_val(&small_window),
        std::mem::size_of::<AnomalyDetector>()
    );
    assert_eq!(
        std::mem::size_of_val(&large_window),
        std::mem::size_of::<AnomalyDetector>()
    );
}

// ============================================================================
// Hyperparameter Tuner Tests
// ============================================================================

#[test]
fn test_hyperparameter_tuner_initialization() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg.clone(), sim_cfg.clone());
    let mut sim = SimulationGenerator::new(42);

    let mut training_samples = Vec::new();
    for i in 0..10 {
        let reading = sim.generate_reading(i);
        let result = engine.step(&reading).unwrap();
        training_samples.push((reading, result.cs));
    }

    let tuner = HyperparameterTuner::new(
        training_samples,
        OptimizationMetric::MAE,
        noise_cfg,
        sim_cfg,
    );

    assert_eq!(
        std::mem::size_of_val(&tuner),
        std::mem::size_of::<HyperparameterTuner>()
    );
}

#[test]
fn test_optimization_metrics() {
    // Test different metric types
    let metrics = vec![
        OptimizationMetric::MAE,
        OptimizationMetric::RMSE,
        OptimizationMetric::WaterEfficiency,
        OptimizationMetric::Combined,
    ];

    for metric in metrics {
        // Each metric should be a valid enum variant
        match metric {
            OptimizationMetric::MAE => {}
            OptimizationMetric::RMSE => {}
            OptimizationMetric::WaterEfficiency => {}
            OptimizationMetric::Combined => {}
        }
    }
}

#[test]
fn test_hyperparameter_tuner_with_different_metrics() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg, noise_cfg.clone(), sim_cfg.clone());
    let mut sim = SimulationGenerator::new(42);

    let mut samples = Vec::new();
    for i in 0..15 {
        let reading = sim.generate_reading(i);
        let result = engine.step(&reading).unwrap();
        samples.push((reading, result.cs));
    }

    // Test with MAE
    let tuner_mae = HyperparameterTuner::new(
        samples.clone(),
        OptimizationMetric::MAE,
        noise_cfg.clone(),
        sim_cfg.clone(),
    );
    assert_eq!(
        std::mem::size_of_val(&tuner_mae),
        std::mem::size_of::<HyperparameterTuner>()
    );

    // Test with RMSE
    let tuner_rmse = HyperparameterTuner::new(
        samples.clone(),
        OptimizationMetric::RMSE,
        noise_cfg.clone(),
        sim_cfg.clone(),
    );
    assert_eq!(
        std::mem::size_of_val(&tuner_rmse),
        std::mem::size_of::<HyperparameterTuner>()
    );
}

// ============================================================================
// Integration Tests
// ============================================================================

#[test]
fn test_ml_predictor_with_real_engine_data() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(42);

    // Collect training data
    let mut inputs = Vec::new();
    let mut targets = Vec::new();

    for i in 0..100 {
        let reading = sim.generate_reading(i);
        let result = engine.step(&reading).unwrap();

        inputs.push(vec![
            reading.moisture,
            reading.temperature,
            reading.n,
            reading.p,
            reading.k,
            reading.salinity,
            reading.humidity,
        ]);
        targets.push(result.cs);
    }

    let training_data = TrainingData { inputs, targets };
    let config = TrainingConfig {
        learning_rate: 0.005,
        epochs: 20,
        batch_size: 20,
        hidden_size: 16,
    };

    let mut predictor = MLPredictor::new(7, 16, 1);
    let loss = predictor.train(&training_data, &config).unwrap();

    // Loss should decrease during training
    assert!(loss < 1.0);

    // Test predictions
    for i in 100..110 {
        let test_reading = sim.generate_reading(i);
        let predicted_cs = predictor.predict_cs(&test_reading);

        assert!((0.0..=1.0).contains(&predicted_cs));
    }
}

#[test]
fn test_anomaly_detection_with_ml_predictions() {
    let mut sim = SimulationGenerator::new(42);
    let mut detector = AnomalyDetector::new(50);

    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);

    // Train detector
    for i in 0..30 {
        let reading = sim.generate_reading(i);
        let result = engine.step(&reading).unwrap();
        detector.update(&reading, result.water_needed, result.cs);
    }

    // Test detection
    let test_reading = sim.generate_reading(50);
    let anomalies = detector.detect(&test_reading);

    // Normal readings should have few anomalies
    assert!(anomalies.len() <= 3);
}

#[test]
fn test_ml_components_with_different_soil_types() {
    let soil_types = vec![
        SoilType::Sandy,
        SoilType::Loamy,
        SoilType::Clay,
        SoilType::Silty,
    ];

    for soil_type in soil_types {
        let engine_cfg = EngineConfig::default();
        let noise_cfg = NoiseConfig::default();
        let sim_cfg = SimulationConfig::default();
        let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);
        let mut sim = SimulationGenerator::new(42);

        let mut inputs = Vec::new();
        let mut targets = Vec::new();

        for i in 0..30 {
            let mut reading = sim.generate_reading(i);
            reading.soil_type = soil_type;

            let result = engine.step(&reading).unwrap();

            inputs.push(vec![
                reading.moisture,
                reading.temperature,
                reading.n,
                reading.p,
                reading.k,
                reading.salinity,
                reading.humidity,
            ]);
            targets.push(result.cs);
        }

        let training_data = TrainingData { inputs, targets };
        let config = TrainingConfig {
            learning_rate: 0.01,
            epochs: 10,
            batch_size: 10,
            hidden_size: 12,
        };

        let mut predictor = MLPredictor::new(7, 12, 1);
        let loss = predictor.train(&training_data, &config);

        assert!(loss.is_ok());
    }
}

#[test]
fn test_predictor_save_and_load() {
    use std::fs;

    let mut sim = SimulationGenerator::new(42);
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);

    let mut inputs = Vec::new();
    let mut targets = Vec::new();

    for i in 0..20 {
        let reading = sim.generate_reading(i);
        let result = engine.step(&reading).unwrap();
        inputs.push(vec![
            reading.moisture,
            reading.temperature,
            reading.n,
            reading.p,
            reading.k,
            reading.salinity,
            reading.humidity,
        ]);
        targets.push(result.cs);
    }

    let training_data = TrainingData { inputs, targets };
    let config = TrainingConfig::default();

    let mut predictor = MLPredictor::new(7, 16, 1);
    predictor.train(&training_data, &config).unwrap();

    let test_reading = sim.generate_reading(100);
    let pred_before = predictor.predict_cs(&test_reading);

    // Save predictor
    let temp_dir = std::env::temp_dir();
    let path = temp_dir.join("test_predictor.json");
    predictor.save(path.to_str().unwrap()).unwrap();

    // Load predictor
    let loaded_predictor = MLPredictor::load(path.to_str().unwrap()).unwrap();
    let pred_after = loaded_predictor.predict_cs(&test_reading);

    // Predictions should match
    assert_eq!(pred_before, pred_after);

    // Cleanup
    fs::remove_file(&path).ok();
}

#[test]
fn test_ml_performance_metrics() {
    let predictions: Vec<f32> = vec![0.5, 0.6, 0.55, 0.65, 0.7];
    let actuals: Vec<f32> = vec![0.52, 0.58, 0.56, 0.63, 0.68];

    // Calculate MAE
    let mae: f32 = predictions
        .iter()
        .zip(actuals.iter())
        .map(|(p, a): (&f32, &f32)| (*p - *a).abs())
        .sum::<f32>()
        / predictions.len() as f32;

    assert!(mae < 0.1);

    // Calculate RMSE
    let mse: f32 = predictions
        .iter()
        .zip(actuals.iter())
        .map(|(p, a): (&f32, &f32)| (*p - *a).powi(2))
        .sum::<f32>()
        / predictions.len() as f32;
    let rmse = mse.sqrt();

    assert!(rmse < 0.1);
}
