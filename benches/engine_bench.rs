use ::sra_engine::*;
use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};

// ============================================================================
// Core Engine Benchmarks
// ============================================================================

fn benchmark_compute_n(c: &mut Criterion) {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();

    let engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);
    let reading = SoilReading::default();

    c.bench_function("compute_n", |b| {
        b.iter(|| engine.compute_n(black_box(&reading)));
    });
}

fn benchmark_compute_n_varying_soil_types(c: &mut Criterion) {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();

    let engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);

    let mut group = c.benchmark_group("compute_n_soil_types");
    for soil_type in [
        SoilType::Sandy,
        SoilType::Loamy,
        SoilType::Clay,
        SoilType::Silty,
        SoilType::Peaty,
        SoilType::Chalky,
    ] {
        let reading = SoilReading {
            soil_type,
            ..Default::default()
        };

        group.bench_with_input(
            BenchmarkId::from_parameter(format!("{:?}", soil_type)),
            &reading,
            |b, reading| {
                b.iter(|| engine.compute_n(black_box(reading)));
            },
        );
    }
    group.finish();
}

fn benchmark_compute_r(c: &mut Criterion) {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();

    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);

    c.bench_function("compute_r", |b| {
        b.iter(|| engine.compute_r(black_box(10.0), black_box(0)));
    });
}

fn benchmark_compute_r_varying_noise(c: &mut Criterion) {
    let engine_cfg = EngineConfig::default();
    let sim_cfg = SimulationConfig::default();

    let mut group = c.benchmark_group("compute_r_noise_levels");

    for &sigma in &[0.01, 0.1, 0.5, 1.0, 2.0] {
        let noise_cfg = NoiseConfig {
            gauss_sigma: sigma,
            ..Default::default()
        };
        let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg.clone());

        group.bench_with_input(BenchmarkId::from_parameter(sigma), &sigma, |b, _| {
            b.iter(|| engine.compute_r(black_box(10.0), black_box(0)));
        });
    }
    group.finish();
}

fn benchmark_full_step(c: &mut Criterion) {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();

    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);
    let reading = SoilReading::default();

    c.bench_function("full_step", |b| {
        b.iter(|| engine.step(black_box(&reading)).unwrap());
    });
}

fn benchmark_step_sequence(c: &mut Criterion) {
    let mut group = c.benchmark_group("step_sequence");

    for &steps in &[10, 50, 100, 500, 1000] {
        group.throughput(Throughput::Elements(steps));
        group.bench_with_input(BenchmarkId::from_parameter(steps), &steps, |b, &steps| {
            b.iter(|| {
                let engine_cfg = EngineConfig::default();
                let noise_cfg = NoiseConfig::default();
                let sim_cfg = SimulationConfig::default();
                let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
                let mut sim = SimulationGenerator::new(engine_cfg.seed);

                for i in 0..steps {
                    let reading = sim.generate_reading(i as usize);
                    black_box(engine.step(&reading).unwrap());
                }
            });
        });
    }
    group.finish();
}

// ============================================================================
// Controller Benchmarks
// ============================================================================

fn benchmark_cs_update(c: &mut Criterion) {
    let cfg = EngineConfig::default();
    let mut controller = AdaptiveController::new(0.4, 42, cfg);

    c.bench_function("cs_update", |b| {
        b.iter(|| controller.update(black_box(0.05)));
    });
}

fn benchmark_cs_update_large_errors(c: &mut Criterion) {
    let cfg = EngineConfig::default();
    let mut controller = AdaptiveController::new(0.4, 42, cfg);

    c.bench_function("cs_update_large_errors", |b| {
        b.iter(|| controller.update(black_box(5.0)));
    });
}

fn benchmark_cs_evolution(c: &mut Criterion) {
    let mut group = c.benchmark_group("cs_evolution");

    for &alpha in &[0.01, 0.05, 0.1, 0.2] {
        let cfg = EngineConfig {
            alpha_cs: alpha,
            ..Default::default()
        };

        group.bench_with_input(BenchmarkId::from_parameter(alpha), &alpha, |b, _| {
            b.iter(|| {
                let mut controller = AdaptiveController::new(0.4, 42, cfg.clone());
                for i in 0..100 {
                    controller.update(black_box((i as f32 * 0.01).sin()));
                }
                black_box(controller.get_cs());
            });
        });
    }
    group.finish();
}

// ============================================================================
// Simulation Benchmarks
// ============================================================================

fn benchmark_simulation_generation(c: &mut Criterion) {
    let mut sim = SimulationGenerator::new(42);

    c.bench_function("generate_single_reading", |b| {
        b.iter(|| sim.generate_reading(black_box(0)));
    });
}

fn benchmark_simulation_sequence(c: &mut Criterion) {
    let mut group = c.benchmark_group("simulation_sequence");

    for &count in &[10, 100, 1000, 10000] {
        group.throughput(Throughput::Elements(count));
        group.bench_with_input(BenchmarkId::from_parameter(count), &count, |b, &count| {
            b.iter(|| {
                let mut sim = SimulationGenerator::new(42);
                black_box(sim.generate_sequence(count as usize));
            });
        });
    }
    group.finish();
}

// ============================================================================
// Soil Physics Benchmarks
// ============================================================================

fn benchmark_soil_physics(c: &mut Criterion) {
    let model = SoilPhysicsModel::new(SoilType::Loamy);
    let current_moisture = 40.0;

    c.bench_function("predict_moisture", |b| {
        b.iter(|| {
            model.predict_moisture(
                black_box(current_moisture),
                black_box(100.0),
                black_box(25.0),
                black_box(50.0),
                black_box(24.0),
            )
        });
    });

    c.bench_function("available_water", |b| {
        b.iter(|| model.available_water(black_box(current_moisture)));
    });

    c.bench_function("water_stress", |b| {
        b.iter(|| model.water_stress(black_box(current_moisture)));
    });
}

// ============================================================================
// Batch Processing Benchmarks
// ============================================================================

fn benchmark_batch_processing(c: &mut Criterion) {
    let mut group = c.benchmark_group("batch_processing");

    for &batch_size in &[10, 50, 100, 500, 1000] {
        let engine_cfg = EngineConfig::default();
        let noise_cfg = NoiseConfig::default();
        let sim_cfg = SimulationConfig::default();
        let mut sim = SimulationGenerator::new(42);

        let readings: Vec<SoilReading> = (0..batch_size).map(|i| sim.generate_reading(i)).collect();

        group.throughput(Throughput::Elements(batch_size as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(batch_size),
            &readings,
            |b, readings| {
                b.iter(|| {
                    let mut engine =
                        SraEngine::new(engine_cfg.clone(), noise_cfg.clone(), sim_cfg.clone());
                    for reading in readings {
                        black_box(engine.step(reading).unwrap());
                    }
                });
            },
        );
    }
    group.finish();
}

// ============================================================================
// Metrics Benchmarks
// ============================================================================

fn benchmark_metrics_calculation(c: &mut Criterion) {
    // Create test data
    let temp_dir = std::env::temp_dir();
    let path = temp_dir.join("bench_metrics.csv");

    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(engine_cfg.seed);
    let mut logger = CsvLogger::new(&path).unwrap();

    for i in 0..1000 {
        let reading = sim.generate_reading(i);
        let result = engine.step(&reading).unwrap();
        logger.log_step(&result).unwrap();
    }
    logger.flush().unwrap();

    c.bench_function("metrics_calculation_1000_steps", |b| {
        b.iter(|| {
            let calculator = MetricsCalculator::from_csv(black_box(&path)).unwrap();
            black_box(calculator.calculate());
        });
    });

    std::fs::remove_file(&path).ok();
}

// ============================================================================
// Memory and Scaling Benchmarks
// ============================================================================

fn benchmark_memory_scaling(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_scaling");

    for &size in &[100, 500, 1000, 5000, 10000] {
        group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
            b.iter(|| {
                let engine_cfg = EngineConfig::default();
                let noise_cfg = NoiseConfig::default();
                let sim_cfg = SimulationConfig::default();
                let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
                let mut sim = SimulationGenerator::new(engine_cfg.seed);

                let mut results = Vec::with_capacity(size);
                for i in 0..size {
                    let reading = sim.generate_reading(i);
                    results.push(engine.step(&reading).unwrap());
                }
                black_box(results);
            });
        });
    }
    group.finish();
}

// ============================================================================
// Validation Benchmarks
// ============================================================================

fn benchmark_soil_reading_validation(c: &mut Criterion) {
    let reading = SoilReading::default();

    c.bench_function("validate_soil_reading", |b| {
        b.iter(|| black_box(&reading).validate());
    });
}

fn benchmark_validation_batch(c: &mut Criterion) {
    let mut sim = SimulationGenerator::new(42);
    let readings: Vec<SoilReading> = (0..100).map(|i| sim.generate_reading(i)).collect();

    c.bench_function("validate_100_readings", |b| {
        b.iter(|| {
            for reading in &readings {
                black_box(reading.validate()).ok();
            }
        });
    });
}

// ============================================================================
// Serialization Benchmarks
// ============================================================================

fn benchmark_serialization(c: &mut Criterion) {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);
    let reading = SoilReading::default();
    let result = engine.step(&reading).unwrap();

    c.bench_function("serialize_step_result", |b| {
        b.iter(|| serde_json::to_string(black_box(&result)).unwrap());
    });
}

fn benchmark_config_serialization(c: &mut Criterion) {
    let cfg = EngineConfig::default();

    c.bench_function("serialize_engine_config", |b| {
        b.iter(|| serde_json::to_string(black_box(&cfg)).unwrap());
    });

    let json = serde_json::to_string(&cfg).unwrap();
    c.bench_function("deserialize_engine_config", |b| {
        b.iter(|| serde_json::from_str::<EngineConfig>(black_box(&json)).unwrap());
    });
}

// ============================================================================
// State Management Benchmarks
// ============================================================================

fn benchmark_state_save_load(c: &mut Criterion) {
    let temp_dir = std::env::temp_dir();
    let path = temp_dir.join("bench_state.json");

    let cfg = EngineConfig::default();
    let mut controller = AdaptiveController::new(0.4, 42, cfg.clone());

    for i in 0..100 {
        controller.update((i as f32 * 0.01).sin());
    }

    c.bench_function("save_controller_state", |b| {
        b.iter(|| {
            controller.save_state(black_box(&path)).unwrap();
        });
    });

    c.bench_function("load_controller_state", |b| {
        b.iter(|| {
            black_box(AdaptiveController::load_state(&path).unwrap());
        });
    });

    std::fs::remove_file(&path).ok();
}

// ============================================================================
// Configuration
// ============================================================================

criterion_group!(
    core_benches,
    benchmark_compute_n,
    benchmark_compute_n_varying_soil_types,
    benchmark_compute_r,
    benchmark_compute_r_varying_noise,
    benchmark_full_step,
    benchmark_step_sequence,
);

criterion_group!(
    controller_benches,
    benchmark_cs_update,
    benchmark_cs_update_large_errors,
    benchmark_cs_evolution,
);

criterion_group!(
    simulation_benches,
    benchmark_simulation_generation,
    benchmark_simulation_sequence,
);

criterion_group!(physics_benches, benchmark_soil_physics,);

criterion_group!(batch_benches, benchmark_batch_processing,);

criterion_group!(metrics_benches, benchmark_metrics_calculation,);

criterion_group!(scaling_benches, benchmark_memory_scaling,);

criterion_group!(
    validation_benches,
    benchmark_soil_reading_validation,
    benchmark_validation_batch,
);

criterion_group!(
    serialization_benches,
    benchmark_serialization,
    benchmark_config_serialization,
);

criterion_group!(state_benches, benchmark_state_save_load,);

criterion_main!(
    core_benches,
    controller_benches,
    simulation_benches,
    physics_benches,
    batch_benches,
    metrics_benches,
    scaling_benches,
    validation_benches,
    serialization_benches,
    state_benches,
);
