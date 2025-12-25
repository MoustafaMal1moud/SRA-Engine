use ::sra_engine::*;

#[test]
fn test_deterministic_compute_n() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();

    let engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);
    let reading = SoilReading::default();

    let n = engine.compute_n(&reading);

    // N should be positive and deterministic
    assert!(n > 0.0);

    // Same input should give same output
    let n2 = engine.compute_n(&reading);
    assert_eq!(n, n2);
}

#[test]
fn test_compute_r_seeded_reproducibility() {
    let engine_cfg = EngineConfig {
        seed: 12345,
        ..Default::default()
    };
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();

    let mut engine1 = SraEngine::new(engine_cfg.clone(), noise_cfg.clone(), sim_cfg.clone());
    let mut engine2 = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);

    let n = 10.0;
    let r1 = engine1.compute_r(n, 0);
    let r2 = engine2.compute_r(n, 0);

    // With same seed, R should be identical
    assert_eq!(r1, r2);
}

#[test]
fn test_cs_update_bounded() {
    let cfg = EngineConfig::default();
    let mut controller = AdaptiveController::new(0.5, 42, cfg);

    // Apply large errors to try to push Cs out of bounds
    for _ in 0..1000 {
        controller.update(10.0);
    }

    let cs = controller.get_cs();
    assert!(cs >= 0.05);
    assert!(cs <= 0.9);
}

#[test]
fn test_cs_adaptation_to_error() {
    let cfg = EngineConfig {
        alpha_cs: 0.1,
        beta_error: 1.0,
        gamma_var: 0.0,
        delta: 0.0,
        ..Default::default()
    };
    let mut controller = AdaptiveController::new(0.4, 42, cfg);

    let initial_cs = controller.get_cs();

    // Positive error should increase Cs (more exploration needed)
    for _ in 0..10 {
        controller.update(0.1);
    }

    let new_cs = controller.get_cs();
    assert!(
        new_cs > initial_cs,
        "Cs should increase with positive error"
    );
}

#[test]
fn test_soil_reading_validation() {
    let valid = SoilReading::default();
    assert!(valid.validate().is_ok());

    let invalid_salinity = SoilReading {
        salinity: 10.0,
        ..Default::default()
    };
    assert!(invalid_salinity.validate().is_err());

    let invalid_humidity = SoilReading {
        humidity: 150.0,
        ..Default::default()
    };
    assert!(invalid_humidity.validate().is_err());
}

#[test]
fn test_state_persistence() {
    let cfg = EngineConfig::default();
    let mut controller = AdaptiveController::new(0.4, 42, cfg);

    // Evolve state
    controller.update(0.1);
    controller.update(0.05);
    controller.update(-0.02);

    let original_cs = controller.get_cs();
    let original_var = controller.get_variance();

    // Save and load - use temp_dir for cross-platform compatibility
    let temp_dir = std::env::temp_dir();
    let path = temp_dir.join("test_controller_state.json");
    controller.save_state(&path).unwrap();
    let loaded = AdaptiveController::load_state(&path).unwrap();

    assert_eq!(original_cs, loaded.get_cs());
    assert_eq!(original_var, loaded.get_variance());

    std::fs::remove_file(&path).ok();
}

#[test]
fn test_simulation_generator_reproducibility() {
    let mut gen1 = SimulationGenerator::new(999);
    let mut gen2 = SimulationGenerator::new(999);

    let seq1 = gen1.generate_sequence(10);
    let seq2 = gen2.generate_sequence(10);

    for (r1, r2) in seq1.iter().zip(seq2.iter()) {
        assert_eq!(r1.salinity, r2.salinity);
        assert_eq!(r1.n, r2.n);
        assert_eq!(r1.moisture, r2.moisture);
    }
}

#[test]
fn test_water_needed_computation() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();

    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);
    let reading = SoilReading::default();

    let result = engine.step(&reading).unwrap();

    // Water needed should be positive
    assert!(result.water_needed > 0.0);

    // Should be a reasonable value (not extreme)
    assert!(result.water_needed < 1000.0);
}

#[test]
fn test_soil_type_retention_factors() {
    use SoilType::*;

    assert_eq!(Sandy.retention_factor(), 0.7);
    assert_eq!(Loamy.retention_factor(), 1.0);
    assert_eq!(Clay.retention_factor(), 1.3);
    assert_eq!(Silty.retention_factor(), 0.9);
    assert_eq!(Peaty.retention_factor(), 1.5);
    assert_eq!(Chalky.retention_factor(), 0.8);
}

#[test]
fn test_target_moisture_adaptation() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig {
        base_target_moisture: 0.5,
        ..Default::default()
    };

    let engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);

    // Low humidity should decrease target (drier air means soil loses moisture faster)
    let target_low_humidity = engine.compute_target_moisture(20.0);

    // High humidity should increase target (humid air means less evaporation)
    let target_high_humidity = engine.compute_target_moisture(80.0);

    // With the formula: base * (1 + 0.05 * (humidity - 50)/50)
    // Higher humidity -> higher multiplier -> higher target
    assert!(target_high_humidity > target_low_humidity);
}
