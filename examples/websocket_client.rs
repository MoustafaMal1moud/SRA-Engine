//! WebSocket Client Example for SRA Engine
//!
//! This example demonstrates how to connect to the SRA Engine WebSocket API
//! and receive real-time updates for predictions, metrics, and alerts.
//!
//! Usage:
//!   cargo run --example websocket_client --features websocket

use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
enum WsMessage {
    Subscribe {
        topics: Vec<String>,
    },
    Unsubscribe {
        topics: Vec<String>,
    },
    PredictRequest {
        salinity: f64,
        n: f64,
        p: f64,
        k: f64,
        soil_type: String,
        temperature: Option<f64>,
        humidity: Option<f64>,
        moisture: Option<f64>,
        device_id: Option<String>,
        field_id: Option<String>,
    },
    PredictResponse {
        water_needed: f64,
        cs: f64,
        confidence: f64,
        recommendation: String,
        timestamp: String,
        device_id: Option<String>,
    },
    MetricsUpdate {
        metrics: serde_json::Value,
        uptime_seconds: u64,
        timestamp: String,
    },
    SensorData {
        device_id: String,
        field_id: Option<String>,
        reading: serde_json::Value,
        timestamp: String,
    },
    Alert {
        severity: String,
        message: String,
        source: String,
        timestamp: String,
    },
    StateChange {
        state: String,
        details: serde_json::Value,
        timestamp: String,
    },
    Ping {
        timestamp: String,
    },
    Pong {
        timestamp: String,
    },
    Error {
        message: String,
        code: String,
    },
    Connected {
        client_id: String,
        server_version: String,
        available_topics: Vec<String>,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();

    let url = "ws://localhost:8080/api/v1/ws";
    println!("🔌 Connecting to WebSocket server at {}", url);

    let (ws_stream, _) = connect_async(url).await?;
    println!("✅ Connected to WebSocket server");

    let (mut write, mut read) = ws_stream.split();

    // Spawn a task to handle incoming messages
    let read_task = tokio::spawn(async move {
        while let Some(msg_result) = read.next().await {
            match msg_result {
                Ok(Message::Text(text)) => {
                    if let Ok(ws_msg) = serde_json::from_str::<WsMessage>(&text) {
                        handle_message(ws_msg);
                    } else {
                        println!("❌ Failed to parse message: {}", text);
                    }
                }
                Ok(Message::Close(_)) => {
                    println!("🔌 WebSocket connection closed by server");
                    break;
                }
                Err(e) => {
                    println!("❌ WebSocket error: {}", e);
                    break;
                }
                _ => {}
            }
        }
    });

    // Wait a moment for connection message
    tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;

    // Subscribe to topics
    println!("\n📡 Subscribing to topics: predictions, metrics, alerts");
    let subscribe_msg = WsMessage::Subscribe {
        topics: vec![
            "predictions".to_string(),
            "metrics".to_string(),
            "alerts".to_string(),
        ],
    };

    let subscribe_json = serde_json::to_string(&subscribe_msg)?;
    write.send(Message::Text(subscribe_json)).await?;

    // Wait a bit
    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;

    // Send some prediction requests
    println!("\n🌱 Sending prediction requests...\n");

    for i in 1..=3 {
        let predict_msg = WsMessage::PredictRequest {
            salinity: 1.5 + (i as f64 * 0.2),
            n: 2.0 + (i as f64 * 0.1),
            p: 1.5,
            k: 3.0,
            soil_type: match i {
                1 => "sandy".to_string(),
                2 => "loamy".to_string(),
                _ => "clay".to_string(),
            },
            temperature: Some(25.0 + i as f64),
            humidity: Some(60.0),
            moisture: Some(40.0 - i as f64 * 2.0),
            device_id: Some(format!("sensor-{:03}", i)),
            field_id: Some(format!("field-{}", (i % 2) + 1)),
        };

        let predict_json = serde_json::to_string(&predict_msg)?;
        write.send(Message::Text(predict_json)).await?;

        println!("📤 Sent prediction request #{}", i);
        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
    }

    // Send a ping
    println!("\n🏓 Sending ping...");
    let ping_msg = WsMessage::Ping {
        timestamp: chrono::Utc::now().to_rfc3339(),
    };
    let ping_json = serde_json::to_string(&ping_msg)?;
    write.send(Message::Text(ping_json)).await?;

    // Keep connection alive for a while to receive updates
    println!("\n⏳ Listening for updates for 10 seconds...");
    tokio::time::sleep(tokio::time::Duration::from_secs(10)).await;

    // Unsubscribe
    println!("\n📡 Unsubscribing from metrics...");
    let unsubscribe_msg = WsMessage::Unsubscribe {
        topics: vec!["metrics".to_string()],
    };
    let unsubscribe_json = serde_json::to_string(&unsubscribe_msg)?;
    write.send(Message::Text(unsubscribe_json)).await?;

    // Wait a bit more
    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;

    // Close connection
    println!("\n👋 Closing connection...");
    write.send(Message::Close(None)).await?;

    // Wait for read task to finish
    let _ = read_task.await;

    println!("✅ Example completed successfully");

    Ok(())
}

fn handle_message(msg: WsMessage) {
    match msg {
        WsMessage::Connected {
            client_id,
            server_version,
            available_topics,
        } => {
            println!("\n🎉 Connected to server");
            println!("   Client ID: {}", client_id);
            println!("   Server Version: {}", server_version);
            println!("   Available Topics: {:?}", available_topics);
        }

        WsMessage::PredictResponse {
            water_needed,
            cs,
            confidence,
            recommendation,
            timestamp,
            device_id,
        } => {
            println!("\n💧 Prediction Result:");
            if let Some(device) = device_id {
                println!("   Device: {}", device);
            }
            println!("   Water Needed: {:.2} mm", water_needed);
            println!("   CS Factor: {:.3}", cs);
            println!("   Confidence: {:.1}%", confidence * 100.0);
            println!("   Recommendation: {}", recommendation);
            println!("   Timestamp: {}", timestamp);
        }

        WsMessage::MetricsUpdate {
            metrics,
            uptime_seconds,
            timestamp,
        } => {
            println!("\n📊 Metrics Update:");
            println!("   Uptime: {} seconds", uptime_seconds);
            println!("   Timestamp: {}", timestamp);
            if let Some(total_steps) = metrics.get("total_steps") {
                println!("   Total Steps: {}", total_steps);
            }
            if let Some(system_health) = metrics.get("system_health") {
                println!("   System Health: {:.2}%", system_health);
            }
        }

        WsMessage::SensorData {
            device_id,
            field_id,
            reading: _,
            timestamp,
        } => {
            println!("\n📡 Sensor Data:");
            println!("   Device: {}", device_id);
            if let Some(field) = field_id {
                println!("   Field: {}", field);
            }
            println!("   Timestamp: {}", timestamp);
        }

        WsMessage::Alert {
            severity,
            message,
            source,
            timestamp,
        } => {
            let icon = match severity.as_str() {
                "critical" => "🔴",
                "error" => "🟠",
                "warning" => "🟡",
                _ => "🔵",
            };
            println!("\n{} Alert [{}]:", icon, severity.to_uppercase());
            println!("   Message: {}", message);
            println!("   Source: {}", source);
            println!("   Timestamp: {}", timestamp);
        }

        WsMessage::StateChange {
            state,
            details,
            timestamp,
        } => {
            println!("\n🔄 State Change:");
            println!("   New State: {}", state);
            println!("   Details: {:?}", details);
            println!("   Timestamp: {}", timestamp);
        }

        WsMessage::Pong { timestamp } => {
            println!("\n🏓 Pong received (timestamp: {})", timestamp);
        }

        WsMessage::Error { message, code } => {
            println!("\n❌ Error:");
            println!("   Code: {}", code);
            println!("   Message: {}", message);
        }

        _ => {
            println!("\n📨 Received message: {:?}", msg);
        }
    }
}
