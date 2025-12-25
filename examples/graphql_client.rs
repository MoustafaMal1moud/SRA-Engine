//! GraphQL Client Example for SRA Engine
//!
//! This example demonstrates how to interact with the SRA Engine GraphQL API
//! using HTTP requests to query data and perform mutations.
//!
//! Usage:
//!   cargo run --example graphql_client --features graphql

#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Serialize, Deserialize)]
struct GraphQLResponse<T> {
    data: Option<T>,
    errors: Option<Vec<GraphQLError>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct GraphQLError {
    message: String,
    locations: Option<Vec<Location>>,
    path: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Location {
    line: i32,
    column: i32,
}

#[derive(Debug, Deserialize)]
struct HealthData {
    health: HealthStatus,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HealthStatus {
    status: String,
    version: String,
    uptime_seconds: u64,
    total_predictions: u64,
    success_rate: f64,
    timestamp: String,
}

#[derive(Debug, Deserialize)]
struct MetricsData {
    metrics: Metrics,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metrics {
    system_metrics: SystemMetrics,
    api_metrics: ApiMetrics,
    uptime_seconds: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SystemMetrics {
    total_steps: u64,
    avg_cs: f64,
    cs_stability: f64,
    randomness_eff: f64,
    energy_efficiency: f64,
    system_health: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiMetrics {
    total_queries: u64,
    total_mutations: u64,
    total_predictions: u64,
    successful_predictions: u64,
    failed_predictions: u64,
    success_rate: f64,
}

#[derive(Debug, Deserialize)]
struct PredictData {
    predict: Prediction,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Prediction {
    id: String,
    water_needed: f64,
    cs: f64,
    confidence: f64,
    recommendation: String,
    timestamp: String,
    device_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BatchPredictData {
    #[serde(rename = "batchPredict")]
    batch_predict: BatchPredictionResult,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BatchPredictionResult {
    predictions: Vec<Prediction>,
    errors: Vec<BatchError>,
    total: i32,
    successful: i32,
    failed: i32,
    processing_time_ms: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BatchError {
    index: i32,
    error: String,
    device_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ConfigData {
    configuration: Configuration,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Configuration {
    target_moisture: f64,
    cs_method: String,
    adaptive: bool,
    learning_rate: f64,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();

    let client = reqwest::Client::new();
    let graphql_url = "http://localhost:8080/api/v1/graphql";

    println!("🚀 SRA Engine GraphQL Client Example\n");
    println!("Connecting to: {}\n", graphql_url);

    // 1. Health Check Query
    println!("{}", "=".repeat(60));
    println!("1. Health Check Query");
    println!("{}", "=".repeat(60));

    let health_query = json!({
        "query": r#"
            query Health {
                health {
                    status
                    version
                    uptimeSeconds
                    totalPredictions
                    successRate
                    timestamp
                }
            }
        "#
    });

    let response = client.post(graphql_url).json(&health_query).send().await?;

    let health_result: GraphQLResponse<HealthData> = response.json().await?;
    if let Some(data) = health_result.data {
        println!("✅ Status: {}", data.health.status);
        println!("   Version: {}", data.health.version);
        println!("   Uptime: {} seconds", data.health.uptime_seconds);
        println!("   Total Predictions: {}", data.health.total_predictions);
        println!("   Success Rate: {:.2}%", data.health.success_rate);
    } else if let Some(errors) = health_result.errors {
        println!("❌ Errors: {:?}", errors);
    }

    println!();

    // 2. Get System Metrics
    println!("{}", "=".repeat(60));
    println!("2. System Metrics Query");
    println!("{}", "=".repeat(60));

    let metrics_query = json!({
        "query": r#"
            query Metrics {
                metrics {
                    systemMetrics {
                        totalSteps
                        avgCs
                        csStability
                        randomnessEff
                        energyEfficiency
                        systemHealth
                    }
                    apiMetrics {
                        totalQueries
                        totalMutations
                        totalPredictions
                        successfulPredictions
                        failedPredictions
                        successRate
                    }
                    uptimeSeconds
                }
            }
        "#
    });

    let response = client.post(graphql_url).json(&metrics_query).send().await?;

    let metrics_result: GraphQLResponse<MetricsData> = response.json().await?;
    if let Some(data) = metrics_result.data {
        let sys = &data.metrics.system_metrics;
        let api = &data.metrics.api_metrics;

        println!("📊 System Metrics:");
        println!("   Total Steps: {}", sys.total_steps);
        println!("   Avg CS: {:.3}", sys.avg_cs);
        println!("   CS Stability: {:.3}", sys.cs_stability);
        println!("   Randomness Efficiency: {:.3}", sys.randomness_eff);
        println!("   Energy Efficiency: {:.3}", sys.energy_efficiency);
        println!("   System Health: {:.2}%", sys.system_health);

        println!("\n📈 API Metrics:");
        println!("   Total Queries: {}", api.total_queries);
        println!("   Total Mutations: {}", api.total_mutations);
        println!("   Total Predictions: {}", api.total_predictions);
        println!("   Successful: {}", api.successful_predictions);
        println!("   Failed: {}", api.failed_predictions);
        println!("   Success Rate: {:.2}%", api.success_rate);
    }

    println!();

    // 3. Get Configuration
    println!("{}", "=".repeat(60));
    println!("3. Configuration Query");
    println!("{}", "=".repeat(60));

    let config_query = json!({
        "query": r#"
            query Config {
                configuration {
                    targetMoisture
                    csMethod
                    adaptive
                    learningRate
                }
            }
        "#
    });

    let response = client.post(graphql_url).json(&config_query).send().await?;

    let config_result: GraphQLResponse<ConfigData> = response.json().await?;
    if let Some(data) = config_result.data {
        let config = &data.configuration;
        println!("⚙️  Configuration:");
        println!("   Target Moisture: {:.1}%", config.target_moisture);
        println!("   CS Method: {}", config.cs_method);
        println!("   Adaptive Mode: {}", config.adaptive);
        println!("   Learning Rate: {}", config.learning_rate);
    }

    println!();

    // 4. Single Prediction Mutation
    println!("{}", "=".repeat(60));
    println!("4. Single Prediction Mutation");
    println!("{}", "=".repeat(60));

    let predict_mutation = json!({
        "query": r#"
            mutation Predict($input: PredictionInput!) {
                predict(input: $input) {
                    id
                    waterNeeded
                    cs
                    confidence
                    recommendation
                    timestamp
                    deviceId
                }
            }
        "#,
        "variables": {
            "input": {
                "salinity": 1.5,
                "n": 2.0,
                "p": 1.5,
                "k": 3.0,
                "soilType": "loamy",
                "temperature": 25.0,
                "humidity": 60.0,
                "moisture": 40.0,
                "deviceId": "sensor-001",
                "fieldId": "field-a"
            }
        }
    });

    let response = client
        .post(graphql_url)
        .json(&predict_mutation)
        .send()
        .await?;

    let predict_result: GraphQLResponse<PredictData> = response.json().await?;
    if let Some(data) = predict_result.data {
        let pred = &data.predict;
        println!("💧 Prediction Result:");
        println!("   ID: {}", pred.id);
        println!("   Device: {}", pred.device_id.as_deref().unwrap_or("N/A"));
        println!("   Water Needed: {:.2} mm", pred.water_needed);
        println!("   CS Factor: {:.3}", pred.cs);
        println!("   Confidence: {:.1}%", pred.confidence * 100.0);
        println!("   Recommendation: {}", pred.recommendation);
        println!("   Timestamp: {}", pred.timestamp);
    } else if let Some(errors) = predict_result.errors {
        println!("❌ Errors: {:?}", errors);
    }

    println!();

    // 5. Batch Predictions Mutation
    println!("{}", "=".repeat(60));
    println!("5. Batch Predictions Mutation");
    println!("{}", "=".repeat(60));

    let batch_mutation = json!({
        "query": r#"
            mutation BatchPredict($inputs: [PredictionInput!]!) {
                batchPredict(inputs: $inputs) {
                    predictions {
                        waterNeeded
                        cs
                        confidence
                        deviceId
                    }
                    errors {
                        index
                        error
                        deviceId
                    }
                    total
                    successful
                    failed
                    processingTimeMs
                }
            }
        "#,
        "variables": {
            "inputs": [
                {
                    "salinity": 1.5,
                    "n": 2.0,
                    "p": 1.5,
                    "k": 3.0,
                    "soilType": "sandy",
                    "temperature": 25.0,
                    "deviceId": "sensor-001"
                },
                {
                    "salinity": 2.0,
                    "n": 2.5,
                    "p": 2.0,
                    "k": 3.5,
                    "soilType": "clay",
                    "temperature": 28.0,
                    "deviceId": "sensor-002"
                },
                {
                    "salinity": 1.8,
                    "n": 2.2,
                    "p": 1.8,
                    "k": 3.2,
                    "soilType": "loamy",
                    "temperature": 26.5,
                    "deviceId": "sensor-003"
                }
            ]
        }
    });

    let response = client
        .post(graphql_url)
        .json(&batch_mutation)
        .send()
        .await?;

    let batch_result: GraphQLResponse<BatchPredictData> = response.json().await?;
    if let Some(data) = batch_result.data {
        let batch = &data.batch_predict;
        println!("📦 Batch Results:");
        println!("   Total: {}", batch.total);
        println!("   Successful: {}", batch.successful);
        println!("   Failed: {}", batch.failed);
        println!("   Processing Time: {:.2} ms", batch.processing_time_ms);

        println!("\n   Predictions:");
        for (i, pred) in batch.predictions.iter().enumerate() {
            println!(
                "   #{} [{}]: {:.2} mm water, CS: {:.3}, Confidence: {:.1}%",
                i + 1,
                pred.device_id.as_deref().unwrap_or("N/A"),
                pred.water_needed,
                pred.cs,
                pred.confidence * 100.0
            );
        }

        if !batch.errors.is_empty() {
            println!("\n   Errors:");
            for err in &batch.errors {
                println!("   Index {}: {}", err.index, err.error);
            }
        }
    }

    println!();

    // 6. Update Configuration Mutation
    println!("{}", "=".repeat(60));
    println!("6. Update Configuration Mutation");
    println!("{}", "=".repeat(60));

    let update_config_mutation = json!({
        "query": r#"
            mutation UpdateConfig($input: ConfigurationInput!) {
                updateConfiguration(input: $input) {
                    targetMoisture
                    adaptive
                    learningRate
                }
            }
        "#,
        "variables": {
            "input": {
                "targetMoisture": 65.0,
                "adaptive": true,
                "learningRate": 0.08
            }
        }
    });

    let response = client
        .post(graphql_url)
        .json(&update_config_mutation)
        .send()
        .await?;

    let update_result: GraphQLResponse<ConfigData> = response.json().await?;
    if let Some(data) = update_result.data {
        let config = &data.configuration;
        println!("✅ Configuration Updated:");
        println!("   Target Moisture: {:.1}%", config.target_moisture);
        println!("   Adaptive Mode: {}", config.adaptive);
        println!("   Learning Rate: {}", config.learning_rate);
    } else if let Some(errors) = update_result.errors {
        println!("❌ Errors: {:?}", errors);
    }

    println!();

    // 7. Complex Query with Multiple Fields
    println!("{}", "=".repeat(60));
    println!("7. Complex Query (Health + Metrics + Config)");
    println!("{}", "=".repeat(60));

    let complex_query = json!({
        "query": r#"
            query ComplexQuery {
                health {
                    status
                    version
                }
                metrics {
                    systemMetrics {
                        systemHealth
                    }
                }
                configuration {
                    targetMoisture
                    adaptive
                }
            }
        "#
    });

    let response = client.post(graphql_url).json(&complex_query).send().await?;

    let complex_result: serde_json::Value = response.json().await?;
    println!("📊 Combined Query Result:");
    println!("{}", serde_json::to_string_pretty(&complex_result)?);

    println!();
    println!("{}", "=".repeat(60));
    println!("✅ All GraphQL operations completed successfully!");
    println!("{}", "=".repeat(60));

    Ok(())
}
