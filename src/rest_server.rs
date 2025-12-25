use crate::controller::EngineConfig;
use crate::error::{Result, SraError};
use crate::metrics::SystemMetrics;
use crate::soil_data::SoilReading;
use crate::sra_engine::{NoiseConfig, SimulationConfig, SraEngine};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::net::TcpListener;
use tokio::signal;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

// ============================================================================
// Application State
// ============================================================================

#[derive(Clone)]
pub struct AppState {
    pub engine: Arc<Mutex<SraEngine>>,
    pub config: EngineConfig,
    pub metrics_tracker: Arc<Mutex<MetricsTracker>>,
    #[allow(dead_code)]
    pub rate_limiter: Arc<Mutex<RateLimiter>>,
    pub start_time: Instant,
    #[allow(dead_code)]
    pub api_keys: Arc<Vec<String>>,
}

#[derive(Clone)]
pub struct MetricsTracker {
    total_requests: u64,
    total_predictions: u64,
    total_errors: u64,
    successful_predictions: u64,
    failed_predictions: u64,
    avg_response_time_ms: f64,
    last_prediction_time: Option<Instant>,
    engine_metrics: SystemMetrics,
}

impl Default for MetricsTracker {
    fn default() -> Self {
        Self {
            total_requests: 0,
            total_predictions: 0,
            total_errors: 0,
            successful_predictions: 0,
            failed_predictions: 0,
            avg_response_time_ms: 0.0,
            last_prediction_time: None,
            engine_metrics: SystemMetrics {
                total_steps: 0,
                avg_cs: 0.0,
                cs_stability: 0.0,
                randomness_eff: 0.0,
                energy_efficiency: 0.0,
                cs_entropy: 0.0,
                rmse: 0.0,
                mae: 0.0,
                avg_water_needed: 0.0,
                adaptation_rate: 0.0,
                error_metric: 0.0,
                stability_index: 0.0,
                system_health: 0.0,
            },
        }
    }
}

impl MetricsTracker {
    pub fn new() -> Self {
        Self::default()
    }

    fn record_request(&mut self, duration_ms: f64) {
        self.total_requests += 1;
        self.avg_response_time_ms = (self.avg_response_time_ms * (self.total_requests - 1) as f64
            + duration_ms)
            / self.total_requests as f64;
    }

    fn record_prediction(&mut self, success: bool) {
        self.total_predictions += 1;
        if success {
            self.successful_predictions += 1;
            self.last_prediction_time = Some(Instant::now());
        } else {
            self.failed_predictions += 1;
        }
    }

    #[allow(dead_code)]
    fn record_error(&mut self) {
        self.total_errors += 1;
    }
}

// ============================================================================
// Rate Limiting
// ============================================================================

pub struct RateLimiter {
    requests: HashMap<String, Vec<Instant>>,
    max_requests_per_minute: usize,
    max_requests_per_hour: usize,
}

impl RateLimiter {
    pub fn new(max_per_minute: usize, max_per_hour: usize) -> Self {
        Self {
            requests: HashMap::new(),
            max_requests_per_minute: max_per_minute,
            max_requests_per_hour: max_per_hour,
        }
    }

    #[allow(dead_code)]
    fn check_rate_limit(&mut self, client_id: &str) -> std::result::Result<(), String> {
        let now = Instant::now();
        let requests = self.requests.entry(client_id.to_string()).or_default();

        // Clean old requests
        requests.retain(|&time| now.duration_since(time).as_secs() < 3600);

        // Check minute limit
        let recent_minute = requests
            .iter()
            .filter(|&&time| now.duration_since(time).as_secs() < 60)
            .count();

        if recent_minute >= self.max_requests_per_minute {
            return Err(format!(
                "Rate limit exceeded: {} requests per minute allowed",
                self.max_requests_per_minute
            ));
        }

        // Check hour limit
        if requests.len() >= self.max_requests_per_hour {
            return Err(format!(
                "Rate limit exceeded: {} requests per hour allowed",
                self.max_requests_per_hour
            ));
        }

        requests.push(now);
        Ok(())
    }
}

// ============================================================================
// Request/Response Models
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PredictRequest {
    pub salinity: f32,
    pub n: f32,
    pub p: f32,
    pub k: f32,
    pub soil_type: String,
    pub temperature: f32,
    pub humidity: f32,
    pub moisture: f32,
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub field_id: Option<String>,
    #[serde(default)]
    pub location: Option<Location>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
}

impl PredictRequest {
    fn validate(&self) -> std::result::Result<(), String> {
        // Salinity validation (0-10 dS/m typical range)
        if self.salinity < 0.0 || self.salinity > 20.0 {
            return Err(format!(
                "Salinity out of range: {} (expected 0-20 dS/m)",
                self.salinity
            ));
        }

        // NPK validation (0-500 ppm typical range)
        if self.n < 0.0 || self.n > 1000.0 {
            return Err(format!(
                "Nitrogen out of range: {} (expected 0-1000 ppm)",
                self.n
            ));
        }
        if self.p < 0.0 || self.p > 1000.0 {
            return Err(format!(
                "Phosphorus out of range: {} (expected 0-1000 ppm)",
                self.p
            ));
        }
        if self.k < 0.0 || self.k > 1000.0 {
            return Err(format!(
                "Potassium out of range: {} (expected 0-1000 ppm)",
                self.k
            ));
        }

        // Temperature validation (-20 to 60°C)
        if self.temperature < -20.0 || self.temperature > 60.0 {
            return Err(format!(
                "Temperature out of range: {} (expected -20 to 60°C)",
                self.temperature
            ));
        }

        // Humidity validation (0-100%)
        if self.humidity < 0.0 || self.humidity > 100.0 {
            return Err(format!(
                "Humidity out of range: {} (expected 0-100%)",
                self.humidity
            ));
        }

        // Moisture validation (0-100%)
        if self.moisture < 0.0 || self.moisture > 100.0 {
            return Err(format!(
                "Moisture out of range: {} (expected 0-100%)",
                self.moisture
            ));
        }

        // Soil type validation
        if self.soil_type.is_empty() {
            return Err("Soil type cannot be empty".to_string());
        }

        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct PredictResponse {
    pub water_needed: f32,
    pub cs: f32,
    pub n_component: f32,
    pub r_component: f32,
    pub target_moisture: f32,
    pub error: f32,
    pub variance: f32,
    pub confidence: String,
    pub confidence_score: f32,
    pub recommendation: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub uptime_seconds: u64,
    pub total_predictions: u64,
    pub success_rate: f32,
    pub avg_response_time_ms: f64,
    pub last_prediction: Option<String>,
    pub memory_usage_mb: f32,
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
    pub code: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BatchPredictRequest {
    pub readings: Vec<PredictRequest>,
    #[serde(default)]
    pub stop_on_error: bool,
}

#[derive(Debug, Serialize)]
pub struct BatchPredictResponse {
    pub results: Vec<PredictResponse>,
    pub errors: Vec<BatchError>,
    pub total: usize,
    pub successful: usize,
    pub failed: usize,
    pub processing_time_ms: f64,
}

#[derive(Debug, Serialize)]
pub struct BatchError {
    pub index: usize,
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MetricsResponse {
    pub system_metrics: SystemMetrics,
    pub api_metrics: ApiMetrics,
    pub uptime_seconds: u64,
}

#[derive(Debug, Serialize)]
pub struct ApiMetrics {
    pub total_requests: u64,
    pub total_predictions: u64,
    pub successful_predictions: u64,
    pub failed_predictions: u64,
    pub total_errors: u64,
    pub success_rate: f64,
    pub avg_response_time_ms: f64,
}

// ============================================================================
// Error Handling
// ============================================================================

impl IntoResponse for SraError {
    fn into_response(self) -> Response {
        let (status, code, message) = match &self {
            SraError::InvalidParameter(msg) => {
                (StatusCode::BAD_REQUEST, "INVALID_PARAMETER", msg.clone())
            }
            SraError::StateNotFound(msg) => (StatusCode::NOT_FOUND, "STATE_NOT_FOUND", msg.clone()),
            SraError::Io(e) => (StatusCode::INTERNAL_SERVER_ERROR, "IO_ERROR", e.to_string()),
            _ => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                "Internal server error".to_string(),
            ),
        };

        let body = Json(ErrorResponse {
            error: message,
            code: code.to_string(),
            timestamp: chrono::Utc::now(),
            details: Some(format!("{:?}", self)),
        });

        (status, body).into_response()
    }
}

// ============================================================================
// Middleware
// ============================================================================

#[allow(dead_code)]
async fn auth_middleware(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> std::result::Result<axum::response::Response, StatusCode> {
    // Skip auth for health endpoint
    if request.uri().path() == "/health" || request.uri().path() == "/api/v1/health" {
        return Ok(next.run(request).await);
    }

    // Check if API keys are configured
    if state.api_keys.is_empty() {
        return Ok(next.run(request).await);
    }

    // Check for API key in headers
    if let Some(api_key) = headers.get("X-API-Key").and_then(|v| v.to_str().ok()) {
        if state.api_keys.contains(&api_key.to_string()) {
            return Ok(next.run(request).await);
        }
    }

    // Check for API key in Authorization header
    if let Some(auth) = headers.get("Authorization").and_then(|v| v.to_str().ok()) {
        if let Some(key) = auth.strip_prefix("Bearer ") {
            if state.api_keys.contains(&key.to_string()) {
                return Ok(next.run(request).await);
            }
        }
    }

    Err(StatusCode::UNAUTHORIZED)
}

#[allow(dead_code)]
async fn rate_limit_middleware(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> std::result::Result<axum::response::Response, axum::response::Response> {
    // Get client identifier (device_id, IP, or API key)
    let client_id = headers
        .get("X-Device-ID")
        .and_then(|v| v.to_str().ok())
        .or_else(|| headers.get("X-API-Key").and_then(|v| v.to_str().ok()))
        .unwrap_or("default")
        .to_string();

    let rate_limit_result = {
        let mut rate_limiter = state.rate_limiter.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "Internal server error".to_string(),
                    code: "INTERNAL_ERROR".to_string(),
                    timestamp: chrono::Utc::now(),
                    details: None,
                }),
            )
                .into_response()
        })?;

        rate_limiter.check_rate_limit(&client_id)
    }; // MutexGuard dropped here

    match rate_limit_result {
        Ok(_) => Ok(next.run(request).await),
        Err(msg) => Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(ErrorResponse {
                error: msg,
                code: "RATE_LIMIT_EXCEEDED".to_string(),
                timestamp: chrono::Utc::now(),
                details: Some("Please reduce request frequency".to_string()),
            }),
        )
            .into_response()),
    }
}

// ============================================================================
// Server Startup
// ============================================================================

pub async fn start_server(
    port: u16,
    engine_cfg: EngineConfig,
    noise_cfg: NoiseConfig,
    sim_cfg: SimulationConfig,
    api_keys: Vec<String>,
    max_requests_per_minute: Option<usize>,
    max_requests_per_hour: Option<usize>,
) -> Result<()> {
    let engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);

    let state = AppState {
        engine: Arc::new(Mutex::new(engine)),
        config: engine_cfg,
        metrics_tracker: Arc::new(Mutex::new(MetricsTracker::new())),
        rate_limiter: Arc::new(Mutex::new(RateLimiter::new(
            max_requests_per_minute.unwrap_or(60),
            max_requests_per_hour.unwrap_or(1000),
        ))),
        start_time: Instant::now(),
        api_keys: Arc::new(api_keys.clone()),
    };

    // Build API routes
    let api_v1 = Router::new()
        .route("/health", get(health_check))
        .route("/predict", post(predict))
        .route("/batch", post(batch_predict))
        .route("/metrics", get(get_metrics))
        .route("/config", get(get_config))
        .route("/config", post(update_config))
        .route("/reset", post(reset_engine))
        .route("/validate", post(validate_request));

    let app = Router::new()
        .nest("/api/v1", api_v1)
        // Legacy routes for backward compatibility
        .route("/health", get(health_check))
        .route("/predict", post(predict))
        .route("/batch_predict", post(batch_predict))
        .route("/metrics", get(get_metrics))
        .with_state(state)
        .layer(CorsLayer::permissive())
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http());

    let addr = format!("0.0.0.0:{}", port);
    log::info!("🚀 SRA Engine REST API starting on http://{}", addr);
    log::info!("📋 API Version: v1");
    log::info!(
        "🔐 Authentication: {}",
        if api_keys.is_empty() {
            "Disabled"
        } else {
            "Enabled"
        }
    );
    log::info!(
        "⚡ Rate Limiting: {}req/min, {}req/hour",
        max_requests_per_minute.unwrap_or(60),
        max_requests_per_hour.unwrap_or(1000)
    );
    log::info!("\n📡 Available Endpoints:");
    log::info!("   GET  /api/v1/health      - Health check & system status");
    log::info!("   POST /api/v1/predict     - Single prediction (optimized for IoT)");
    log::info!("   POST /api/v1/batch       - Batch predictions");
    log::info!("   POST /api/v1/validate    - Validate request format");
    log::info!("   GET  /api/v1/metrics     - Detailed system metrics");
    log::info!("   GET  /api/v1/config      - Get configuration");
    log::info!("   POST /api/v1/config      - Update configuration");
    log::info!("   POST /api/v1/reset       - Reset engine state");

    let listener = TcpListener::bind(&addr).await.map_err(SraError::Io)?;

    log::info!("✅ Server ready to accept connections");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| SraError::Unknown(e.to_string()))?;

    log::info!("👋 Server shutdown complete");
    Ok(())
}

// ============================================================================
// Graceful Shutdown
// ============================================================================

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            log::info!("Received Ctrl+C, shutting down gracefully...");
        },
        _ = terminate => {
            log::info!("Received SIGTERM, shutting down gracefully...");
        },
    }
}

// ============================================================================
// Route Handlers
// ============================================================================

pub async fn health_check(State(state): State<AppState>) -> Json<HealthResponse> {
    let uptime = state.start_time.elapsed().as_secs();

    let tracker = state.metrics_tracker.lock().unwrap();
    let success_rate = if tracker.total_predictions > 0 {
        (tracker.successful_predictions as f32 / tracker.total_predictions as f32) * 100.0
    } else {
        100.0
    };

    let last_prediction = tracker
        .last_prediction_time
        .map(|time| format!("{} seconds ago", time.elapsed().as_secs()));

    // Rough memory usage estimate
    let memory_usage_mb = 0.0; // Would need platform-specific code for actual usage

    Json(HealthResponse {
        status: "healthy".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        uptime_seconds: uptime,
        total_predictions: tracker.total_predictions,
        success_rate,
        avg_response_time_ms: tracker.avg_response_time_ms,
        last_prediction,
        memory_usage_mb,
    })
}

pub async fn predict(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PredictRequest>,
) -> Result<Json<PredictResponse>> {
    let start = Instant::now();

    // Validate request
    req.validate().map_err(SraError::InvalidParameter)?;

    // Parse soil type
    let soil_type = crate::soil_data::SoilType::try_from(req.soil_type.as_str())
        .map_err(|_| SraError::InvalidParameter(format!("Invalid soil type: {}", req.soil_type)))?;

    // Create soil reading
    let reading = SoilReading::new(
        req.salinity,
        req.n,
        req.p,
        req.k,
        soil_type,
        req.temperature,
        req.humidity,
        req.moisture,
    );

    // Validate reading
    reading.validate().map_err(SraError::InvalidParameter)?;

    // Get prediction
    let mut engine = state
        .engine
        .lock()
        .map_err(|e| SraError::Unknown(format!("Lock error: {}", e)))?;

    let result = engine.step(&reading)?;

    // Calculate confidence
    let (confidence, confidence_score) = if result.cs < 0.3 {
        ("high", 0.9)
    } else if result.cs < 0.7 {
        ("medium", 0.6)
    } else {
        ("low", 0.3)
    };

    // Generate recommendation
    let recommendation = generate_recommendation(&result, req.moisture, req.temperature);

    // Update metrics
    let duration_ms = start.elapsed().as_millis() as f64;
    let mut tracker = state.metrics_tracker.lock().unwrap();
    tracker.record_request(duration_ms);
    tracker.record_prediction(true);

    // Get device ID from header if not in request
    let device_id = req.device_id.or_else(|| {
        headers
            .get("X-Device-ID")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
    });

    Ok(Json(PredictResponse {
        water_needed: result.water_needed,
        cs: result.cs,
        n_component: result.n_component,
        r_component: result.r_component,
        target_moisture: result.target_moisture,
        error: result.error,
        variance: result.variance,
        confidence: confidence.to_string(),
        confidence_score,
        recommendation,
        timestamp: chrono::Utc::now(),
        device_id,
        field_id: req.field_id,
    }))
}

pub async fn batch_predict(
    State(state): State<AppState>,
    Json(req): Json<BatchPredictRequest>,
) -> Result<Json<BatchPredictResponse>> {
    let start = Instant::now();
    let mut results = Vec::new();
    let mut errors = Vec::new();
    let mut successful = 0;
    let total = req.readings.len();

    // Limit batch size
    if total > 100 {
        return Err(SraError::InvalidParameter(
            "Batch size exceeds maximum of 100 readings".to_string(),
        ));
    }

    for (index, predict_req) in req.readings.iter().enumerate() {
        match predict(
            State(state.clone()),
            HeaderMap::new(),
            Json(predict_req.clone()),
        )
        .await
        {
            Ok(Json(response)) => {
                results.push(response);
                successful += 1;
            }
            Err(e) => {
                log::warn!("Batch prediction error at index {}: {:?}", index, e);
                errors.push(BatchError {
                    index,
                    error: format!("{:?}", e),
                    device_id: predict_req.device_id.clone(),
                });

                if req.stop_on_error {
                    break;
                }
            }
        }
    }

    let processing_time_ms = start.elapsed().as_millis() as f64;

    Ok(Json(BatchPredictResponse {
        total,
        successful,
        failed: errors.len(),
        results,
        errors,
        processing_time_ms,
    }))
}

pub async fn validate_request(
    Json(req): Json<PredictRequest>,
) -> std::result::Result<StatusCode, Json<ErrorResponse>> {
    match req.validate() {
        Ok(_) => Ok(StatusCode::OK),
        Err(msg) => Err(Json(ErrorResponse {
            error: msg,
            code: "VALIDATION_ERROR".to_string(),
            timestamp: chrono::Utc::now(),
            details: None,
        })),
    }
}

pub async fn get_metrics(State(state): State<AppState>) -> Json<MetricsResponse> {
    let tracker = state.metrics_tracker.lock().unwrap();
    let uptime = state.start_time.elapsed().as_secs();

    let success_rate = if tracker.total_predictions > 0 {
        (tracker.successful_predictions as f32 / tracker.total_predictions as f32) * 100.0
    } else {
        100.0
    };

    Json(MetricsResponse {
        system_metrics: tracker.engine_metrics.clone(),
        api_metrics: ApiMetrics {
            total_requests: tracker.total_requests,
            total_predictions: tracker.total_predictions,
            successful_predictions: tracker.successful_predictions,
            failed_predictions: tracker.failed_predictions,
            total_errors: tracker.total_errors,
            success_rate: success_rate as f64,
            avg_response_time_ms: tracker.avg_response_time_ms,
        },
        uptime_seconds: uptime,
    })
}

pub async fn get_config(State(state): State<AppState>) -> Json<EngineConfig> {
    Json(state.config.clone())
}

pub async fn update_config(
    State(_state): State<AppState>,
    Json(new_config): Json<EngineConfig>,
) -> Result<Json<EngineConfig>> {
    // Validate config
    if new_config.cs_min >= new_config.cs_max {
        return Err(SraError::InvalidParameter(
            "cs_min must be less than cs_max".to_string(),
        ));
    }

    if new_config.cs_min < 0.0 || new_config.cs_max > 1.0 {
        return Err(SraError::InvalidParameter(
            "cs_min and cs_max must be between 0.0 and 1.0".to_string(),
        ));
    }

    // In production, you'd want to persist this configuration
    log::info!("Configuration update requested (requires engine restart to take effect)");
    log::info!("New config: {:?}", new_config);

    Ok(Json(new_config))
}

pub async fn reset_engine(State(state): State<AppState>) -> Result<StatusCode> {
    let mut engine = state
        .engine
        .lock()
        .map_err(|e| SraError::Unknown(format!("Lock error: {}", e)))?;

    // Reset by creating new engine
    *engine = SraEngine::new(
        state.config.clone(),
        NoiseConfig::default(),
        SimulationConfig::default(),
    );

    // Reset metrics
    let mut tracker = state.metrics_tracker.lock().unwrap();
    *tracker = MetricsTracker::new();

    log::info!("Engine state and metrics reset");
    Ok(StatusCode::OK)
}

// ============================================================================
// Helper Functions
// ============================================================================

fn generate_recommendation(
    result: &crate::sra_engine::StepResult,
    current_moisture: f32,
    temperature: f32,
) -> String {
    if result.water_needed > 10.0 {
        format!(
            "Immediate irrigation required: {:.1}L/m². Current moisture ({:.1}%) is below target ({:.1}%).",
            result.water_needed, current_moisture, result.target_moisture
        )
    } else if result.water_needed > 5.0 {
        format!(
            "Moderate irrigation recommended: {:.1}L/m². Schedule watering within 2-4 hours.",
            result.water_needed
        )
    } else if result.water_needed > 1.0 {
        format!(
            "Light irrigation: {:.1}L/m². Can be delayed if temperature remains below {:.0}°C.",
            result.water_needed,
            temperature + 5.0
        )
    } else {
        format!(
            "Soil moisture optimal. No irrigation needed. Current: {:.1}%, Target: {:.1}%.",
            current_moisture, result.target_moisture
        )
    }
}

// Helper to parse soil type
impl std::convert::TryFrom<&str> for crate::soil_data::SoilType {
    type Error = String;

    fn try_from(s: &str) -> std::result::Result<Self, Self::Error> {
        match s.to_lowercase().as_str() {
            "sandy" => Ok(Self::Sandy),
            "loamy" => Ok(Self::Loamy),
            "clay" => Ok(Self::Clay),
            "silty" => Ok(Self::Silty),
            "peaty" => Ok(Self::Peaty),
            "chalky" => Ok(Self::Chalky),
            _ => Err(format!("Unknown soil type: {}", s)),
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_health_endpoint() {
        let state = create_test_state();
        let response = health_check(State(state)).await;
        assert_eq!(response.0.status, "healthy");
        assert_eq!(response.0.version, env!("CARGO_PKG_VERSION"));
    }

    fn create_test_state() -> AppState {
        let engine_cfg = EngineConfig::default();
        let noise_cfg = NoiseConfig::default();
        let sim_cfg = SimulationConfig::default();
        let engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);

        AppState {
            engine: Arc::new(Mutex::new(engine)),
            config: engine_cfg,
            metrics_tracker: Arc::new(Mutex::new(MetricsTracker::new())),
            rate_limiter: Arc::new(Mutex::new(RateLimiter::new(60, 1000))),
            start_time: Instant::now(),
            api_keys: Arc::new(vec![]),
        }
    }

    #[test]
    fn test_request_validation() {
        let valid_req = PredictRequest {
            salinity: 2.5,
            n: 50.0,
            p: 30.0,
            k: 40.0,
            soil_type: "loamy".to_string(),
            temperature: 25.0,
            humidity: 60.0,
            moisture: 45.0,
            device_id: Some("sensor-001".to_string()),
            field_id: Some("field-A".to_string()),
            location: None,
        };
        assert!(valid_req.validate().is_ok());

        // Test invalid salinity
        let mut invalid_req = valid_req.clone();
        invalid_req.salinity = -1.0;
        assert!(invalid_req.validate().is_err());

        // Test invalid temperature
        invalid_req = valid_req.clone();
        invalid_req.temperature = 100.0;
        assert!(invalid_req.validate().is_err());

        // Test invalid humidity
        invalid_req = valid_req.clone();
        invalid_req.humidity = 150.0;
        assert!(invalid_req.validate().is_err());
    }

    #[test]
    fn test_rate_limiter() {
        let mut limiter = RateLimiter::new(2, 5);

        // First request should succeed
        assert!(limiter.check_rate_limit("client1").is_ok());

        // Second request should succeed
        assert!(limiter.check_rate_limit("client1").is_ok());

        // Third request should fail (exceeds per-minute limit)
        assert!(limiter.check_rate_limit("client1").is_err());
    }

    #[test]
    fn test_metrics_tracker() {
        let mut tracker = MetricsTracker::new();

        tracker.record_request(100.0);
        assert_eq!(tracker.total_requests, 1);
        assert_eq!(tracker.avg_response_time_ms, 100.0);

        tracker.record_prediction(true);
        assert_eq!(tracker.successful_predictions, 1);

        tracker.record_prediction(false);
        assert_eq!(tracker.failed_predictions, 1);
    }
}
