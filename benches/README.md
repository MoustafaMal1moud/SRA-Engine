# SRA Engine Benchmarks

This directory contains comprehensive performance benchmarks for the SRA Engine project using the Criterion benchmarking framework.

## Overview

The benchmarks are organized into four main categories:

1. **Core Engine Benchmarks** (`engine_bench.rs`)
2. **Machine Learning Benchmarks** (`ml_bench.rs`)
3. **Advanced Features Benchmarks** (`advanced_bench.rs`)
4. **REST API Benchmarks** (`rest_api_bench.rs`)

## Running Benchmarks

### Run All Benchmarks
```bash
cargo bench
```

### Run Specific Benchmark Suite
```bash
# Core engine benchmarks
cargo bench --bench engine_bench

# ML benchmarks
cargo bench --bench ml_bench

# Advanced features benchmarks
cargo bench --bench advanced_bench

# REST API benchmarks (requires 'server' feature)
cargo bench --features server --bench rest_api_bench
```

### Run Specific Benchmark Function
```bash
cargo bench --bench engine_bench -- compute_n
```

### Generate Benchmark Reports
Criterion automatically generates HTML reports in `target/criterion/`. Open `target/criterion/report/index.html` in a browser to view detailed performance metrics and graphs.

## Benchmark Suites

### 1. Engine Benchmarks (`engine_bench.rs`)

Tests core SRA engine performance including:

- **Core Operations**
  - `compute_n`: Deterministic NPK-based water calculation
  - `compute_r`: Structured randomness generation
  - `full_step`: Complete engine iteration
  - `step_sequence`: Sequential processing (10-1000 steps)

- **Controller Benchmarks**
  - `cs_update`: Adaptive Cs parameter updates
  - `cs_evolution`: Long-term Cs adaptation with varying learning rates

- **Simulation Benchmarks**
  - `generate_single_reading`: Soil reading generation
  - `simulation_sequence`: Batch generation (10-10,000 readings)

- **Soil Physics**
  - `predict_moisture`: Moisture prediction with ET calculations
  - `available_water`: Plant-available water calculation
  - `water_stress`: Water stress index computation

- **Batch Processing**
  - Process 10-1000 readings in sequence

- **Metrics & Validation**
  - `metrics_calculation_1000_steps`: Aggregate metrics computation
  - `validate_soil_reading`: Input validation
  - `validate_100_readings`: Batch validation

- **Serialization**
  - JSON serialization/deserialization for StepResult and EngineConfig

- **State Management**
  - Controller state save/load operations

- **Memory Scaling**
  - Memory usage patterns for 100-10,000 step sequences

### 2. ML Benchmarks (`ml_bench.rs`)

Tests machine learning components:

- **ML Predictor**
  - `predictor_training`: Training with 10-500 samples
  - `predictor_single_prediction`: Single Cs prediction
  - `predictor_batch_prediction`: Batch prediction (10-500 readings)

- **Anomaly Detection**
  - `anomaly_detector_training`: Detector initialization with varying window sizes
  - `anomaly_detection_single`: Single reading anomaly detection
  - `anomaly_detection_batch`: Batch anomaly detection (10-500 readings)
  - `anomaly_detector_update`: Statistics update performance

- **Hyperparameter Tuning**
  - `hyperparameter_single_evaluation`: Single config evaluation
  - `hyperparameter_grid_search`: Grid search with 4-16 configurations

- **Feature Engineering**
  - `extract_features_from_reading`: Feature vector extraction
  - `normalize_features_batch`: Batch feature normalization

- **Model Evaluation**
  - `calculate_rmse_1000_samples`: Root Mean Square Error
  - `calculate_mae_1000_samples`: Mean Absolute Error
  - `calculate_r2_1000_samples`: R² score calculation

### 3. Advanced Benchmarks (`advanced_bench.rs`)

Tests advanced agricultural features:

- **Multi-Field Optimization**
  - `optimize_single_field`: Single field water allocation
  - `multi_field_optimization`: 2-50 fields optimization
  - `calculate_field_priorities`: Priority scoring
  - `optimization_scaling`: Scaling to 10-500 fields

- **Crop Models**
  - `crop_water_requirements`: Requirements for Wheat, Corn, Rice, Soybean, Cotton
  - `calculate_crop_coefficient`: Kc coefficient calculation
  - `calculate_evapotranspiration`: ET₀ and ETc calculations

- **Weather Integration**
  - `parse_weather_forecast`: Forecast data parsing
  - `weather_aware_recommendation`: Weather-adjusted recommendations
  - `weather_adjustment_calculation`: Various weather scenarios

- **Complex Scenarios**
  - `complete_field_optimization_with_weather`: Full optimization pipeline
  - `crop_rotation_planning`: Multi-crop rotation planning

### 4. REST API Benchmarks (`rest_api_bench.rs`)

Tests REST API performance (requires `server` feature):

- **Serialization**
  - Request/response JSON serialization
  - Batch request serialization (1-100 readings)

- **Validation**
  - Single request validation
  - Batch validation (10-100 requests)

- **Processing**
  - `single_prediction_full_pipeline`: End-to-end prediction
  - `batch_prediction_processing`: Batch processing (10-100 readings)

- **Authentication**
  - API key lookup (success/failure)
  - Bearer token parsing

- **Rate Limiting**
  - Rate limit checks with empty/populated cache

- **Compression**
  - Response compression for various payload sizes

- **Error Handling**
  - Validation error response creation
  - Rate limit error response creation

- **Metrics**
  - Metrics update with lock contention

## Performance Targets

### Core Engine
- `compute_n`: < 100 ns
- `compute_r`: < 500 ns
- `full_step`: < 1 µs
- Batch processing (1000 readings): < 1 ms

### ML Components
- Single prediction: < 10 µs
- Batch prediction (100 readings): < 1 ms
- Anomaly detection: < 5 µs per reading
- Training (100 samples): < 100 ms

### REST API
- Single prediction (full pipeline): < 100 µs
- Batch processing (100 readings): < 10 ms
- Request serialization: < 1 µs
- Response serialization: < 2 µs

### Multi-Field Optimization
- 10 fields: < 1 ms
- 50 fields: < 5 ms
- 100 fields: < 20 ms

## Benchmark Configuration

All benchmarks use Criterion's default configuration:
- Sample size: 100 measurements
- Warm-up time: 3 seconds
- Measurement time: 5 seconds
- Confidence level: 95%

For expensive benchmarks (e.g., grid search), sample size is reduced to 10.

## Interpreting Results

Criterion provides:
- **Mean**: Average execution time
- **Std Dev**: Standard deviation of measurements
- **Median**: Median execution time
- **MAD**: Median Absolute Deviation
- **Throughput**: Operations per second (for benchmarks with `Throughput::Elements`)

### Regression Detection
Criterion automatically detects performance regressions by comparing with previous runs. Look for:
- 🟢 **Improved**: Performance got better
- 🔴 **Regressed**: Performance got worse
- ⚪ **No Change**: Performance remained stable

## Best Practices

1. **Consistent Environment**: Run benchmarks on a quiet system
2. **Multiple Runs**: Run benchmarks multiple times to ensure consistency
3. **Baseline Comparison**: Use `--save-baseline` and `--baseline` flags
4. **Profile Hot Paths**: Use profiling tools for unexpected results

## Troubleshooting

### Benchmarks Taking Too Long
Reduce sample size or measurement time:
```rust
group.sample_size(10);
group.measurement_time(Duration::from_secs(3));
```

### High Variance
- Close background applications
- Disable CPU frequency scaling
- Run on a dedicated machine

### Memory Issues
Some benchmarks test memory scaling. Monitor with:
```bash
cargo bench --bench engine_bench -- memory_scaling 2>&1 | grep "Peak"
```

## Contributing

When adding new benchmarks:

1. Group related benchmarks using `criterion_group!`
2. Use descriptive names
3. Add throughput measurements for batch operations
4. Document expected performance targets
5. Test with various input sizes using `BenchmarkId::from_parameter`

## References

- [Criterion.rs Documentation](https://bheisler.github.io/criterion.rs/book/)
- [SRA Engine Documentation](../docs/PROJECT_ARCHITECTURE.md)
- [Performance Optimization Guide](../docs/DEPLOYMENT.md#performance-tuning)