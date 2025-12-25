#[cfg(feature = "server")]
use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
#[cfg(feature = "server")]
use sra_engine::{
    EngineConfig, NoiseConfig, SimulationConfig, SimulationGenerator, SoilReading, SoilType,
    SraEngine,
};

#[cfg(feature = "server")]
use serde_json::json;

// ============================================================================
// Request/Response Serialization Benchmarks
// ============================================================================

#[cfg(feature = "server")]
fn benchmark_predict_request_serialization(c: &mut Criterion) {
    let request = json!({
        "device_id": "sensor_001",
        "field_id": "field_north_01",
        "timestamp": "2024-01-15T10:30:00Z",
        "soil_reading": {
            "moisture": 0.45,
            "temperature": 22.5,
            "n": 45.0,
            "p": 30.0,
            "k": 50.0,
            "salinity": 0.8,
            "humidity": 65.0,
            "soil_type": "Loamy"
        }
    });

    c.bench_function("serialize_predict_request", |b| {
        b.iter(|| serde_json::to_string(black_box(&request)).unwrap());
    });

    let json_str = serde_json::to_string(&request).unwrap();
    c.bench_function("deserialize_predict_request", |b| {
        b.iter(|| serde_json::from_str::<serde_json::Value>(black_box(&json_str)).unwrap());
    });
}

#[cfg(feature = "server")]
fn benchmark_predict_response_serialization(c: &mut Criterion) {
    let response = json!({
        "device_id": "sensor_001",
        "field_id": "field_north_01",
        "timestamp": "2024-01-15T10:30:00Z",
        "prediction": {
            "water_needed": 125.5,
            "cs": 0.42,
            "confidence": 0.87,
            "n_component": 100.0,
            "r_component": 25.5,
            "target_moisture": 0.55,
            "current_moisture": 0.45,
            "moisture_deficit": 0.10
        },
        "metadata": {
            "step": 1234,
            "processing_time_ms": 12.5
        }
    });

    c.bench_function("serialize_predict_response", |b| {
        b.iter(|| serde_json::to_string(black_box(&response)).unwrap());
    });

    let json_str = serde_json::to_string(&response).unwrap();
    c.bench_function("deserialize_predict_response", |b| {
        b.iter(|| serde_json::from_str::<serde_json::Value>(black_box(&json_str)).unwrap());
    });
}

#[cfg(feature = "server")]
fn benchmark_batch_request_serialization(c: &mut Criterion) {
    let mut group = c.benchmark_group("batch_request_serialization");

    for &batch_size in &[1, 10, 50, 100] {
        let mut readings = Vec::new();
        for i in 0..batch_size {
            readings.push(json!({
                "device_id": format!("sensor_{:03}", i),
                "field_id": format!("field_{:03}", i),
                "timestamp": "2024-01-15T10:30:00Z",
                "soil_reading": {
                    "moisture": 0.45,
                    "temperature": 22.5,
                    "n": 45.0,
                    "p": 30.0,
                    "k": 50.0,
                    "salinity": 0.8,
                    "humidity": 65.0,
                    "soil_type": "Loamy"
                }
            }));
        }

        let batch_request = json!({
            "readings": readings,
            "stop_on_error": false
        });

        group.throughput(Throughput::Elements(batch_size as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(batch_size),
            &batch_request,
            |b, request| {
                b.iter(|| serde_json::to_string(black_box(request)).unwrap());
            },
        );
    }
    group.finish();
}

// ============================================================================
// Validation Benchmarks
// ============================================================================

#[cfg(feature = "server")]
fn benchmark_request_validation(c: &mut Criterion) {
    let valid_reading = SoilReading {
        moisture: 0.45,
        temperature: 22.5,
        n: 45.0,
        p: 30.0,
        k: 50.0,
        salinity: 0.8,
        humidity: 65.0,
        soil_type: SoilType::Loamy,
    };

    c.bench_function("validate_valid_request", |b| {
        b.iter(|| black_box(&valid_reading).validate());
    });

    let invalid_reading = SoilReading {
        moisture: 150.0, // Invalid
        temperature: 22.5,
        n: 45.0,
        p: 30.0,
        k: 50.0,
        salinity: 0.8,
        humidity: 65.0,
        soil_type: SoilType::Loamy,
    };

    c.bench_function("validate_invalid_request", |b| {
        b.iter(|| black_box(&invalid_reading).validate());
    });
}

#[cfg(feature = "server")]
fn benchmark_batch_validation(c: &mut Criterion) {
    let mut group = c.benchmark_group("batch_validation");

    for &batch_size in &[10, 50, 100] {
        let mut sim = SimulationGenerator::new(42);
        let readings: Vec<SoilReading> = (0..batch_size).map(|i| sim.generate_reading(i)).collect();

        group.throughput(Throughput::Elements(batch_size as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(batch_size),
            &readings,
            |b, readings| {
                b.iter(|| {
                    for reading in readings {
                        black_box(reading.validate()).ok();
                    }
                });
            },
        );
    }
    group.finish();
}

// ============================================================================
// Mock Endpoint Processing Benchmarks
// ============================================================================

#[cfg(feature = "server")]
fn benchmark_single_prediction_processing(c: &mut Criterion) {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();

    c.bench_function("single_prediction_full_pipeline", |b| {
        b.iter(|| {
            let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg.clone(), sim_cfg.clone());
            let mut sim = SimulationGenerator::new(42);
            let reading = sim.generate_reading(0);

            // Simulate request processing
            let _ = reading.validate();
            let result = engine.step(black_box(&reading)).unwrap();
            let _ = serde_json::to_string(&result);
            black_box(result);
        });
    });
}

#[cfg(feature = "server")]
fn benchmark_batch_prediction_processing(c: &mut Criterion) {
    let mut group = c.benchmark_group("batch_prediction_processing");

    for &batch_size in &[10, 50, 100] {
        let engine_cfg = EngineConfig::default();
        let noise_cfg = NoiseConfig::default();
        let sim_cfg = SimulationConfig::default();

        group.throughput(Throughput::Elements(batch_size as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(batch_size),
            &batch_size,
            |b, &size| {
                b.iter(|| {
                    let mut engine =
                        SraEngine::new(engine_cfg.clone(), noise_cfg.clone(), sim_cfg.clone());
                    let mut sim = SimulationGenerator::new(42);

                    let mut results = Vec::with_capacity(size);
                    for i in 0..size {
                        let reading = sim.generate_reading(i);
                        let _ = reading.validate();
                        let result = engine.step(&reading).unwrap();
                        results.push(result);
                    }
                    let _ = serde_json::to_string(&results);
                    black_box(results);
                });
            },
        );
    }
    group.finish();
}

// ============================================================================
// Authentication Overhead Benchmarks
// ============================================================================

#[cfg(feature = "server")]
fn benchmark_api_key_validation(c: &mut Criterion) {
    let valid_keys = [
        "key_123456789".to_string(),
        "key_987654321".to_string(),
        "key_abcdefghi".to_string(),
    ];

    let test_key = "key_123456789";

    c.bench_function("api_key_lookup_success", |b| {
        b.iter(|| {
            black_box(valid_keys.contains(&black_box(test_key).to_string()));
        });
    });

    let invalid_key = "invalid_key";

    c.bench_function("api_key_lookup_failure", |b| {
        b.iter(|| {
            black_box(valid_keys.contains(&black_box(invalid_key).to_string()));
        });
    });
}

#[cfg(feature = "server")]
fn benchmark_bearer_token_parsing(c: &mut Criterion) {
    let auth_header = "Bearer key_123456789abcdefghijklmnop";

    c.bench_function("parse_bearer_token", |b| {
        b.iter(|| {
            if black_box(auth_header).starts_with("Bearer ") {
                black_box(&auth_header[7..]);
            }
        });
    });
}

// ============================================================================
// Rate Limiting Benchmarks
// ============================================================================

#[cfg(feature = "server")]
fn benchmark_rate_limit_check(c: &mut Criterion) {
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    #[derive(Clone)]
    struct RateLimitEntry {
        count: usize,
        window_start: Instant,
    }

    let mut rate_limits: HashMap<String, RateLimitEntry> = HashMap::new();

    c.bench_function("rate_limit_check_empty", |b| {
        b.iter(|| {
            let client_id = "device_001";
            black_box(rate_limits.get(black_box(client_id)));
        });
    });

    // Populate with some entries
    for i in 0..100 {
        rate_limits.insert(
            format!("device_{:03}", i),
            RateLimitEntry {
                count: 10,
                window_start: Instant::now(),
            },
        );
    }

    c.bench_function("rate_limit_check_populated", |b| {
        b.iter(|| {
            let client_id = "device_050";
            if let Some(entry) = rate_limits.get_mut(black_box(client_id)) {
                if entry.window_start.elapsed() < Duration::from_secs(60) {
                    entry.count += 1;
                } else {
                    entry.count = 1;
                    entry.window_start = Instant::now();
                }
            }
        });
    });
}

// ============================================================================
// Compression Benchmarks
// ============================================================================

#[cfg(feature = "server")]
fn benchmark_response_compression(c: &mut Criterion) {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

    let mut group = c.benchmark_group("response_compression");

    for &size in &[100, 500, 1000] {
        let engine_cfg = EngineConfig::default();
        let noise_cfg = NoiseConfig::default();
        let sim_cfg = SimulationConfig::default();
        let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
        let mut sim = SimulationGenerator::new(42);

        let mut results = Vec::new();
        for i in 0..size {
            let reading = sim.generate_reading(i);
            results.push(engine.step(&reading).unwrap());
        }

        let json = serde_json::to_string(&results).unwrap();

        group.bench_with_input(BenchmarkId::from_parameter(size), &json, |b, json_data| {
            b.iter(|| {
                let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(black_box(json_data.as_bytes())).unwrap();
                black_box(encoder.finish().unwrap());
            });
        });
    }
    group.finish();
}

// ============================================================================
// Error Response Benchmarks
// ============================================================================

#[cfg(feature = "server")]
fn benchmark_error_response_creation(c: &mut Criterion) {
    c.bench_function("create_validation_error_response", |b| {
        b.iter(|| {
            let error = json!({
                "error": "Validation failed: moisture out of range",
                "code": "VALIDATION_ERROR",
                "timestamp": chrono::Utc::now(),
                "details": {
                    "field": "moisture",
                    "value": 150.0,
                    "expected": "0.0 - 100.0"
                }
            });
            black_box(serde_json::to_string(&error).unwrap());
        });
    });

    c.bench_function("create_rate_limit_error_response", |b| {
        b.iter(|| {
            let error = json!({
                "error": "Rate limit exceeded",
                "code": "RATE_LIMIT_EXCEEDED",
                "timestamp": chrono::Utc::now(),
                "retry_after": 60
            });
            black_box(serde_json::to_string(&error).unwrap());
        });
    });
}

// ============================================================================
// Metrics Tracking Benchmarks
// ============================================================================

#[cfg(feature = "server")]
fn benchmark_metrics_update(c: &mut Criterion) {
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    #[allow(dead_code)]
    struct SimpleMetrics {
        total_requests: u64,
        total_predictions: u64,
        successful: u64,
        failed: u64,
    }

    let metrics = Arc::new(Mutex::new(SimpleMetrics {
        total_requests: 0,
        total_predictions: 0,
        successful: 0,
        failed: 0,
    }));

    c.bench_function("metrics_update_lock_contention", |b| {
        let m = metrics.clone();
        b.iter(|| {
            let mut metrics = m.lock().unwrap();
            metrics.total_requests += 1;
            metrics.total_predictions += 1;
            metrics.successful += 1;
            black_box(&*metrics);
        });
    });
}

// ============================================================================
// Configuration
// ============================================================================

#[cfg(feature = "server")]
criterion_group!(
    serialization_benches,
    benchmark_predict_request_serialization,
    benchmark_predict_response_serialization,
    benchmark_batch_request_serialization,
);

#[cfg(feature = "server")]
criterion_group!(
    validation_benches,
    benchmark_request_validation,
    benchmark_batch_validation,
);

#[cfg(feature = "server")]
criterion_group!(
    processing_benches,
    benchmark_single_prediction_processing,
    benchmark_batch_prediction_processing,
);

#[cfg(feature = "server")]
criterion_group!(
    auth_benches,
    benchmark_api_key_validation,
    benchmark_bearer_token_parsing,
);

#[cfg(feature = "server")]
criterion_group!(rate_limit_benches, benchmark_rate_limit_check,);

#[cfg(feature = "server")]
criterion_group!(compression_benches, benchmark_response_compression,);

#[cfg(feature = "server")]
criterion_group!(error_benches, benchmark_error_response_creation,);

#[cfg(feature = "server")]
criterion_group!(metrics_benches, benchmark_metrics_update,);

#[cfg(feature = "server")]
criterion_main!(
    serialization_benches,
    validation_benches,
    processing_benches,
    auth_benches,
    rate_limit_benches,
    compression_benches,
    error_benches,
    metrics_benches,
);

#[cfg(not(feature = "server"))]
fn main() {
    println!("REST API benchmarks require the 'server' feature to be enabled");
    println!("Run with: cargo bench --features server --bench rest_api_bench");
}
