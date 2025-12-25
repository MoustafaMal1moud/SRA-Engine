use ::sra_engine::*;
use std::fs;

#[test]
fn test_full_simulation_run() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig {
        steps: 100,
        ..Default::default()
    };

    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(engine_cfg.seed);

    let temp_dir = std::env::temp_dir();
    let output_path = temp_dir.join("integration_test_results.csv");
    let mut logger = CsvLogger::new(&output_path).unwrap();

    for step in 0..100 {
        let reading = sim.generate_reading(step);
        let result = engine.step(&reading).unwrap();
        logger.log_step(&result).unwrap();
    }

    logger.flush().unwrap();

    // Verify file exists and has content
    assert!(output_path.exists());
    let metadata = fs::metadata(&output_path).unwrap();
    assert!(metadata.len() > 0);

    // Clean up
    fs::remove_file(&output_path).ok();
}

#[test]
fn test_cs_stabilization_in_stable_environment() {
    let engine_cfg = EngineConfig {
        alpha_cs: 0.05,
        ..Default::default()
    };
    let noise_cfg = NoiseConfig {
        gauss_sigma: 0.01, // Very low noise
        sin_amp: 0.05,
        ..Default::default()
    };
    let sim_cfg = SimulationConfig::default();

    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(engine_cfg.seed);

    let mut cs_values = Vec::new();

    for step in 0..200 {
        let reading = sim.generate_reading(step);
        let result = engine.step(&reading).unwrap();
        cs_values.push(result.cs);
    }

    // In stable environment, Cs should stabilize
    let early_variance = calculate_variance(&cs_values[0..50]);
    let late_variance = calculate_variance(&cs_values[150..200]);

    assert!(
        late_variance < early_variance * 2.0,
        "Cs should stabilize over time in stable environment"
    );
}

#[test]
fn test_randomness_efficiency_balance() {
    let engine_cfg = EngineConfig {
        init_cs: 0.5, // Balanced initial state
        ..Default::default()
    };
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig {
        steps: 100,
        ..Default::default()
    };

    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(engine_cfg.seed);

    let mut r_contributions = Vec::new();
    let mut n_contributions = Vec::new();

    for step in 0..100 {
        let reading = sim.generate_reading(step);
        let result = engine.step(&reading).unwrap();
        r_contributions.push(result.r_component.abs());
        n_contributions.push(result.n_component.abs());
    }

    let avg_r: f32 = r_contributions.iter().sum::<f32>() / r_contributions.len() as f32;
    let avg_n: f32 = n_contributions.iter().sum::<f32>() / n_contributions.len() as f32;

    let randomness_eff = avg_r / (avg_r + avg_n);

    // Should be somewhat balanced (not extreme)
    assert!(
        randomness_eff > 0.2 && randomness_eff < 0.8,
        "Randomness efficiency should be balanced: {}",
        randomness_eff
    );
}

#[test]
fn test_energy_efficiency_bounds() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig {
        steps: 100,
        ..Default::default()
    };

    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(engine_cfg.seed);

    let mut efficiencies = Vec::new();

    for step in 0..100 {
        let reading = sim.generate_reading(step);
        let result = engine.step(&reading).unwrap();

        if result.n_component != 0.0 {
            let efficiency = result.water_needed / result.n_component;
            efficiencies.push(efficiency);
        }
    }

    let avg_efficiency: f32 = efficiencies.iter().sum::<f32>() / efficiencies.len() as f32;

    // Energy efficiency should be within reasonable bounds
    assert!(
        avg_efficiency > 0.5 && avg_efficiency < 2.0,
        "Energy efficiency out of expected range: {}",
        avg_efficiency
    );
}

#[test]
fn test_state_snapshot_and_resume() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();

    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg.clone(), sim_cfg.clone());
    let mut sim = SimulationGenerator::new(engine_cfg.seed);

    // Run for 50 steps
    for step in 0..50 {
        let reading = sim.generate_reading(step);
        engine.step(&reading).unwrap();
    }

    // Save snapshot
    let temp_dir = std::env::temp_dir();
    let snapshot_path = temp_dir.join("test_snapshot.json");
    engine.save_snapshot(&snapshot_path).unwrap();

    // Get current Cs
    let cs_before = engine.get_controller().get_cs();

    // Load snapshot (simulating resume)
    let snapshot_content = fs::read_to_string(&snapshot_path).unwrap();
    let state: serde_json::Value = serde_json::from_str(&snapshot_content).unwrap();

    assert_eq!(state["cs"].as_f64().unwrap() as f32, cs_before);
    assert_eq!(state["last_step"].as_u64().unwrap() as usize, 50);

    // Clean up
    fs::remove_file(&snapshot_path).ok();
}

#[test]
fn test_metrics_calculation() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig {
        steps: 50,
        ..Default::default()
    };

    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(engine_cfg.seed);

    let temp_dir = std::env::temp_dir();
    let output_path = temp_dir.join("metrics_test.csv");
    let mut logger = CsvLogger::new(&output_path).unwrap();

    for step in 0..50 {
        let reading = sim.generate_reading(step);
        let result = engine.step(&reading).unwrap();
        logger.log_step(&result).unwrap();
    }

    logger.flush().unwrap();

    // Calculate metrics
    let calculator = MetricsCalculator::from_csv(&output_path).unwrap();
    let metrics = calculator.calculate();

    assert_eq!(metrics.total_steps, 50);
    assert!(metrics.avg_cs > 0.0 && metrics.avg_cs < 1.0);
    assert!(metrics.cs_stability >= 0.0 && metrics.cs_stability <= 1.0);
    assert!(metrics.randomness_eff >= 0.0 && metrics.randomness_eff <= 1.0);
    assert!(metrics.rmse >= 0.0);
    assert!(metrics.mae >= 0.0);

    // Clean up
    fs::remove_file(&output_path).ok();
}

fn calculate_variance(values: &[f32]) -> f32 {
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32
}
