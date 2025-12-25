//! Unified server module integrating REST, WebSocket, and GraphQL APIs
//!
//! This module provides a single server that can run all three API types:
//! - REST API for traditional HTTP requests
//! - WebSocket API for real-time updates
//! - GraphQL API for flexible queries

use crate::controller::EngineConfig;
use crate::error::{Result, SraError};
use crate::sra_engine::{NoiseConfig, SimulationConfig};
use axum::{routing::get, Router};

use tokio::net::TcpListener;
use tokio::signal;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

#[cfg(feature = "websocket")]
use crate::websocket_server::WsAppState;

#[cfg(feature = "graphql")]
use crate::graphql_server::{create_schema, GraphQLContext};

#[cfg(feature = "graphql")]
use axum::{extract::State, response::Html};

#[cfg(feature = "graphql")]
use async_graphql::http::{playground_source, GraphQLPlaygroundConfig};

/// Unified server configuration
#[derive(Clone, Debug)]
pub struct UnifiedServerConfig {
    /// Port to bind to
    pub port: u16,

    /// Engine configuration
    pub engine_cfg: EngineConfig,

    /// Noise configuration
    pub noise_cfg: NoiseConfig,

    /// Simulation configuration
    pub sim_cfg: SimulationConfig,

    /// API keys for authentication (empty = no auth)
    pub api_keys: Vec<String>,

    /// Rate limiting: max requests per minute
    pub max_requests_per_minute: Option<usize>,

    /// Rate limiting: max requests per hour
    pub max_requests_per_hour: Option<usize>,

    /// Enable REST API
    pub enable_rest: bool,

    /// Enable WebSocket API
    pub enable_websocket: bool,

    /// Enable GraphQL API
    pub enable_graphql: bool,
}

impl Default for UnifiedServerConfig {
    fn default() -> Self {
        Self {
            port: 8080,
            engine_cfg: EngineConfig::default(),
            noise_cfg: NoiseConfig::default(),
            sim_cfg: SimulationConfig::default(),
            api_keys: Vec::new(),
            max_requests_per_minute: Some(60),
            max_requests_per_hour: Some(1000),
            enable_rest: true,
            enable_websocket: true,
            enable_graphql: true,
        }
    }
}

/// Start the unified server with all enabled features
pub async fn start_unified_server(config: UnifiedServerConfig) -> Result<()> {
    let mut app = Router::new();

    // Add health check endpoint (always available)
    app = app.route("/", get(root_handler));
    app = app.route("/health", get(health_handler));

    // REST API
    #[cfg(feature = "server")]
    if config.enable_rest {
        log::info!("🔌 Enabling REST API");

        // Start the REST server in a nested route
        let rest_state = crate::rest_server::AppState {
            engine: std::sync::Arc::new(std::sync::Mutex::new(crate::sra_engine::SraEngine::new(
                config.engine_cfg.clone(),
                config.noise_cfg.clone(),
                config.sim_cfg.clone(),
            ))),
            config: config.engine_cfg.clone(),
            metrics_tracker: std::sync::Arc::new(std::sync::Mutex::new(
                crate::rest_server::MetricsTracker::new(),
            )),
            rate_limiter: std::sync::Arc::new(std::sync::Mutex::new(
                crate::rest_server::RateLimiter::new(
                    config.max_requests_per_minute.unwrap_or(60),
                    config.max_requests_per_hour.unwrap_or(1000),
                ),
            )),
            start_time: std::time::Instant::now(),
            api_keys: std::sync::Arc::new(config.api_keys.clone()),
        };

        let rest_router = Router::new()
            .route("/health", get(crate::rest_server::health_check))
            .route("/predict", axum::routing::post(crate::rest_server::predict))
            .route(
                "/batch",
                axum::routing::post(crate::rest_server::batch_predict),
            )
            .route("/metrics", get(crate::rest_server::get_metrics))
            .route("/config", get(crate::rest_server::get_config))
            .route(
                "/config",
                axum::routing::post(crate::rest_server::update_config),
            )
            .route(
                "/reset",
                axum::routing::post(crate::rest_server::reset_engine),
            )
            .route(
                "/validate",
                axum::routing::post(crate::rest_server::validate_request),
            )
            .with_state(rest_state);

        app = app.nest("/api/v1/rest", rest_router);
        log::info!("   📡 REST API mounted at /api/v1/rest");
    }

    // WebSocket API
    #[cfg(feature = "websocket")]
    if config.enable_websocket {
        log::info!("🔌 Enabling WebSocket API");

        let ws_state = WsAppState::new(
            config.engine_cfg.clone(),
            config.noise_cfg.clone(),
            config.sim_cfg.clone(),
        );

        let ws_router = crate::websocket_server::create_ws_router(ws_state);
        app = app.nest("/api/v1", ws_router);
        log::info!("   📡 WebSocket API mounted at /api/v1/ws");
    }

    // GraphQL API
    #[cfg(feature = "graphql")]
    if config.enable_graphql {
        log::info!("🔌 Enabling GraphQL API");

        let graphql_ctx = GraphQLContext::new(
            config.engine_cfg.clone(),
            config.noise_cfg.clone(),
            config.sim_cfg.clone(),
        );

        let schema = create_schema(graphql_ctx);

        let graphql_router = Router::new()
            .route("/graphql", get(graphql_playground).post(graphql_handler))
            .with_state(schema);

        app = app.nest("/api/v1", graphql_router);
        log::info!("   📡 GraphQL API mounted at /api/v1/graphql");
        log::info!("   🎮 GraphQL Playground available at /api/v1/graphql (GET)");
    }

    // Add middleware layers
    app = app
        .layer(CorsLayer::permissive())
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http());

    let addr = format!("0.0.0.0:{}", config.port);
    log::info!(
        "🚀 SRA Engine Unified API Server starting on http://{}",
        addr
    );
    log::info!("📋 Server Version: {}", crate::VERSION);
    log::info!(
        "🔐 Authentication: {}",
        if config.api_keys.is_empty() {
            "Disabled"
        } else {
            "Enabled"
        }
    );

    if let Some(rpm) = config.max_requests_per_minute {
        log::info!("⚡ Rate Limiting: {}req/min", rpm);
    }
    if let Some(rph) = config.max_requests_per_hour {
        log::info!("⚡ Rate Limiting: {}req/hour", rph);
    }

    log::info!("\n📡 Available APIs:");
    if config.enable_rest {
        log::info!("   ✅ REST API     - /api/v1/rest/*");
    }
    if config.enable_websocket {
        log::info!("   ✅ WebSocket    - /api/v1/ws");
    }
    if config.enable_graphql {
        log::info!("   ✅ GraphQL      - /api/v1/graphql");
    }

    log::info!("\n🔍 Quick Links:");
    log::info!(
        "   Health Check:  http://{}:{}/health",
        "localhost",
        config.port
    );
    if config.enable_rest {
        log::info!(
            "   REST API:      http://{}:{}/api/v1/rest/health",
            "localhost",
            config.port
        );
    }
    if config.enable_graphql {
        log::info!(
            "   GraphQL Play:  http://{}:{}/api/v1/graphql",
            "localhost",
            config.port
        );
    }
    if config.enable_websocket {
        log::info!(
            "   WebSocket:     ws://{}:{}/api/v1/ws",
            "localhost",
            config.port
        );
    }

    let listener = TcpListener::bind(&addr).await.map_err(SraError::Io)?;

    log::info!("\n✅ Server ready to accept connections");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| SraError::Unknown(e.to_string()))?;

    log::info!("👋 Server shutdown complete");
    Ok(())
}

/// Root handler
async fn root_handler() -> &'static str {
    "SRA Engine - Unified API Server\n\nAvailable endpoints:\n  - /health\n  - /api/v1/rest/*\n  - /api/v1/ws\n  - /api/v1/graphql\n"
}

/// Health check handler
async fn health_handler() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({
        "status": "healthy",
        "version": crate::VERSION,
        "timestamp": chrono::Utc::now().to_rfc3339(),
    }))
}

/// GraphQL handler
#[cfg(feature = "graphql")]
async fn graphql_handler(
    State(schema): State<crate::graphql_server::SraSchema>,
    axum::extract::Json(req): axum::extract::Json<async_graphql::Request>,
) -> axum::Json<async_graphql::Response> {
    axum::Json(schema.execute(req).await)
}

/// GraphQL Playground handler
#[cfg(feature = "graphql")]
async fn graphql_playground() -> Html<String> {
    Html(playground_source(GraphQLPlaygroundConfig::new(
        "/api/v1/graphql",
    )))
}

/// GraphQL Playground handler (old implementation as fallback)
#[cfg(feature = "graphql")]
#[allow(dead_code)]
async fn graphql_playground_manual() -> impl axum::response::IntoResponse {
    axum::response::Html(
        r#"
        <!DOCTYPE html>
        <html>
        <head>
            <meta charset="utf-8" />
            <meta name="viewport" content="width=device-width, initial-scale=1" />
            <title>SRA Engine GraphQL Playground</title>
            <style>
                body {
                    height: 100vh;
                    margin: 0;
                    width: 100%;
                    overflow: hidden;
                    font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
                }
                #loading {
                    display: flex;
                    flex-direction: column;
                    align-items: center;
                    justify-content: center;
                    height: 100vh;
                    background: #0f1419;
                    color: #fff;
                }
            </style>
            <script src="https://unpkg.com/graphql-playground-react/build/static/js/middleware.js"></script>
        </head>
        <body>
            <div id="loading">
                <h1>🚀 SRA Engine GraphQL API</h1>
                <p>Loading GraphQL Playground...</p>
            </div>
            <div id="root"></div>
            <script>
                window.addEventListener('load', function (event) {
                    GraphQLPlayground.init(document.getElementById('root'), {
                        endpoint: '/api/v1/graphql',
                        settings: {
                            'editor.theme': 'dark',
                            'editor.fontSize': 14,
                            'editor.fontFamily': '"Source Code Pro", monospace',
                        },
                        tabs: [
                            {
                                endpoint: '/api/v1/graphql',
                                name: 'SRA Engine',
                                query: `# Welcome to SRA Engine GraphQL API!
#
# Examples:

# 1. Check health status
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

# 2. Get system metrics
query Metrics {
  metrics {
    systemMetrics {
      totalSteps
      avgCs
      csStability
      systemHealth
    }
    apiMetrics {
      totalQueries
      totalMutations
      successRate
    }
    uptimeSeconds
  }
}

# 3. Make a prediction
mutation Predict {
  predict(input: {
    salinity: 1.5
    n: 2.0
    p: 1.5
    k: 3.0
    soilType: "loamy"
    temperature: 25.0
    humidity: 60.0
    moisture: 40.0
    deviceId: "sensor-001"
    fieldId: "field-a"
  }) {
    id
    waterNeeded
    cs
    confidence
    recommendation
    timestamp
  }
}

# 4. Batch predictions
mutation BatchPredict {
  batchPredict(inputs: [
    {
      salinity: 1.5
      n: 2.0
      p: 1.5
      k: 3.0
      soilType: "sandy"
      temperature: 25.0
      deviceId: "sensor-001"
    },
    {
      salinity: 2.0
      n: 2.5
      p: 2.0
      k: 3.5
      soilType: "clay"
      temperature: 28.0
      deviceId: "sensor-002"
    }
  ]) {
    predictions {
      waterNeeded
      cs
      confidence
      deviceId
    }
    total
    successful
    failed
    processingTimeMs
  }
}

# 5. Get configuration
query Config {
  configuration {
    targetMoisture
    csMethod
    adaptive
    learningRate
  }
}

# 6. Update configuration
mutation UpdateConfig {
  updateConfiguration(input: {
    targetMoisture: 65.0
    adaptive: true
    learningRate: 0.1
  }) {
    targetMoisture
    adaptive
    learningRate
  }
}`,
                            },
                        ],
                    })
                })
            </script>
        </body>
        </html>
        "#,
    )
}

/// Graceful shutdown signal handler
async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            log::info!("Received Ctrl+C signal");
        },
        _ = terminate => {
            log::info!("Received terminate signal");
        },
    }

    log::info!("Initiating graceful shutdown...");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unified_server_config_default() {
        let config = UnifiedServerConfig::default();
        assert_eq!(config.port, 8080);
        assert!(config.enable_rest);
        assert!(config.enable_websocket);
        assert!(config.enable_graphql);
    }

    #[test]
    fn test_unified_server_config_custom() {
        let config = UnifiedServerConfig {
            port: 9090,
            enable_rest: true,
            enable_websocket: false,
            enable_graphql: true,
            ..Default::default()
        };

        assert_eq!(config.port, 9090);
        assert!(config.enable_rest);
        assert!(!config.enable_websocket);
        assert!(config.enable_graphql);
    }
}
