//! WebSocket server for real-time updates
//!
//! This module provides WebSocket support for streaming real-time predictions,
//! system metrics, and event notifications to connected clients.

use crate::controller::EngineConfig;
use crate::soil_data::SoilReading;
use crate::sra_engine::{NoiseConfig, SimulationConfig, SraEngine};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::IntoResponse,
    routing::get,
    Router,
};
use futures_util::{sink::SinkExt, stream::StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;
use tokio::time::interval;

// ============================================================================
// WebSocket Message Types
// ============================================================================

/// Message types that can be sent/received over WebSocket
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum WsMessage {
    /// Client subscribes to a specific event stream
    Subscribe { topics: Vec<String> },

    /// Client unsubscribes from event streams
    Unsubscribe { topics: Vec<String> },

    /// Request a prediction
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

    /// Prediction result
    PredictResponse {
        water_needed: f64,
        cs: f64,
        confidence: f64,
        recommendation: String,
        timestamp: String,
        device_id: Option<String>,
    },

    /// System metrics update
    /// Real-time metrics update
    MetricsUpdate {
        metrics: serde_json::Value,
        uptime_seconds: u64,
        timestamp: String,
    },

    /// Real-time sensor data
    SensorData {
        device_id: String,
        field_id: Option<String>,
        reading: SoilReading,
        timestamp: String,
    },

    /// Alert notification
    Alert {
        severity: AlertSeverity,
        message: String,
        source: String,
        timestamp: String,
    },

    /// Engine state change notification
    StateChange {
        state: String,
        details: HashMap<String, String>,
        timestamp: String,
    },

    /// Heartbeat/ping message
    Ping { timestamp: String },

    /// Pong response
    Pong { timestamp: String },

    /// Error message
    Error { message: String, code: String },

    /// Connection acknowledgment
    Connected {
        client_id: String,
        server_version: String,
        available_topics: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AlertSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

// ============================================================================
// Application State for WebSocket
// ============================================================================

#[derive(Clone)]
pub struct WsAppState {
    engine: Arc<Mutex<SraEngine>>,
    #[allow(dead_code)]
    config: EngineConfig,
    start_time: Instant,
    broadcaster: Arc<broadcast::Sender<WsMessage>>,
    client_count: Arc<Mutex<usize>>,
}

impl WsAppState {
    pub fn new(
        engine_cfg: EngineConfig,
        noise_cfg: NoiseConfig,
        sim_cfg: SimulationConfig,
    ) -> Self {
        let engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
        let (tx, _) = broadcast::channel(1000); // Buffer up to 1000 messages

        Self {
            engine: Arc::new(Mutex::new(engine)),
            config: engine_cfg,
            start_time: Instant::now(),
            broadcaster: Arc::new(tx),
            client_count: Arc::new(Mutex::new(0)),
        }
    }

    /// Broadcast a message to all connected clients
    pub fn broadcast(&self, message: WsMessage) {
        // Ignore send errors (no subscribers)
        let _ = self.broadcaster.send(message);
    }

    /// Get current client count
    pub fn client_count(&self) -> usize {
        *self.client_count.lock().unwrap()
    }

    /// Increment client count
    fn increment_clients(&self) {
        let mut count = self.client_count.lock().unwrap();
        *count += 1;
        log::info!("WebSocket client connected. Total clients: {}", *count);
    }

    /// Decrement client count
    fn decrement_clients(&self) {
        let mut count = self.client_count.lock().unwrap();
        if *count > 0 {
            *count -= 1;
        }
        log::info!("WebSocket client disconnected. Total clients: {}", *count);
    }
}

// ============================================================================
// Router Setup
// ============================================================================

/// Create WebSocket router
pub fn create_ws_router(state: WsAppState) -> Router {
    Router::new()
        .route("/ws", get(ws_handler))
        .route("/ws/metrics", get(ws_metrics_stream))
        .with_state(state)
}

// ============================================================================
// WebSocket Handlers
// ============================================================================

/// Main WebSocket connection handler
async fn ws_handler(ws: WebSocketUpgrade, State(state): State<WsAppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

/// Metrics-only WebSocket stream
async fn ws_metrics_stream(
    ws: WebSocketUpgrade,
    State(state): State<WsAppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_metrics_stream(socket, state))
}

/// Handle individual WebSocket connection
async fn handle_socket(socket: WebSocket, state: WsAppState) {
    let (mut sender, mut receiver) = socket.split();
    let client_id = generate_client_id();

    state.increment_clients();

    // Subscribe to broadcast channel
    let mut rx = state.broadcaster.subscribe();

    // Send connection acknowledgment
    let connected_msg = WsMessage::Connected {
        client_id: client_id.clone(),
        server_version: crate::VERSION.to_string(),
        available_topics: vec![
            "predictions".to_string(),
            "metrics".to_string(),
            "sensors".to_string(),
            "alerts".to_string(),
            "state".to_string(),
        ],
    };

    if let Ok(json) = serde_json::to_string(&connected_msg) {
        let _ = sender.send(Message::Text(json)).await;
    }

    // Track client subscriptions
    let subscriptions = Arc::new(Mutex::new(Vec::<String>::new()));
    let subscriptions_recv = subscriptions.clone();

    // Spawn task to forward broadcast messages to this client
    let mut send_task = tokio::spawn(async move {
        while let Ok(msg) = rx.recv().await {
            // Check if client is subscribed to this message type
            let should_send = {
                let subs = subscriptions.lock().unwrap();
                should_send_message(&msg, &subs)
            };

            if should_send {
                if let Ok(json) = serde_json::to_string(&msg) {
                    if sender.send(Message::Text(json)).await.is_err() {
                        break;
                    }
                }
            }
        }
    });

    // Handle incoming messages from client
    let state_recv = state.clone();
    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            if let Message::Text(text) = msg {
                if let Ok(ws_msg) = serde_json::from_str::<WsMessage>(&text) {
                    handle_client_message(ws_msg, &state_recv, &subscriptions_recv).await;
                }
            } else if let Message::Close(_) = msg {
                break;
            }
        }
    });

    // Wait for either task to finish
    tokio::select! {
        _ = &mut send_task => {
            recv_task.abort();
        }
        _ = &mut recv_task => {
            send_task.abort();
        }
    }

    state.decrement_clients();
    log::debug!("WebSocket connection closed for client: {}", client_id);
}

/// Handle metrics-only stream
async fn handle_metrics_stream(socket: WebSocket, state: WsAppState) {
    let (mut sender, _receiver) = socket.split();

    state.increment_clients();

    // Send metrics updates every 5 seconds
    let mut ticker = interval(Duration::from_secs(5));

    loop {
        ticker.tick().await;

        let uptime = state.start_time.elapsed().as_secs();
        let timestamp = chrono::Utc::now().to_rfc3339();

        // Create placeholder metrics
        let metrics = serde_json::json!({
            "total_steps": 0,
            "system_health": 100.0,
            "uptime_seconds": uptime
        });

        let msg = WsMessage::MetricsUpdate {
            metrics,
            uptime_seconds: uptime,
            timestamp,
        };

        if let Ok(json) = serde_json::to_string(&msg) {
            if sender.send(Message::Text(json)).await.is_err() {
                break;
            }
        }
    }

    state.decrement_clients();
}

/// Handle incoming client messages
async fn handle_client_message(
    msg: WsMessage,
    state: &WsAppState,
    subscriptions: &Arc<Mutex<Vec<String>>>,
) {
    match msg {
        WsMessage::Subscribe { topics } => {
            let mut subs = subscriptions.lock().unwrap();
            for topic in topics {
                if !subs.contains(&topic) {
                    subs.push(topic.clone());
                    log::debug!("Client subscribed to topic: {}", topic);
                }
            }
        }

        WsMessage::Unsubscribe { topics } => {
            let mut subs = subscriptions.lock().unwrap();
            subs.retain(|s| !topics.contains(s));
            log::debug!("Client unsubscribed from topics: {:?}", topics);
        }

        WsMessage::PredictRequest {
            salinity,
            n,
            p,
            k,
            soil_type,
            temperature,
            humidity,
            moisture,
            device_id,
            field_id: _,
        } => {
            // Process prediction request
            let reading = SoilReading {
                salinity: salinity as f32,
                n: n as f32,
                p: p as f32,
                k: k as f32,
                soil_type: parse_soil_type(&soil_type),
                temperature: temperature.unwrap_or(25.0) as f32,
                humidity: humidity.unwrap_or(50.0) as f32,
                moisture: moisture.unwrap_or(50.0) as f32,
            };

            let mut engine = state.engine.lock().unwrap();
            match engine.step(&reading) {
                Ok(result) => {
                    let recommendation =
                        generate_recommendation(result.water_needed as f64, result.cs as f64);
                    let response = WsMessage::PredictResponse {
                        water_needed: result.water_needed as f64,
                        cs: result.cs as f64,
                        confidence: 0.9, // Default confidence
                        recommendation,
                        timestamp: chrono::Utc::now().to_rfc3339(),
                        device_id,
                    };

                    // Broadcast the response
                    state.broadcast(response);
                }
                Err(e) => {
                    let error_msg = WsMessage::Error {
                        message: e.to_string(),
                        code: "PREDICTION_ERROR".to_string(),
                    };
                    state.broadcast(error_msg);
                }
            }
        }

        WsMessage::Ping { timestamp } => {
            let pong = WsMessage::Pong { timestamp };
            state.broadcast(pong);
        }

        _ => {
            log::warn!("Received unexpected message type from client");
        }
    }
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Check if a message should be sent based on subscriptions
fn should_send_message(msg: &WsMessage, subscriptions: &[String]) -> bool {
    // If no subscriptions, send all messages
    if subscriptions.is_empty() {
        return true;
    }

    match msg {
        WsMessage::PredictResponse { .. } => subscriptions.contains(&"predictions".to_string()),
        WsMessage::MetricsUpdate { .. } => subscriptions.contains(&"metrics".to_string()),
        WsMessage::SensorData { .. } => subscriptions.contains(&"sensors".to_string()),
        WsMessage::Alert { .. } => subscriptions.contains(&"alerts".to_string()),
        WsMessage::StateChange { .. } => subscriptions.contains(&"state".to_string()),
        // Always send these
        WsMessage::Connected { .. } | WsMessage::Pong { .. } | WsMessage::Error { .. } => true,
        _ => false,
    }
}

/// Generate a unique client ID
fn generate_client_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    format!("ws-client-{}", id)
}

/// Parse soil type from string
fn parse_soil_type(s: &str) -> crate::soil_data::SoilType {
    match s.to_lowercase().as_str() {
        "sandy" => crate::soil_data::SoilType::Sandy,
        "loamy" => crate::soil_data::SoilType::Loamy,
        "clay" => crate::soil_data::SoilType::Clay,
        "silt" | "silty" => crate::soil_data::SoilType::Silty,
        _ => crate::soil_data::SoilType::Loamy, // Default
    }
}

/// Generate irrigation recommendation
fn generate_recommendation(water_needed: f64, cs: f64) -> String {
    if water_needed < 5.0 {
        "Minimal irrigation required. Soil moisture is adequate.".to_string()
    } else if water_needed < 15.0 {
        format!(
            "Light irrigation recommended. Apply {:.1}mm of water. CS factor: {:.3}",
            water_needed, cs
        )
    } else if water_needed < 30.0 {
        format!(
            "Moderate irrigation needed. Apply {:.1}mm of water over 2-3 sessions. CS factor: {:.3}",
            water_needed, cs
        )
    } else {
        format!(
            "Heavy irrigation required. Apply {:.1}mm of water. Consider splitting into multiple sessions. CS factor: {:.3}",
            water_needed, cs
        )
    }
}

// ============================================================================
// Public API for Broadcasting Events
// ============================================================================

impl WsAppState {
    /// Broadcast a sensor reading event
    pub fn broadcast_sensor_data(
        &self,
        device_id: String,
        field_id: Option<String>,
        reading: SoilReading,
    ) {
        let msg = WsMessage::SensorData {
            device_id,
            field_id,
            reading,
            timestamp: chrono::Utc::now().to_rfc3339(),
        };
        self.broadcast(msg);
    }

    /// Broadcast an alert
    pub fn broadcast_alert(&self, severity: AlertSeverity, message: String, source: String) {
        let msg = WsMessage::Alert {
            severity,
            message,
            source,
            timestamp: chrono::Utc::now().to_rfc3339(),
        };
        self.broadcast(msg);
    }

    /// Broadcast a state change
    pub fn broadcast_state_change(&self, state: String, details: HashMap<String, String>) {
        let msg = WsMessage::StateChange {
            state,
            details,
            timestamp: chrono::Utc::now().to_rfc3339(),
        };
        self.broadcast(msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_should_send_message() {
        let subs = vec!["predictions".to_string(), "metrics".to_string()];

        let pred_msg = WsMessage::PredictResponse {
            water_needed: 10.0,
            cs: 0.5,
            confidence: 0.9,
            recommendation: "Test".to_string(),
            timestamp: "2024-01-01T00:00:00Z".to_string(),
            device_id: None,
        };

        assert!(should_send_message(&pred_msg, &subs));

        let sensor_msg = WsMessage::SensorData {
            device_id: "test".to_string(),
            field_id: None,
            reading: SoilReading {
                salinity: 1.0,
                n: 1.0,
                p: 1.0,
                k: 1.0,
                soil_type: crate::soil_data::SoilType::Loamy,
                temperature: 25.0,
                humidity: 60.0,
                moisture: 50.0,
            },
            timestamp: "2024-01-01T00:00:00Z".to_string(),
        };

        assert!(!should_send_message(&sensor_msg, &subs));
    }

    #[test]
    fn test_generate_client_id() {
        let id1 = generate_client_id();
        let id2 = generate_client_id();

        assert_ne!(id1, id2);
        assert!(id1.starts_with("ws-client-"));
    }

    #[test]
    fn test_parse_soil_type() {
        assert!(matches!(
            parse_soil_type("sandy"),
            crate::soil_data::SoilType::Sandy
        ));
        assert!(matches!(
            parse_soil_type("CLAY"),
            crate::soil_data::SoilType::Clay
        ));
    }
}
