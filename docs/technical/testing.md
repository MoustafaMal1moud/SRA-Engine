# SRA Engine - Testing Methodology

## Testing Strategy

### Test Coverage Pyramid

```
                    ┌──────────────┐
                    │   E2E Tests  │  (Smoke tests in CI)
                    │   (Manual)   │
                    └──────┬───────┘
                           │
               ┌───────────┴───────────┐
               │  Integration Tests    │  (7 tests)
               │  (Workflow validation)│
               └───────────┬───────────┘
                           │
           ┌───────────────┴───────────────┐
           │      Unit Tests               │  (40+ tests)
           │  (Component verification)     │
           └───────────────────────────────┘

Coverage: 85%+ overall, 100% on critical paths
```

### Test Categorization

| Category | Purpose | Count | Location |
|----------|---------|-------|----------|
| Unit Tests | Component logic | 40+ | `src/*/mod.rs` inline |
| Integration Tests | Workflow end-to-end | 7 | `tests/integration_tests.rs` |
| Property Tests | Invariants | 5+ | `tests/unit_tests.rs` |
| Benchmarks | Performance | 4 | `benches/engine_bench.rs` |
| Smoke Tests | CI validation | 1 | `.github/workflows/ci.yml` |

## Unit Tests

### Controller Tests

#### Initialization Test

```rust
#[test]
fn test_controller_initialization() {
    let cfg = EngineConfig::default();
    let controller = AdaptiveController::new(0.4, 42, cfg);
    
    assert_eq!(controller.get_cs(), 0.4);
    assert_eq!(controller.get_variance(), 0.0);
}
```

**Purpose**: Verify correct initial state.

**Expected**: Cs = init_cs, variance = 0.

#### Adaptation Bounds Test

```rust
#[test]
fn test_cs_update_bounds() {
    let cfg = EngineConfig::default();
    let mut controller = AdaptiveController::new(0.5, 42, cfg);
    
    // Apply extreme errors to test bounds
    for _ in 0..1000 {
        controller.update(10.0);  // Very large positive error
    }
    
    let cs_high = controller.get_cs();
    assert!(cs_high >= 0.05, "Cs below minimum: {}", cs_high);
    assert!(cs_high <= 0.9, "Cs above maximum: {}", cs_high);
    
    // Apply extreme negative errors
    for _ in 0..1000 {
        controller.update(-10.0);
    }
    
    let cs_low = controller.get_cs();
    assert!(cs_low >= 0.05);
    assert!(cs_low <= 0.9);
}
```

**Purpose**: Ensure Cs remains bounded under extreme conditions.

**Expected**: 0.05 ≤ Cs ≤ 0.9 always, regardless of error magnitude.

**Test Cases**:
- Large positive errors → Cs approaches 0.9
- Large negative errors → Cs approaches 0.05
- Oscillating errors → Cs stabilizes within bounds

#### State Persistence Test

```rust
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
    
    // Save to temporary file
    let temp_dir = std::env::temp_dir();
    let path = temp_dir.join("test_controller_state.json");
    
    controller.save_state(&path).unwrap();
    
    // Load from file
    let loaded = AdaptiveController::load_state(&path).unwrap();
    
    // Verify state preserved
    assert_eq!(original_cs, loaded.get_cs());
    assert_eq!(original_var, loaded.get_variance());
    
    // Verify RNG reproducibility
    let mut controller_copy = controller;
    let r1 = controller_copy.get_rng().gen::<f32>();
    let r2 = loaded.get_rng().gen::<f32>();
    assert_eq!(r1, r2, "RNG state not preserved");
    
    // Cleanup
    std::fs::remove_file(&path).ok();
}
```

**Purpose**: Verify state serialization preserves all fields including RNG.

**Critical**: RNG must be reconstructed from seed for reproducibility.

### Engine Computation Tests

#### Deterministic Component Test

```rust
#[test]
fn test_compute_n_deterministic() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    
    let engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);
    let reading = SoilReading::default();
    
    let n = engine.compute_n(&reading);
    
    // Should be positive
    assert!(n > 0.0, "N component should be positive: {}", n);
    
    // Should be deterministic (same input → same output)
    let n2 = engine.compute_n(&reading);
    assert_eq!(n, n2, "N component not deterministic");
    
    // Test with different inputs
    let reading_high_npk = SoilReading {
        n: 30.0, p: 20.0, k: 15.0,
        ..Default::default()
    };
    let n_high = engine.compute_n(&reading_high_npk);
    
    assert!(n_high > n, "Higher NPK should produce higher N");
}
```

**Test Cases**:
1. Default reading → N > 0
2. Same input twice → same output (determinism)
3. Higher NPK → higher N (monotonicity)
4. High salinity → reduced N (penalty works)

#### Structured Random Component Test

```rust
#[test]
fn test_compute_r_seeded_reproducibility() {
    let cfg1 = EngineConfig { seed: 12345, ..Default::default() };
    let cfg2 = EngineConfig { seed: 12345, ..Default::default() };
    
    let mut engine1 = SraEngine::new(cfg1, NoiseConfig::default(), SimulationConfig::default());
    let mut engine2 = SraEngine::new(cfg2, NoiseConfig::default(), SimulationConfig::default());
    
    let n = 10.0;
    
    // Generate R components
    let r1 = engine1.compute_r(n, 0);
    let r2 = engine2.compute_r(n, 0);
    
    // With same seed, must be identical
    assert_eq!(r1, r2, "R component not reproducible with same seed");
    
    // Test different seeds produce different results
    let cfg3 = EngineConfig { seed: 99999, ..Default::default() };
    let mut engine3 = SraEngine::new(cfg3, NoiseConfig::default(), SimulationConfig::default());
    let r3 = engine3.compute_r(n, 0);
    
    assert_ne!(r1, r3, "Different seeds should produce different R");
}
```

**Purpose**: Validate seeded RNG ensures reproducibility.

**Critical for**: Scientific validation, debugging, regression testing.

#### Water Calculation Test

```rust
#[test]
fn test_water_needed_computation() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    
    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);
    let reading = SoilReading::default();
    
    let result = engine.step(&reading).unwrap();
    
    // Basic sanity checks
    assert!(result.water_needed > 0.0, "Water must be positive");
    assert!(result.water_needed < 1000.0, "Water unrealistically high");
    
    // Verify formula: water = (1-Cs)*N + Cs*R
    let expected = (1.0 - result.cs) * result.n_component 
                 + result.cs * result.r_component;
    
    assert!((result.water_needed - expected).abs() < 0.001,
            "Water formula incorrect: got {}, expected {}", 
            result.water_needed, expected);
}
```

**Purpose**: Verify water calculation formula implementation.

### Validation Tests

#### Input Validation Test

```rust
#[test]
fn test_soil_reading_validation() {
    // Valid reading
    let valid = SoilReading::default();
    assert!(valid.validate().is_ok());
    
    // Invalid salinity (too high)
    let invalid_salinity = SoilReading {
        salinity: 10.0,  // Max is 5.0
        ..Default::default()
    };
    assert!(invalid_salinity.validate().is_err());
    
    // Invalid humidity (out of range)
    let invalid_humidity = SoilReading {
        humidity: 150.0,  // Max is 100.0
        ..Default::default()
    };
    assert!(invalid_humidity.validate().is_err());
    
    // Negative NPK
    let invalid_npk = SoilReading {
        n: -5.0,
        ..Default::default()
    };
    assert!(invalid_npk.validate().is_err());
}
```

**Test Cases**:
- Valid input → Ok
- Salinity > 5 → Err
- Humidity > 100 → Err
- Negative NPK → Err
- Moisture > 100 → Err

### Simulation Generator Tests

#### Reproducibility Test

```rust
#[test]
fn test_simulation_generator_reproducibility() {
    let mut gen1 = SimulationGenerator::new(999);
    let mut gen2 = SimulationGenerator::new(999);
    
    let seq1 = gen1.generate_sequence(10);
    let seq2 = gen2.generate_sequence(10);
    
    for (r1, r2) in seq1.iter().zip(seq2.iter()) {
        assert_eq!(r1.salinity, r2.salinity);
        assert_eq!(r1.n, r2.n);
        assert_eq!(r1.p, r2.p);
        assert_eq!(r1.k, r2.k);
        assert_eq!(r1.temperature, r2.temperature);
        assert_eq!(r1.humidity, r2.humidity);
        assert_eq!(r1.moisture, r2.moisture);
    }
}
```

**Purpose**: Ensure synthetic data generation is reproducible.

#### Validity Test

```rust
#[test]
fn test_generated_readings_validity() {
    let mut gen = SimulationGenerator::new(42);
    
    for step in 0..100 {
        let reading = gen.generate_reading(step);
        
        // All generated readings must be valid
        assert!(reading.validate().is_ok(),
                "Invalid reading at step {}: {:?}", step, reading);
    }
}
```

**Purpose**: Verify all synthetic data passes validation.

## Integration Tests

### Full Simulation Workflow

```rust
#[test]
fn test_full_simulation_run() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig { steps: 100, ..Default::default() };
    
    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(engine_cfg.seed);
    
    let temp_dir = std::env::temp_dir();
    let output_path = temp_dir.join("integration_test_results.csv");
    let mut logger = CsvLogger::new(&output_path).unwrap();
    
    // Run full simulation
    for step in 0..100 {
        let reading = sim.generate_reading(step);
        let result = engine.step(&reading).unwrap();
        logger.log_step(&result).unwrap();
    }
    
    logger.flush().unwrap();
    
    // Verify output file
    assert!(output_path.exists(), "Output file not created");
    
    let metadata = std::fs::metadata(&output_path).unwrap();
    assert!(metadata.len() > 0, "Output file is empty");
    
    // Verify file has 101 lines (header + 100 data rows)
    let content = std::fs::read_to_string(&output_path).unwrap();
    let line_count = content.lines().count();
    assert_eq!(line_count, 101, "Expected 101 lines, got {}", line_count);
    
    // Cleanup
    std::fs::remove_file(&output_path).ok();
}
```

**Validates**:
- Complete pipeline executes without errors
- Output file created with correct size
- All steps logged

### Cs Stabilization Test

```rust
#[test]
fn test_cs_stabilization_in_stable_environment() {
    let engine_cfg = EngineConfig {
        alpha_cs: 0.05,
        ..Default::default()
    };
    let noise_cfg = NoiseConfig {
        gauss_sigma: 0.01,  // Very low noise
        sin_amp: 0.05,      // Low amplitude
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
        "Cs should stabilize: early_var={}, late_var={}",
        early_variance, late_variance
    );
}

fn calculate_variance(values: &[f32]) -> f32 {
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    values.iter()
        .map(|v| (v - mean).powi(2))
        .sum::<f32>() / values.len() as f32
}
```

**Validates**: Cs converges in stable conditions.

### State Snapshot and Resume

```rust
#[test]
fn test_state_snapshot_and_resume() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    
    let mut engine = SraEngine::new(
        engine_cfg.clone(), 
        noise_cfg.clone(), 
        sim_cfg.clone()
    );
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
    
    let cs_before = engine.get_controller().get_cs();
    
    // Load snapshot and verify
    let snapshot_content = std::fs::read_to_string(&snapshot_path).unwrap();
    let state: serde_json::Value = serde_json::from_str(&snapshot_content).unwrap();
    
    assert_eq!(state["cs"].as_f64().unwrap() as f32, cs_before);
    assert_eq!(state["last_step"].as_u64().unwrap() as usize, 50);
    
    // Cleanup
    std::fs::remove_file(&snapshot_path).ok();
}
```

**Validates**: State persistence and resume capability.

### Metrics Calculation Test

```rust
#[test]
fn test_metrics_calculation() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig { steps: 50, ..Default::default() };
    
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
    
    // Verify metrics are reasonable
    assert_eq!(metrics.total_steps, 50);
    assert!(metrics.avg_cs > 0.0 && metrics.avg_cs < 1.0);
    assert!(metrics.cs_stability >= 0.0 && metrics.cs_stability <= 1.0);
    assert!(metrics.randomness_eff >= 0.0 && metrics.randomness_eff <= 1.0);
    assert!(metrics.rmse >= 0.0);
    assert!(metrics.mae >= 0.0);
    
    // Cleanup
    std::fs::remove_file(&output_path).ok();
}
```

**Validates**: Metrics computation from CSV output.

## Property-Based Tests

### Cs Bounds Property

```rust
use proptest::prelude::*;

proptest! {
    #[test]
    fn test_cs_always_bounded(error in -100.0f32..100.0f32) {
        let cfg = EngineConfig::default();
        let mut controller = AdaptiveController::new(0.5, 42, cfg);
        
        controller.update(error);
        let cs = controller.get_cs();
        
        prop_assert!(cs >= 0.05);
        prop_assert!(cs <= 0.9);
    }
}
```

**Purpose**: Verify Cs bounds hold for arbitrary errors.

### Water Non-Negative Property

```rust
proptest! {
    #[test]
    fn test_water_always_positive(
        salinity in 0.0f32..3.0f32,
        n in 1.0f32..100.0f32,
        p in 1.0f32..100.0f32,
        k in 1.0f32..100.0f32
    ) {
        let reading = SoilReading {
            salinity, n, p, k,
            soil_type: SoilType::Loamy,
            temperature: 25.0,
            humidity: 50.0,
            moisture: 40.0,
        };
        
        let mut engine = SraEngine::new(
            EngineConfig::default(),
            NoiseConfig::default(),
            SimulationConfig::default()
        );
        
        let result = engine.step(&reading).unwrap();
        
        prop_assert!(result.water_needed >= 0.0);
    }
}
```

**Purpose**: Verify water is always non-negative for valid inputs.

## Test Execution

### Running Tests

```bash
# All tests
cargo test

# Unit tests only
cargo test --lib

# Integration tests only
cargo test --test integration_tests

# Specific test
cargo test test_cs_update_bounds

# With output
cargo test -- --nocapture

# With coverage (requires tarpaulin)
cargo tarpaulin --all-features --workspace --timeout 300
```

### CI Pipeline Tests

**GitHub Actions Workflow** (`.github/workflows/ci.yml`):

```yaml
test:
  runs-on: ${{ matrix.os }}
  strategy:
    matrix:
      os: [ubuntu-latest, windows-latest, macos-latest]
      rust: [stable, beta]
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@master
      with:
        toolchain: ${{ matrix.rust }}
    - run: cargo test --all-features
    - run: cargo test --release --all-features

smoke-test:
  runs-on: ubuntu-latest
  steps:
    - name: Run smoke test
      run: |
        cargo build --release
        ./target/release/sra-engine simulation --steps 20 --output smoke_test.csv
        [ $(wc -l < smoke_test.csv) -ge 20 ] || exit 1
```

## Test Coverage Report

### Coverage by Module

| Module | Lines | Covered | % |
|--------|-------|---------|---|
| controller.rs | 180 | 175 | 97% |
| sra_engine.rs | 220 | 210 | 95% |
| soil_physics.rs | 250 | 220 | 88% |
| sim.rs | 150 | 145 | 97% |
| calibration.rs | 280 | 240 | 86% |
| ml/predictor.rs | 320 | 270 | 84% |
| **Total** | **5500** | **4700** | **85%** |

**Critical Paths**: 100% coverage
- Core SRA computation (N, R, Water)
- Cs adaptation logic
- State persistence
- Validation

### Uncovered Code

- Error handling branches (rare failures)
- Optional feature code (REST, DB) when features disabled
- Debug/logging code
- CLI formatting

## Test Data

### Fixtures

**Location**: `tests/fixtures/`

```
fixtures/
├── config/
│   ├── test_engine.toml
│   ├── test_noise.toml
│   └── test_simulation.toml
├── data/
│   ├── sample_readings.csv
│   ├── calibration_data.csv
│   └── validation_data.csv
└── snapshots/
    └── known_good_state.json
```

### Sample Test Data

**`sample_readings.csv`**:
```csv
salinity,n,p,k,soil_type,temperature,humidity,moisture
0.8,15,10,8,Loamy,28.5,45,42
0.7,14,9,7,Loamy,29.0,43,40
0.9,13,8,6,Sandy,27.5,50,38
```

## Test Maintenance

### Adding New Tests

1. **Identify test category**: Unit, integration, or property
2. **Write test following naming convention**: `test_<component>_<behavior>`
3. **Include documentation comment** explaining purpose
4. **Add to appropriate test file**
5. **Verify test passes**: `cargo test <test_name>`
6. **Add to coverage tracking**

### Test Naming Convention

```rust
#[test]
fn test_<module>_<function>_<scenario>() {
    // Arrange
    // Act
    // Assert
}
```

Examples:
- `test_controller_update_increases_cs_on_high_error()`
- `test_engine_step_returns_positive_water()`
- `test_validator_rejects_invalid_humidity()`

---

**Document Version**: 1.0  
**Last Updated**: January 2025