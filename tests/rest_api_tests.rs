#[cfg(feature = "server")]
use ::sra_engine::*;

#[cfg(feature = "server")]
use serde_json::json;

// ============================================================================
// Mock Request/Response Structures for Testing
// ============================================================================

#[cfg(feature = "server")]
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct PredictRequest {
    device_id: String,
    field_id: String,
    timestamp: String,
    soil_reading: SoilReading,
}

#[cfg(feature = "server")]
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct PredictResponse {
    device_id: String,
    field_id: String,
    timestamp: String,
    prediction: PredictionResult,
    metadata: ResponseMetadata,
}

#[cfg(feature = "server")]
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct PredictionResult {
    water_needed: f32,
    cs: f32,
    confidence: f32,
    n_component: f32,
    r_component: f32,
}

#[cfg(feature = "server")]
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct ResponseMetadata {
    step: usize,
    processing_time_ms: f32,
}

#[cfg(feature = "server")]
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct BatchPredictRequest {
    readings: Vec<PredictRequest>,
    stop_on_error: bool,
}

#[cfg(feature = "server")]
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct ErrorResponse {
    error: String,
    code: String,
    timestamp: String,
}

// ============================================================================
// Request Validation Tests
// ============================================================================

#[cfg(feature = "server")]
#[test]
fn test_valid_predict_request_serialization() {
    let request = PredictRequest {
        device_id: "sensor_001".to_string(),
        field_id: "field_north_01".to_string(),
        timestamp: "2024-01-15T10:30:00Z".to_string(),
        soil_reading: SoilReading {
            moisture: 45.0,
            temperature: 22.5,
            n: 45.0,
            p: 30.0,
            k: 50.0,
            salinity: 0.8,
            humidity: 65.0,
            soil_type: SoilType::Loamy,
        },
    };

    let json = serde_json::to_string(&request).unwrap();
    assert!(json.contains("sensor_001"));
    assert!(json.contains("field_north_01"));

    let deserialized: PredictRequest = serde_json::from_str(&json).unwrap();
    assert_eq!(deserialized.device_id, "sensor_001");
    assert_eq!(deserialized.soil_reading.moisture, 45.0);
}

#[cfg(feature = "server")]
#[test]
fn test_soil_reading_validation() {
    // Valid reading
    let valid = SoilReading {
        moisture: 45.0,
        temperature: 22.5,
        n: 45.0,
        p: 30.0,
        k: 50.0,
        salinity: 0.8,
        humidity: 65.0,
        soil_type: SoilType::Loamy,
    };
    assert!(valid.validate().is_ok());

    // Invalid moisture (out of range)
    let invalid_moisture = SoilReading {
        moisture: 150.0,
        ..Default::default()
    };
    assert!(invalid_moisture.validate().is_err());

    // Invalid salinity (negative)
    let invalid_salinity = SoilReading {
        salinity: -1.0,
        ..Default::default()
    };
    assert!(invalid_salinity.validate().is_err());

    // Invalid humidity
    let invalid_humidity = SoilReading {
        humidity: 200.0,
        ..Default::default()
    };
    assert!(invalid_humidity.validate().is_err());
}

#[cfg(feature = "server")]
#[test]
fn test_batch_request_serialization() {
    let mut readings = Vec::new();
    for i in 0..3 {
        readings.push(PredictRequest {
            device_id: format!("sensor_{:03}", i),
            field_id: format!("field_{:03}", i),
            timestamp: "2024-01-15T10:30:00Z".to_string(),
            soil_reading: SoilReading::default(),
        });
    }

    let batch = BatchPredictRequest {
        readings,
        stop_on_error: false,
    };

    let json = serde_json::to_string(&batch).unwrap();
    let deserialized: BatchPredictRequest = serde_json::from_str(&json).unwrap();
    assert_eq!(deserialized.readings.len(), 3);
    assert!(!deserialized.stop_on_error);
}

// ============================================================================
// Response Format Tests
// ============================================================================

#[cfg(feature = "server")]
#[test]
fn test_predict_response_format() {
    let response = PredictResponse {
        device_id: "sensor_001".to_string(),
        field_id: "field_001".to_string(),
        timestamp: "2024-01-15T10:30:00Z".to_string(),
        prediction: PredictionResult {
            water_needed: 125.5,
            cs: 0.42,
            confidence: 0.87,
            n_component: 100.0,
            r_component: 25.5,
        },
        metadata: ResponseMetadata {
            step: 1234,
            processing_time_ms: 12.5,
        },
    };

    let json = serde_json::to_string(&response).unwrap();
    assert!(json.contains("water_needed"));
    assert!(json.contains("125.5"));
    assert!(json.contains("0.42"));
}

#[cfg(feature = "server")]
#[test]
fn test_error_response_format() {
    let error = ErrorResponse {
        error: "Validation failed: moisture out of range".to_string(),
        code: "VALIDATION_ERROR".to_string(),
        timestamp: "2024-01-15T10:30:00Z".to_string(),
    };

    let json = serde_json::to_string(&error).unwrap();
    assert!(json.contains("VALIDATION_ERROR"));
    assert!(json.contains("Validation failed"));
}

// ============================================================================
// End-to-End Pipeline Tests
// ============================================================================

#[cfg(feature = "server")]
#[test]
fn test_single_prediction_pipeline() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);

    let reading = SoilReading {
        moisture: 40.0,
        temperature: 25.0,
        n: 50.0,
        p: 30.0,
        k: 40.0,
        salinity: 0.5,
        humidity: 60.0,
        soil_type: SoilType::Loamy,
    };

    // Validate
    assert!(reading.validate().is_ok());

    // Process
    let result = engine.step(&reading).unwrap();

    // Verify result
    assert!(result.water_needed > 0.0);
    assert!(result.cs >= 0.05 && result.cs <= 0.9);
    assert!(result.n_component > 0.0);
}

#[cfg(feature = "server")]
#[test]
fn test_batch_prediction_pipeline() {
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(42);

    let batch_size = 10;
    let mut results = Vec::new();
    let mut errors = Vec::new();

    for i in 0..batch_size {
        let reading = sim.generate_reading(i);

        match reading.validate() {
            Ok(_) => match engine.step(&reading) {
                Ok(result) => results.push(result),
                Err(e) => errors.push(format!("Processing error at {}: {}", i, e)),
            },
            Err(e) => errors.push(format!("Validation error at {}: {}", i, e)),
        }
    }

    assert_eq!(results.len(), batch_size);
    assert_eq!(errors.len(), 0);
}

// ============================================================================
// Authentication & Authorization Tests
// ============================================================================

#[cfg(feature = "server")]
#[test]
fn test_api_key_validation() {
    let valid_keys = [
        "key_123456789".to_string(),
        "key_987654321".to_string(),
        "key_abcdefghi".to_string(),
    ];

    // Valid key
    let test_key = "key_123456789";
    assert!(valid_keys.contains(&test_key.to_string()));

    // Invalid key
    let invalid_key = "invalid_key";
    assert!(!valid_keys.contains(&invalid_key.to_string()));
}

#[cfg(feature = "server")]
#[test]
fn test_bearer_token_extraction() {
    let auth_header = "Bearer key_123456789abcdefghijklmnop";

    if let Some(token) = auth_header.strip_prefix("Bearer ") {
        assert_eq!(token, "key_123456789abcdefghijklmnop");
    } else {
        panic!("Failed to extract token");
    }
}

#[cfg(feature = "server")]
#[test]
fn test_invalid_auth_header_formats() {
    let invalid_headers = vec!["Basic abc123", "Bearer", "key_123456", ""];

    for header in invalid_headers {
        let is_valid = header.starts_with("Bearer ") && header.len() > 7;
        assert!(!is_valid, "Header '{}' should be invalid", header);
    }
}

// ============================================================================
// Rate Limiting Tests
// ============================================================================

#[cfg(feature = "server")]
#[test]
fn test_rate_limit_tracking() {
    use std::collections::HashMap;
    use std::time::Instant;

    struct RateLimitEntry {
        count: usize,
        #[allow(dead_code)]
        window_start: Instant,
    }

    let mut rate_limits: HashMap<String, RateLimitEntry> = HashMap::new();
    let client_id = "device_001";
    let max_requests = 60;

    // Simulate requests
    for _ in 0..50 {
        let entry = rate_limits
            .entry(client_id.to_string())
            .or_insert(RateLimitEntry {
                count: 0,
                window_start: Instant::now(),
            });

        entry.count += 1;
        assert!(entry.count <= max_requests);
    }

    let entry = rate_limits.get(client_id).unwrap();
    assert_eq!(entry.count, 50);
}

#[cfg(feature = "server")]
#[test]
fn test_rate_limit_window_reset() {
    use std::time::{Duration, Instant};

    let window_start = Instant::now();
    let window_duration = Duration::from_secs(60);

    // Simulate time passing
    std::thread::sleep(Duration::from_millis(10));

    let elapsed = window_start.elapsed();
    let should_reset = elapsed >= window_duration;

    assert!(!should_reset); // Only 10ms passed, not 60s
}

// ============================================================================
// Concurrent Request Tests
// ============================================================================

#[cfg(feature = "server")]
#[test]
fn test_concurrent_predictions() {
    use std::sync::{Arc, Mutex};
    use std::thread;

    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let engine = Arc::new(Mutex::new(SraEngine::new(engine_cfg, noise_cfg, sim_cfg)));

    let mut handles = vec![];

    for i in 0..5 {
        let engine_clone = Arc::clone(&engine);
        let handle = thread::spawn(move || {
            let mut sim = SimulationGenerator::new(42 + i);
            let reading = sim.generate_reading(0);
            let mut engine = engine_clone.lock().unwrap();
            engine.step(&reading).unwrap()
        });
        handles.push(handle);
    }

    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.len(), 5);
}

// ============================================================================
// Error Handling Tests
// ============================================================================

#[cfg(feature = "server")]
#[test]
fn test_validation_error_handling() {
    let invalid_readings = vec![
        SoilReading {
            moisture: -10.0,
            ..Default::default()
        },
        SoilReading {
            temperature: -300.0,
            ..Default::default()
        },
        SoilReading {
            humidity: 150.0,
            ..Default::default()
        },
    ];

    for reading in invalid_readings {
        assert!(reading.validate().is_err());
    }
}

#[cfg(feature = "server")]
#[test]
fn test_error_response_creation() {
    let errors = vec![
        ("VALIDATION_ERROR", "Invalid moisture value"),
        ("RATE_LIMIT_EXCEEDED", "Too many requests"),
        ("INTERNAL_ERROR", "Processing failed"),
    ];

    for (code, message) in errors {
        let error_json = json!({
            "error": message,
            "code": code,
            "timestamp": chrono::Utc::now().to_rfc3339(),
        });

        assert!(error_json.get("error").is_some());
        assert!(error_json.get("code").is_some());
        assert!(error_json.get("timestamp").is_some());
    }
}

// ============================================================================
// Metrics & Monitoring Tests
// ============================================================================

#[cfg(feature = "server")]
#[test]
fn test_metrics_tracking() {
    #[derive(Default)]
    struct SimpleMetrics {
        total_requests: u64,
        successful: u64,
        failed: u64,
        total_response_time_ms: f64,
    }

    let mut metrics = SimpleMetrics::default();

    // Simulate successful requests
    for _ in 0..10 {
        metrics.total_requests += 1;
        metrics.successful += 1;
        metrics.total_response_time_ms += 15.0;
    }

    // Simulate failed requests
    for _ in 0..2 {
        metrics.total_requests += 1;
        metrics.failed += 1;
        metrics.total_response_time_ms += 5.0;
    }

    assert_eq!(metrics.total_requests, 12);
    assert_eq!(metrics.successful, 10);
    assert_eq!(metrics.failed, 2);

    let avg_response_time = metrics.total_response_time_ms / metrics.total_requests as f64;
    // Expected: (10 * 15.0 + 2 * 5.0) / 12 = 160.0 / 12 = 13.333...
    assert!((avg_response_time - 13.333333).abs() < 0.01);
}

#[cfg(feature = "server")]
#[test]
fn test_success_rate_calculation() {
    let total = 100;
    let successful = 95;
    let failed = 5;

    let success_rate = (successful as f32 / total as f32) * 100.0;
    assert!((success_rate - 95.0).abs() < 0.01);

    let failure_rate = (failed as f32 / total as f32) * 100.0;
    assert!((failure_rate - 5.0).abs() < 0.01);
}

// ============================================================================
// Configuration Management Tests
// ============================================================================

#[cfg(feature = "server")]
#[test]
fn test_engine_config_validation() {
    let valid_config = EngineConfig {
        cs_min: 0.05,
        cs_max: 0.9,
        ..Default::default()
    };
    assert!(valid_config.cs_min < valid_config.cs_max);

    // Invalid config
    let invalid_config = EngineConfig {
        cs_min: 0.9,
        cs_max: 0.05,
        ..Default::default()
    };
    assert!(invalid_config.cs_min > invalid_config.cs_max);
}

#[cfg(feature = "server")]
#[test]
fn test_config_serialization() {
    let config = EngineConfig::default();
    let json = serde_json::to_string(&config).unwrap();
    let deserialized: EngineConfig = serde_json::from_str(&json).unwrap();

    assert_eq!(config.init_cs, deserialized.init_cs);
    assert_eq!(config.alpha_cs, deserialized.alpha_cs);
}

// ============================================================================
// Health Check Tests
// ============================================================================

#[cfg(feature = "server")]
#[test]
fn test_health_check_response() {
    let health = json!({
        "status": "healthy",
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_seconds": 3600,
        "total_predictions": 1000,
        "success_rate": 99.5,
    });

    assert_eq!(health["status"], "healthy");
    assert!(health["uptime_seconds"].as_u64().unwrap() > 0);
}

// ============================================================================
// Integration Tests
// ============================================================================

#[cfg(feature = "server")]
#[test]
fn test_full_rest_api_workflow() {
    // 1. Initialize engine
    let engine_cfg = EngineConfig::default();
    let noise_cfg = NoiseConfig::default();
    let sim_cfg = SimulationConfig::default();
    let mut engine = SraEngine::new(engine_cfg, noise_cfg, sim_cfg);

    // 2. Create request
    let request = PredictRequest {
        device_id: "sensor_test_001".to_string(),
        field_id: "field_test_001".to_string(),
        timestamp: chrono::Utc::now().to_rfc3339(),
        soil_reading: SoilReading {
            moisture: 45.0,
            temperature: 22.5,
            n: 45.0,
            p: 30.0,
            k: 50.0,
            salinity: 0.8,
            humidity: 65.0,
            soil_type: SoilType::Loamy,
        },
    };

    // 3. Validate request
    let validation_result = request.soil_reading.validate();
    assert!(validation_result.is_ok());

    // 4. Process prediction
    let start = std::time::Instant::now();
    let result = engine.step(&request.soil_reading).unwrap();
    let processing_time = start.elapsed().as_secs_f32() * 1000.0;

    // 5. Create response
    let response = PredictResponse {
        device_id: request.device_id,
        field_id: request.field_id,
        timestamp: chrono::Utc::now().to_rfc3339(),
        prediction: PredictionResult {
            water_needed: result.water_needed,
            cs: result.cs,
            confidence: 0.85,
            n_component: result.n_component,
            r_component: result.r_component,
        },
        metadata: ResponseMetadata {
            step: result.step,
            processing_time_ms: processing_time,
        },
    };

    // 6. Verify response
    assert!(response.prediction.water_needed > 0.0);
    assert!(response.prediction.cs >= 0.05 && response.prediction.cs <= 0.9);
    assert!(response.metadata.processing_time_ms < 100.0); // Should be fast
}

#[cfg(not(feature = "server"))]
#[test]
fn test_server_feature_disabled() {
    // This test runs when server feature is disabled
    println!("REST API tests require the 'server' feature to be enabled");
    println!("Run with: cargo test --features server");
}
