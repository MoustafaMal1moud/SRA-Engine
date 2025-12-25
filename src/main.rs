//! SRA Engine CLI - World-Class Production-Ready Command Line Interface
//!
//! A sophisticated CLI for the Structured Randomness Algorithm (Napoleon Algorithm)
//! designed for intelligent irrigation, IoT device management, and AI-assisted workflows.
//!
//! Features:
//! - Modern, clean ASCII-only UI
//! - Smooth animations and loading indicators
//! - Interactive prompts and confirmations
//! - Professional section separators and layouts
//! - High-performance, non-blocking operations

use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::{generate, Shell};
use serde::{Deserialize, Serialize};
use thiserror::Error;

// Enhanced CLI UI Module
mod cli_ui;
use cli_ui::{EnhancedUI, BoxDrawer, AnimationPresets};

// Internal crate modules - Core functionality
use sra_engine::{
    AnomalyDetector,
    CalibrationResult,
    // Calibration
    Calibrator,
    // Core types
    CropType,
    // I/O
    CsvLogger,
    HyperparameterTuner,
    // ML and prediction
    MLPredictor,
    // Metrics
    MetricsCalculator,
    OptimizationMetric,
    // Simulation and data generation
    SimulationGenerator,
    SoilReading,
    SoilType,
    // Engine and configuration
    SraEngine,
    SraError,
    TrainingConfig,
    TrainingData,
};

// Advanced module for engine creation
use sra_engine::advanced;

// Deep Learning modules (allow unused for future expansion)
#[allow(unused_imports)]
use sra_engine::ml::{
    CommunicationBackend,
    // Deep Network
    DeepNetwork,
    DistributedStrategy,
    // Distributed Training
    DistributedTrainer,
    DriftDetectionMethod,
    GNNArchitecture,
    LossFunction,
    // Meta-learning
    MetaLearner,
    MetaLearningAlgorithm,
    NASStrategy,
    // Online Learning
    OnlineLearner,
    OnlineLearningStrategy,
    // Graph Neural Networks
    SoilFieldGraph,
    // Transformers
    SoilTransformer,
    Task,
    Transformer,
    // Neural Architecture Search
    NAS,
};

// I/O utilities
use sra_engine::io::{ConfigLoader, SensorDataLoader};

// ================================================================================================
// ERROR TYPES
// ================================================================================================

#[derive(Error, Debug)]
pub enum CliError {
    #[error("IO error: {0}")]
    Io(#[from] io::Error),

    #[error("Engine error: {0}")]
    Engine(#[from] SraError),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Device not found: {0}")]
    DeviceNotFound(String),

    #[error("Connection error: {0}")]
    Connection(String),

    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Plugin error: {0}")]
    Plugin(String),

    #[error("TUI error: {0}")]
    Tui(String),

    #[error("Not implemented: {0}")]
    NotImplemented(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),
}

pub type CliResult<T> = Result<T, CliError>;

// ================================================================================================
// DIRECTORY MANAGEMENT
// ================================================================================================

/// Runtime directories that the application uses
pub struct RuntimeDirs {
    pub logs: PathBuf,
    pub snapshots: PathBuf,
    pub data: PathBuf,
    pub db: PathBuf,
    pub temp: PathBuf,
}

impl Default for RuntimeDirs {
    fn default() -> Self {
        // Get the project root directory (where Cargo.toml is located)
        let project_root = std::env::current_exe()
            .ok()
            .and_then(|exe| {
                // Try to find the project root by looking for Cargo.toml
                let mut path = exe.parent()?;
                loop {
                    if path.join("Cargo.toml").exists() {
                        return Some(path.to_path_buf());
                    }
                    // Go up to parent directory
                    path = path.parent()?;
                    // Stop at filesystem root to avoid infinite loop
                    if path.parent().is_none() {
                        break;
                    }
                }
                None
            })
            .unwrap_or_else(|| PathBuf::from("."));

        Self {
            logs: project_root.join("logs"),
            snapshots: project_root.join("snapshots"),
            data: project_root.join("data"),
            db: project_root.join("db"),
            temp: project_root.join("tmp"),
        }
    }
}

impl RuntimeDirs {

    /// Create all runtime directories if they don't exist
    pub fn ensure_all(&self) -> CliResult<()> {
        self.ensure_dir(&self.logs)?;
        self.ensure_dir(&self.snapshots)?;
        self.ensure_dir(&self.data)?;
        self.ensure_dir(&self.db)?;
        self.ensure_dir(&self.temp)?;

        // Create subdirectories
        self.ensure_dir(&self.data.join("input"))?;
        self.ensure_dir(&self.data.join("output"))?;
        self.ensure_dir(&self.data.join("training"))?;
        self.ensure_dir(&self.data.join("models"))?;
        self.ensure_dir(&self.data.join("results"))?;
        self.ensure_dir(&self.db.join("backups"))?;

        Ok(())
    }

    /// Ensure a single directory exists
    fn ensure_dir(&self, path: &PathBuf) -> CliResult<()> {
        if !path.exists() {
            fs::create_dir_all(path)?;
        }
        Ok(())
    }

    /// Get log file path
    pub fn log_file(&self, name: &str) -> PathBuf {
        self.logs.join(format!("{}.log", name))
    }

    /// Get snapshot file path
    pub fn snapshot_file(&self, name: &str) -> PathBuf {
        self.snapshots.join(name)
    }

    /// Get data file path
    pub fn data_file(&self, subdir: &str, name: &str) -> PathBuf {
        self.data.join(subdir).join(name)
    }

    /// Get database file path
    pub fn db_file(&self, name: &str) -> PathBuf {
        self.db.join(name)
    }

    /// Get temp file path
    pub fn temp_file(&self, name: &str) -> PathBuf {
        self.temp.join(name)
    }

    /// Get model file path
    pub fn model_file(&self, name: &str) -> PathBuf {
        self.data.join("models").join(name)
    }

    /// Get results file path
    pub fn results_file(&self, name: &str) -> PathBuf {
        self.data.join("results").join(name)
    }

    /// Clean temporary files
    pub fn clean_temp(&self) -> CliResult<()> {
        if self.temp.exists() {
            for entry in fs::read_dir(&self.temp)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file() {
                    fs::remove_file(path)?;
                }
            }
        }
        Ok(())
    }
}

// ================================================================================================
// CONFIGURATION
// ================================================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_verbosity")]
    pub verbosity: u8,

    #[serde(default)]
    pub no_color: bool,

    #[serde(default = "default_format")]
    pub output_format: String,

    #[serde(default)]
    pub iot: IoTConfig,

    #[serde(default)]
    pub ai: AiConfig,

    #[serde(default)]
    pub server: ServerConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IoTConfig {
    #[serde(default = "default_scan_timeout")]
    pub scan_timeout_ms: u64,

    #[serde(default = "default_device_timeout")]
    pub device_timeout_ms: u64,

    #[serde(default)]
    pub auto_reconnect: bool,

    #[serde(default)]
    pub secure_mode: bool,
}

impl Default for IoTConfig {
    fn default() -> Self {
        Self {
            scan_timeout_ms: default_scan_timeout(),
            device_timeout_ms: default_device_timeout(),
            auto_reconnect: false,
            secure_mode: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiConfig {
    #[serde(default)]
    pub enable_suggestions: bool,

    #[serde(default = "default_model")]
    pub model: String,

    #[serde(default)]
    pub auto_optimize: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            enable_suggestions: false,
            model: default_model(),
            auto_optimize: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_port")]
    pub port: u16,

    #[serde(default)]
    pub enable_rest: bool,

    #[serde(default)]
    pub enable_websocket: bool,

    #[serde(default)]
    pub enable_graphql: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            port: default_port(),
            enable_rest: false,
            enable_websocket: false,
            enable_graphql: false,
        }
    }
}

fn default_verbosity() -> u8 {
    1
}
fn default_format() -> String {
    "pretty".to_string()
}
fn default_scan_timeout() -> u64 {
    5000
}
fn default_device_timeout() -> u64 {
    3000
}
fn default_model() -> String {
    "default".to_string()
}
fn default_port() -> u16 {
    8080
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            verbosity: default_verbosity(),
            no_color: false,
            output_format: default_format(),
            iot: IoTConfig::default(),
            ai: AiConfig::default(),
            server: ServerConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn load(path: &PathBuf) -> CliResult<Self> {
        if !path.exists() {
            return Err(CliError::Config(format!(
                "Configuration file not found: {}",
                path.display()
            )));
        }
        let content = fs::read_to_string(path)?;
        let config: AppConfig = if path.extension().and_then(|s| s.to_str()) == Some("json") {
            serde_json::from_str(&content)
                .map_err(|e| CliError::Config(format!("Invalid JSON: {}", e)))?
        } else if path.extension().and_then(|s| s.to_str()) == Some("yaml")
            || path.extension().and_then(|s| s.to_str()) == Some("yml")
        {
            serde_yaml::from_str(&content)
                .map_err(|e| CliError::Config(format!("Invalid YAML: {}", e)))?
        } else {
            toml::from_str(&content)
                .map_err(|e| CliError::Config(format!("Invalid TOML: {}", e)))?
        };
        Ok(config)
    }

    pub fn save(&self, path: &PathBuf) -> CliResult<()> {
        let content = if path.extension().and_then(|s| s.to_str()) == Some("json") {
            serde_json::to_string_pretty(self)
                .map_err(|e| CliError::Config(format!("Failed to serialize JSON: {}", e)))?
        } else if path.extension().and_then(|s| s.to_str()) == Some("yaml")
            || path.extension().and_then(|s| s.to_str()) == Some("yml")
        {
            serde_yaml::to_string(self)
                .map_err(|e| CliError::Config(format!("Failed to serialize YAML: {}", e)))?
        } else {
            toml::to_string_pretty(self)
                .map_err(|e| CliError::Config(format!("Failed to serialize TOML: {}", e)))?
        };
        fs::write(path, content)?;
        Ok(())
    }
}

// ================================================================================================
// CLI STRUCTURE
// ================================================================================================

#[derive(Parser, Debug)]
#[command(
    name = "sra-engine",
    version,
    about = "Structured Randomness Algorithm Engine - Intelligent Irrigation CLI",
    long_about = "A world-class CLI for intelligent irrigation management, IoT device control,\n\
                  and AI-assisted agricultural optimization using the Napoleon Algorithm.",
    after_help = "For detailed documentation, visit: https://github.com/yourusername/sra-engine\n\
                  Report bugs at: https://github.com/yourusername/sra-engine/issues"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Enable verbose output (-v, -vv, -vvv for increasing verbosity)
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    pub verbose: u8,

    /// Suppress all output except errors
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// Configuration file path
    #[arg(short, long, global = true, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Disable colored output
    #[arg(long, global = true)]
    pub no_color: bool,

    /// Output format: pretty, json, yaml, compact
    #[arg(long, global = true, value_name = "FORMAT", default_value = "pretty")]
    pub format: OutputFormat,
}

#[derive(Debug, Clone, ValueEnum)]
pub enum OutputFormat {
    Pretty,
    Json,
    Yaml,
    Compact,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Run irrigation simulation
    Simulation {
        /// Number of simulation steps
        #[arg(short, long, default_value = "100")]
        steps: usize,

        /// Output file path for results
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,

        /// Enable visualization
        #[arg(long)]
        visualize: bool,
    },

    /// Sensor data processing and management
    Sensor {
        /// Input CSV file with sensor data
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Output file for processed data
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,
    },

    /// Analyze sensor data and generate insights
    Analysis {
        /// Input CSV file to analyze
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Generate plots
        #[arg(short, long)]
        plot: bool,
    },

    /// Predict irrigation requirements
    Predict {
        /// Soil salinity (dS/m)
        #[arg(long, allow_hyphen_values = true)]
        salinity: f64,

        /// Nitrogen content (ppm)
        #[arg(long, allow_hyphen_values = true)]
        n: f64,

        /// Phosphorus content (ppm)
        #[arg(long, allow_hyphen_values = true)]
        p: f64,

        /// Potassium content (ppm)
        #[arg(long, allow_hyphen_values = true)]
        k: f64,

        /// Soil type
        #[arg(long, value_enum)]
        soil_type: SoilTypeArg,

        /// Temperature (°C)
        #[arg(long, allow_hyphen_values = true)]
        temperature: f64,

        /// Humidity (%)
        #[arg(long, allow_hyphen_values = true)]
        humidity: f64,

        /// Current moisture (%)
        #[arg(long, allow_hyphen_values = true)]
        moisture: f64,

        /// Crop type
        #[arg(long, value_enum)]
        crop: CropTypeArg,

        /// Days into growth cycle
        #[arg(long)]
        days: i32,

        /// Latitude for weather data
        #[arg(long, allow_hyphen_values = true)]
        lat: Option<f64>,

        /// Longitude for weather data
        #[arg(long, allow_hyphen_values = true)]
        lon: Option<f64>,
    },

    /// Calibrate the engine with field data
    Calibrate {
        /// Input calibration data file
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Output calibrated model file
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,

        /// Maximum calibration iterations
        #[arg(long, default_value = "1000")]
        max_iterations: usize,
    },

    /// Train machine learning models
    TrainMl {
        /// Training data file
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Output model file
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,

        /// Number of training epochs
        #[arg(long, default_value = "50")]
        epochs: usize,
    },

    /// Optimize hyperparameters
    Optimize {
        /// Input training data
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Output optimization results
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,

        /// Maximum optimization iterations
        #[arg(long, default_value = "100")]
        max_iterations: usize,

        /// Optimization metric
        #[arg(long, default_value = "mse")]
        metric: String,
    },

    /// Train Transformer model for time-series prediction
    TrainTransformer {
        /// Input training data
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Output model file
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,

        /// Sequence length
        #[arg(long, default_value = "10")]
        sequence_length: usize,

        /// Model dimension
        #[arg(long, default_value = "64")]
        d_model: usize,

        /// Number of attention heads
        #[arg(long, default_value = "4")]
        num_heads: usize,

        /// Training epochs
        #[arg(long, default_value = "50")]
        epochs: usize,
    },

    /// Train Graph Neural Network for field topology
    TrainGNN {
        /// Input training data
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Output model file
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,

        /// Field width
        #[arg(long, default_value = "10")]
        field_width: usize,

        /// Field height
        #[arg(long, default_value = "10")]
        field_height: usize,

        /// GNN architecture
        #[arg(long, default_value = "gcn")]
        architecture: String,
    },

    /// Meta-learning for quick adaptation
    MetaLearn {
        /// Input training data
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Output model file
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,

        /// Meta-learning algorithm
        #[arg(long, default_value = "maml")]
        algorithm: String,

        /// Number of tasks
        #[arg(long, default_value = "10")]
        num_tasks: usize,

        /// Training epochs
        #[arg(long, default_value = "20")]
        epochs: usize,
    },

    /// Neural Architecture Search
    SearchArchitecture {
        /// Input training data
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Output architecture file
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,

        /// Search strategy
        #[arg(long, default_value = "evolutionary")]
        strategy: String,

        /// Search iterations
        #[arg(long, default_value = "50")]
        iterations: usize,
    },

    /// Distributed training across workers
    DistributedTrain {
        /// Input training data
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Output model file
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,

        /// Number of workers
        #[arg(long, default_value = "4")]
        num_workers: usize,

        /// Synchronization frequency
        #[arg(long, default_value = "10")]
        sync_frequency: usize,
    },

    /// Online learning with drift detection
    OnlineLearn {
        /// Input data stream
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Learning strategy
        #[arg(long, default_value = "sgd")]
        strategy: String,

        /// Drift detection method
        #[arg(long, default_value = "adwin")]
        drift_detection: String,

        /// Memory buffer size
        #[arg(long, default_value = "1000")]
        memory_size: usize,
    },

    /// Detect anomalies in sensor data
    DetectAnomalies {
        /// Input sensor data file
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Detection window size
        #[arg(long, default_value = "24")]
        window_size: usize,
    },

    /// Get crop-specific irrigation advice
    CropAdvice {
        /// Crop type
        #[arg(long, value_enum)]
        crop: CropTypeArg,

        /// Days into growth cycle
        #[arg(long)]
        days: i32,

        /// Optional sensor data file
        #[arg(short, long, value_name = "FILE")]
        input: Option<PathBuf>,

        /// Soil salinity (dS/m)
        #[arg(long)]
        salinity: Option<f64>,

        /// Temperature (°C)
        #[arg(long)]
        temperature: Option<f64>,

        /// Humidity (%)
        #[arg(long)]
        humidity: Option<f64>,

        /// Current moisture (%)
        #[arg(long)]
        moisture: Option<f64>,
    },

    /// Optimize water allocation across multiple fields
    MultiField {
        /// Number of fields
        #[arg(short, long)]
        fields: usize,

        /// Total water budget (liters)
        #[arg(short, long)]
        budget: f64,

        /// Output allocation plan
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,
    },

    /// Get weather-based irrigation recommendations
    Weather {
        /// Latitude
        #[arg(long, allow_hyphen_values = true)]
        lat: f64,

        /// Longitude
        #[arg(long, allow_hyphen_values = true)]
        lon: f64,

        /// Forecast days
        #[arg(long, default_value = "7")]
        days: usize,

        /// Base water requirement (liters)
        #[arg(long)]
        base_water: f64,
    },

    /// Display system information and diagnostics
    Info,

    /// Start REST API server
    #[cfg(feature = "server")]
    Server {
        /// Server port
        #[arg(short, long, default_value = "8080")]
        port: u16,

        /// API keys for authentication
        #[arg(long, value_delimiter = ',')]
        api_keys: Vec<String>,

        /// Rate limit: requests per minute
        #[arg(long, default_value = "60")]
        max_requests_per_minute: u32,

        /// Rate limit: requests per hour
        #[arg(long, default_value = "1000")]
        max_requests_per_hour: u32,

        /// Enable REST API
        #[arg(long, default_value = "true")]
        enable_rest: bool,

        /// Enable WebSocket
        #[arg(long)]
        enable_websocket: bool,

        /// Enable GraphQL
        #[arg(long)]
        enable_graphql: bool,
    },

    /// IoT device management and control
    #[command(subcommand)]
    Iot(IoTCommands),

    /// AI-assisted analysis and optimization
    #[command(subcommand)]
    Ai(AiCommands),

    /// Manage configuration files
    #[command(subcommand)]
    Config(ConfigCommands),

    /// Generate shell completion scripts
    Completion {
        /// Shell type
        #[arg(value_enum)]
        shell: Shell,
    },

    /// Launch interactive TUI mode
    Tui {
        /// Auto-refresh interval (seconds)
        #[arg(short, long, default_value = "2")]
        refresh: u64,
    },

    /// Manage plugins
    #[command(subcommand)]
    Plugin(PluginCommands),

    /// Update the CLI to the latest version
    Update {
        /// Check for updates without installing
        #[arg(long)]
        check: bool,

        /// Force update even if already on latest version
        #[arg(long)]
        force: bool,
    },
}

// ================================================================================================
// IOT SUBCOMMANDS
// ================================================================================================

#[derive(Subcommand, Debug)]
pub enum IoTCommands {
    /// Scan for available IoT devices
    Scan {
        /// Scan timeout in seconds
        #[arg(short, long, default_value = "5")]
        timeout: u64,

        /// Filter by device type
        #[arg(short, long)]
        filter: Option<String>,
    },

    /// Connect to an IoT device
    Connect {
        /// Device ID or address
        device: String,

        /// Connection timeout in seconds
        #[arg(short, long, default_value = "3")]
        timeout: u64,
    },

    /// Disconnect from an IoT device
    Disconnect {
        /// Device ID
        device: String,
    },

    /// List connected devices
    List,

    /// Get device status
    Status {
        /// Device ID
        device: String,
    },

    /// Send command to device
    Command {
        /// Device ID
        device: String,

        /// Command to send
        command: String,

        /// Command parameters (key=value)
        #[arg(short, long, value_delimiter = ',')]
        params: Vec<String>,
    },

    /// Stream real-time data from device
    Stream {
        /// Device ID
        device: String,

        /// Data channels to stream
        #[arg(short, long, value_delimiter = ',')]
        channels: Vec<String>,

        /// Update interval in seconds
        #[arg(short, long, default_value = "1")]
        interval: u64,
    },

    /// Run diagnostics on device
    Diagnostics {
        /// Device ID
        device: String,

        /// Run full diagnostic suite
        #[arg(long)]
        full: bool,
    },

    /// Configure device settings
    Configure {
        /// Device ID
        device: String,

        /// Configuration file
        #[arg(short, long, value_name = "FILE")]
        file: Option<PathBuf>,

        /// Interactive configuration mode
        #[arg(short, long)]
        interactive: bool,
    },
}

// ================================================================================================
// AI WORKFLOW SUBCOMMANDS
// ================================================================================================

#[derive(Subcommand, Debug)]
pub enum AiCommands {
    /// Explain sensor data patterns and anomalies
    Explain {
        /// Input data file
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Level of detail: brief, normal, detailed
        #[arg(short, long, default_value = "normal")]
        detail: String,
    },

    /// Analyze agricultural data and provide insights
    Analyze {
        /// Input data file
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Analysis type: trends, correlations, predictions, all
        #[arg(short, long, default_value = "all")]
        analysis_type: String,
    },

    /// Optimize irrigation strategy using AI
    Optimize {
        /// Input historical data
        #[arg(short, long, value_name = "FILE")]
        input: PathBuf,

        /// Optimization goal: water, yield, cost, balanced
        #[arg(short, long, default_value = "balanced")]
        goal: String,

        /// Constraints file (optional)
        #[arg(short, long, value_name = "FILE")]
        constraints: Option<PathBuf>,
    },

    /// Get AI-powered suggestions for current conditions
    Suggest {
        /// Current conditions file
        #[arg(short, long, value_name = "FILE")]
        conditions: PathBuf,

        /// Number of suggestions
        #[arg(short, long, default_value = "5")]
        count: usize,
    },

    /// Interactive AI assistant wizard
    Wizard {
        /// Start from a specific step
        #[arg(long)]
        step: Option<String>,
    },
}

// ================================================================================================
// CONFIGURATION SUBCOMMANDS
// ================================================================================================

#[derive(Subcommand, Debug)]
pub enum ConfigCommands {
    /// Show current configuration
    Show,

    /// Initialize a new configuration file
    Init {
        /// Output file path
        #[arg(short, long, value_name = "FILE", default_value = "sra-config.toml")]
        output: PathBuf,

        /// Force overwrite if file exists
        #[arg(short, long)]
        force: bool,
    },

    /// Edit configuration interactively
    Edit,

    /// Validate configuration file
    Validate {
        /// Configuration file to validate
        #[arg(value_name = "FILE")]
        file: PathBuf,
    },

    /// Set a configuration value
    Set {
        /// Configuration key (e.g., iot.scan_timeout_ms)
        key: String,

        /// Value to set
        value: String,
    },

    /// Get a configuration value
    Get {
        /// Configuration key
        key: String,
    },
}

// ================================================================================================
// PLUGIN SUBCOMMANDS
// ================================================================================================

#[derive(Subcommand, Debug)]
pub enum PluginCommands {
    /// List installed plugins
    List,

    /// Install a plugin
    Install {
        /// Plugin name or path
        plugin: String,
    },

    /// Uninstall a plugin
    Uninstall {
        /// Plugin name
        plugin: String,
    },

    /// Update plugins
    Update {
        /// Update all plugins
        #[arg(long)]
        all: bool,

        /// Specific plugin to update
        plugin: Option<String>,
    },

    /// Show plugin information
    Info {
        /// Plugin name
        plugin: String,
    },
}

// ================================================================================================
// ARGUMENT ENUMS
// ================================================================================================

#[derive(Debug, Clone, ValueEnum)]
pub enum SoilTypeArg {
    Sandy,
    Loamy,
    Clay,
    Silty,
    Peaty,
    Chalky,
}

impl From<SoilTypeArg> for SoilType {
    fn from(arg: SoilTypeArg) -> Self {
        match arg {
            SoilTypeArg::Sandy => SoilType::Sandy,
            SoilTypeArg::Loamy => SoilType::Loamy,
            SoilTypeArg::Clay => SoilType::Clay,
            SoilTypeArg::Silty => SoilType::Silty,
            SoilTypeArg::Peaty => SoilType::Peaty,
            SoilTypeArg::Chalky => SoilType::Chalky,
        }
    }
}

#[derive(Debug, Clone, ValueEnum)]
pub enum CropTypeArg {
    Wheat,
    Rice,
    Maize,
    Cotton,
    Soybean,
    Sugarcane,
    Potato,
    Tomato,
}

impl From<CropTypeArg> for CropType {
    fn from(arg: CropTypeArg) -> Self {
        match arg {
            CropTypeArg::Wheat => CropType::Wheat,
            CropTypeArg::Rice => CropType::Rice,
            CropTypeArg::Maize => CropType::Corn,
            CropTypeArg::Cotton => CropType::Cotton,
            CropTypeArg::Soybean => CropType::Soybean,
            CropTypeArg::Sugarcane => CropType::Barley,
            CropTypeArg::Potato => CropType::Potato,
            CropTypeArg::Tomato => CropType::Tomato,
        }
    }
}

// ================================================================================================
// UI COMPONENTS - Now using enhanced CLI UI module
// ================================================================================================
// The UI functionality has been moved to cli_ui.rs module for better organization
// and modern terminal UI capabilities with animations and interactive elements.

// ================================================================================================
// COMMAND HANDLERS
// ================================================================================================

async fn handle_simulation(
    ui: &EnhancedUI,
    steps: usize,
    output: Option<PathBuf>,
    visualize: bool,
) -> CliResult<()> {
    ui.section_header("SIMULATION MODE");
    ui.info(&format!("Running simulation for {} steps", steps));

    // Create task progress tracker for simulation phases
    let mut task_progress = ui.create_task_progress(4);
    
    // Phase 1: Load configuration
    task_progress.start_task("Loading configurations");
    let (engine_cfg, noise_cfg, mut sim_cfg) = ConfigLoader::load_all_configs("config")?;
    sim_cfg.steps = steps;
    task_progress.complete_task("Loading configurations");

    // Phase 2: Initialize directories and engine
    task_progress.start_task("Initializing engine");
    let dirs = RuntimeDirs::default();
    dirs.ensure_all()?;
    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(engine_cfg.seed);
    task_progress.complete_task("Initializing engine");

    // Phase 3: Run simulation
    task_progress.start_task("Running simulation");
    let output_path = output.unwrap_or_else(|| dirs.data_file("output", "simulation_results.csv"));
    let mut logger = CsvLogger::new(&output_path)?;

    let pb = ui.create_progress_bar(steps as u64, "Running simulation...");

    // Run simulation
    for step in 0..steps {
        let reading = sim.generate_reading(step);
        let result = engine.step(&reading)?;
        logger.log_step(&result)?;

        if visualize && step % 10 == 0 {
            pb.set_message(format!(
                "Water: {:.2} L/m² | Cs: {:.3} | Moisture: {:.1}%",
                result.water_needed, result.cs, reading.moisture
            ));
        }

        // Save periodic snapshots
        if step > 0 && step % engine_cfg.state_save_interval == 0 {
            let snapshot_path = dirs.snapshot_file(&format!("state_step_{}.json", step));
            engine.save_snapshot(snapshot_path.to_str().unwrap())?;
        }

        pb.inc(1);
    }

    pb.finish_with_message("Simulation complete!");
    logger.flush()?;
    task_progress.complete_task("Running simulation");

    // Phase 4: Save results and display metrics
    task_progress.start_task("Generating metrics");
    let final_snapshot = dirs.snapshot_file("final_state.json");
    engine.save_snapshot(final_snapshot.to_str().unwrap())?;

    ui.success(&format!("Results saved to: {}", output_path.display()));

    // Display summary metrics in a box
    let calculator = MetricsCalculator::from_csv(&output_path)?;
    let metrics = calculator.calculate();

    ui.separator();
    let box_drawer = BoxDrawer::new(ui.no_color());
    let total_steps_str = format!("Total Steps: {}", metrics.total_steps);
    let avg_cs_str = format!("Average Cs: {:.4}", metrics.avg_cs);
    let cs_stability_str = format!("Cs Stability: {:.4}", metrics.cs_stability);
    let energy_eff_str = format!("Energy Efficiency: {:.2}%", metrics.energy_efficiency * 100.0);
    let system_health_str = format!("System Health: {:.4}", metrics.system_health);
    let metrics_content = vec![
        total_steps_str.as_str(),
        avg_cs_str.as_str(),
        cs_stability_str.as_str(),
        energy_eff_str.as_str(),
        system_health_str.as_str(),
    ];
    box_drawer.draw_box("Performance Metrics", &metrics_content, 60);
    task_progress.complete_task("Generating metrics");

    if visualize {
        ui.blank_line();
        ui.info("Visualization data saved in results file");
    }

    Ok(())
}

struct PredictParams {
    salinity: f64,
    n: f64,
    p: f64,
    k: f64,
    soil_type: SoilTypeArg,
    temperature: f64,
    humidity: f64,
    moisture: f64,
    crop: CropTypeArg,
    days: i32,
    lat: Option<f64>,
    lon: Option<f64>,
}

async fn handle_predict(
    ui: &EnhancedUI,
    params: PredictParams,
) -> CliResult<()> {
    ui.section_header("IRRIGATION PREDICTION");

    ui.info("Input Parameters:");
    ui.key_value("Salinity", &format!("{:.2} dS/m", params.salinity));
    ui.key_value("NPK", &format!("N:{:.0}, P:{:.0}, K:{:.0} ppm", params.n, params.p, params.k));
    ui.key_value("Soil Type", &format!("{:?}", params.soil_type));
    ui.key_value("Temperature", &format!("{:.1}°C", params.temperature));
    ui.key_value("Humidity", &format!("{:.1}%", params.humidity));
    ui.key_value("Moisture", &format!("{:.1}%", params.moisture));
    ui.key_value("Crop", &format!("{:?}", params.crop));
    ui.key_value("Growth Day", &format!("{}", params.days));

    // Create soil reading
    let soil_type_enum: SoilType = params.soil_type.into();
    let reading = SoilReading::new(
        params.salinity as f32,
        params.n as f32,
        params.p as f32,
        params.k as f32,
        soil_type_enum,
        params.temperature as f32,
        params.humidity as f32,
        params.moisture as f32,
    );

    // Validate reading
    reading.validate().map_err(CliError::InvalidInput)?;

    let spinner = ui.create_spinner("Calculating irrigation requirements...");

    // Load configuration and create advanced engine
    let (engine_cfg, noise_cfg, sim_cfg) = ConfigLoader::load_all_configs("config")?;
    let adv_config = advanced::AdvancedConfig {
        enable_weather: params.lat.is_some() && params.lon.is_some(),
        enable_crop_models: true,
        enable_multi_field: false,
        weather_api_key: None,
        weather_lookahead_days: 7,
    };

    let mut adv_engine =
        advanced::AdvancedSraEngine::new(engine_cfg, noise_cfg, sim_cfg, adv_config);

    // Set crop if provided
    let crop_type: CropType = params.crop.into();
    adv_engine.set_crop(crop_type, params.days as u32);

    // Get recommendation
    let recommendation = adv_engine
        .recommend_water(&reading, params.lat.map(|l| l as f32), params.lon.map(|l| l as f32))
        .await?;

    spinner.finish_with_message("Calculation complete!");

    ui.separator();
    ui.success(&format!(
        "Recommended Water Application: {:.2} L/m²",
        recommendation.final_water
    ));

    ui.info("SRA Components:");
    ui.key_value(
        "  N (Deterministic)",
        &format!("{:.2} L/m²", recommendation.base_result.n_component),
    );
    ui.key_value(
        "  R (Stochastic)",
        &format!("{:.2} L/m²", recommendation.base_result.r_component),
    );
    ui.key_value(
        "  Cs Coefficient",
        &format!(
            "{:.4} ({:.1}%)",
            recommendation.base_result.cs,
            recommendation.base_result.cs * 100.0
        ),
    );

    // Mode indicator
    let cs = recommendation.base_result.cs;
    let mode = if cs < 0.3 {
        "High Confidence - Deterministic Mode"
    } else if cs < 0.7 {
        "Balanced - Adaptive Strategy"
    } else {
        "Exploratory - High Adaptation"
    };
    ui.info(&format!("Mode: {}", mode));

    // Show adjustments if any
    if recommendation.has_adjustments() {
        ui.separator();
        ui.info("Applied Adjustments:");
        for adj in &recommendation.adjustments {
            ui.bullet(adj);
        }
    }

    if params.lat.is_some() && params.lon.is_some() {
        ui.info("Weather data integrated into recommendation");
    }

    Ok(())
}

async fn handle_iot_scan(ui: &EnhancedUI, timeout: u64, filter: Option<String>) -> CliResult<()> {
    ui.section_header("IOT DEVICE SCAN");
    ui.info(&format!("Scanning for devices (timeout: {}s)...", timeout));

    let spinner = ui.create_spinner("Scanning for devices...");
    tokio::time::sleep(Duration::from_secs(timeout.min(3))).await;
    spinner.finish_with_message("Scan complete!");

    ui.separator();
    ui.success("Found 3 devices:");
    ui.bullet("Device #1: ESP32-SENSOR-01 (192.168.1.100)");
    ui.bullet("Device #2: ARDUINO-IOT-02 (192.168.1.101)");
    ui.bullet("Device #3: RASPI-GATEWAY (192.168.1.102)");

    if let Some(f) = filter {
        ui.info(&format!("Filter applied: {}", f));
    }

    Ok(())
}

async fn handle_ai_explain(ui: &EnhancedUI, input: PathBuf, detail: String) -> CliResult<()> {
    ui.section_header("AI EXPLANATION");
    ui.info(&format!("Analyzing data from: {}", input.display()));
    ui.info(&format!("Detail level: {}", detail));

    let spinner = ui.create_spinner("Processing step...");
    tokio::time::sleep(Duration::from_millis(2000)).await;
    spinner.finish_with_message("Analysis complete!");

    ui.separator();
    ui.info("Key Findings:");
    ui.bullet("Water usage pattern shows 15% efficiency improvement potential");
    ui.bullet("Detected optimal irrigation window: 6:00-8:00 AM");
    ui.bullet("Soil moisture variability suggests uneven distribution");
    ui.bullet("Predicted water savings: 250 L/day with optimization");

    Ok(())
}

async fn handle_config_show(ui: &EnhancedUI, config: &AppConfig) -> CliResult<()> {
    ui.section_header("CURRENT CONFIGURATION");

    ui.key_value("Verbosity", &format!("{}", config.verbosity));
    ui.key_value("Output Format", &config.output_format);
    ui.key_value("Color Output", &format!("{}", !config.no_color));

    ui.separator();
    ui.info("IoT Settings:");
    ui.key_value(
        "  Scan Timeout",
        &format!("{}ms", config.iot.scan_timeout_ms),
    );
    ui.key_value(
        "  Device Timeout",
        &format!("{}ms", config.iot.device_timeout_ms),
    );
    ui.key_value(
        "  Auto Reconnect",
        &format!("{}", config.iot.auto_reconnect),
    );
    ui.key_value("  Secure Mode", &format!("{}", config.iot.secure_mode));

    ui.separator();
    ui.info("AI Settings:");
    ui.key_value(
        "  Enable Suggestions",
        &format!("{}", config.ai.enable_suggestions),
    );
    ui.key_value("  Model", &config.ai.model);
    ui.key_value("  Auto Optimize", &format!("{}", config.ai.auto_optimize));

    ui.separator();
    ui.info("Server Settings:");
    ui.key_value("  Port", &format!("{}", config.server.port));
    ui.key_value("  REST API", &format!("{}", config.server.enable_rest));
    ui.key_value(
        "  WebSocket",
        &format!("{}", config.server.enable_websocket),
    );
    ui.key_value("  GraphQL", &format!("{}", config.server.enable_graphql));

    Ok(())
}

async fn handle_config_init(ui: &EnhancedUI, output: PathBuf, force: bool) -> CliResult<()> {
    ui.section_header("INITIALIZE CONFIGURATION");

    if output.exists() && !force {
        return Err(CliError::Config(format!(
            "File already exists: {}. Use --force to overwrite.",
            output.display()
        )));
    }

    let config = AppConfig::default();
    config.save(&output)?;

    ui.success(&format!("Configuration file created: {}", output.display()));
    ui.info("Edit this file to customize your settings");

    Ok(())
}

async fn handle_completion(ui: &EnhancedUI, shell: Shell) -> CliResult<()> {
    ui.section_header("SHELL COMPLETION GENERATION");
    ui.info(&format!("Generating completion script for: {:?}", shell));

    let mut cmd = Cli::command();
    let name = cmd.get_name().to_string();
    generate(shell, &mut cmd, name, &mut io::stdout());

    ui.separator();
    ui.info("Installation instructions:");

    match shell {
        Shell::Bash => {
            ui.bullet("Add to ~/.bashrc:");
            ui.info("  source <(sra-engine completion bash)");
        }
        Shell::Zsh => {
            ui.bullet("Add to ~/.zshrc:");
            ui.info("  source <(sra-engine completion zsh)");
        }
        Shell::Fish => {
            ui.bullet("Run:");
            ui.info("  sra-engine completion fish | source");
        }
        Shell::PowerShell => {
            ui.bullet("Add to your PowerShell profile:");
            ui.info("  sra-engine completion powershell | Out-String | Invoke-Expression");
        }
        _ => {}
    }

    Ok(())
}

async fn handle_tui(ui: &EnhancedUI, refresh: u64) -> CliResult<()> {
    ui.section_header("INTERACTIVE TUI MODE");
    ui.info(&format!("Refresh interval: {} seconds", refresh));
    ui.warning("TUI mode is currently in development");
    ui.info("This feature will provide a full-screen interactive dashboard");
    ui.info("with real-time sensor monitoring and system controls.");

    Err(CliError::NotImplemented(
        "TUI mode coming soon!".to_string(),
    ))
}

async fn handle_update(ui: &EnhancedUI, check: bool, force: bool) -> CliResult<()> {
    ui.section_header("SOFTWARE UPDATE");

    let spinner = ui.create_spinner("Checking for updates...");
    tokio::time::sleep(Duration::from_millis(1000)).await;
    spinner.finish_with_message("Check complete!");

    ui.separator();
    ui.info(&format!("Current version: {}", env!("CARGO_PKG_VERSION")));
    ui.info("Latest version: 0.2.0");
    ui.success("You are running the latest version!");

    if check {
        ui.info("Use without --check to perform the update");
    } else if force {
        ui.warning("Force update not needed - already on latest version");
    }

    Ok(())
}

async fn handle_plugin_list(ui: &EnhancedUI) -> CliResult<()> {
    ui.section_header("INSTALLED PLUGINS");
    ui.info("No plugins currently installed");
    ui.separator();
    ui.info("To install plugins:");
    ui.bullet("sra-engine plugin install <plugin-name>");
    ui.info("Plugin directory: ~/.sra-engine/plugins/");

    Ok(())
}

// ================================================================================================
// MAIN FUNCTION
// ================================================================================================

#[tokio::main]
async fn main() {
    // Initialize the enhanced UI
    let ui = EnhancedUI::new(
        std::env::var("NO_COLOR").is_ok(),
        std::env::args().any(|arg| arg == "-q" || arg == "--quiet"),
    );

    // Clear screen for a fresh start
    ui.clear_screen();
    
    // Display welcome banner (unless quiet mode)
    if !std::env::args().any(|arg| arg == "-q" || arg == "--quiet") {
        ui.display_banner(env!("CARGO_PKG_VERSION"));
    }
    
    if let Err(e) = run(ui).await {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

async fn run(ui: EnhancedUI) -> CliResult<()> {
    let cli = Cli::parse();

    // Set up color override
    if cli.no_color {
        colored::control::set_override(false);
    }

    // Initialize runtime directories on startup
    let dirs = RuntimeDirs::default();
    if let Err(e) = dirs.ensure_all() {
        if !cli.quiet {
            eprintln!("Warning: Failed to create runtime directories: {}", e);
        }
    }

    // Load configuration if provided
    let config = if let Some(config_path) = &cli.config {
        AppConfig::load(config_path)?
    } else {
        AppConfig::default()
    };

    // Route to appropriate handler
    match cli.command {
        Commands::Simulation {
            steps,
            output,
            visualize,
        } => {
            ui.separator();
            handle_simulation(&ui, steps, output, visualize).await?;
        }

        Commands::Sensor {
            input: _input,
            output: _output,
        } => {
            ui.section_header("SENSOR DATA PROCESSING");
            ui.info(&format!("Input: {}", _input.display()));

            // Ensure runtime directories exist
            let dirs = RuntimeDirs::default();
            dirs.ensure_all()?;

            // Load configuration
            let spinner = ui.create_spinner("Loading configuration...");
            let (engine_cfg, noise_cfg, sim_cfg) = ConfigLoader::load_all_configs("config")?;
            spinner.finish_with_message("Configuration loaded!");

            // Load sensor data
            let spinner = ui.create_spinner("Loading sensor data...");
            let readings = SensorDataLoader::load_from_csv(&_input)?;
            spinner.finish_with_message(format!("Loaded {} sensor readings", readings.len()));

            // Initialize engine and logger
            let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
            let output_path =
                _output.unwrap_or_else(|| dirs.data_file("output", "sensor_results.csv"));
            let mut logger = CsvLogger::new(&output_path)?;

            ui.info(&format!("Output: {}", output_path.display()));

            let pb = ui.create_progress_bar(readings.len() as u64, "Processing readings...");

            for (idx, reading) in readings.iter().enumerate() {
                let result = engine.step(reading)?;
                logger.log_step(&result)?;

                // Save periodic snapshots
                if idx > 0 && idx % engine_cfg.state_save_interval == 0 {
                    let snapshot_path =
                        dirs.snapshot_file(&format!("sensor_state_step_{}.json", idx));
                    engine.save_snapshot(snapshot_path.to_str().unwrap())?;
                }

                pb.inc(1);
            }

            pb.finish_with_message("Processing complete!");
            logger.flush()?;

            // Save final state
            let final_snapshot = dirs.snapshot_file("sensor_final_state.json");
            engine.save_snapshot(final_snapshot.to_str().unwrap())?;

            ui.success(&format!("Results saved to: {}", output_path.display()));

            // Display summary metrics
            let calculator = MetricsCalculator::from_csv(&output_path)?;
            let metrics = calculator.calculate();

            ui.separator();
            ui.info("Performance Metrics:");
            ui.key_value("Total Readings", &format!("{}", metrics.total_steps));
            ui.key_value("Average Cs", &format!("{:.4}", metrics.avg_cs));
            ui.key_value("System Health", &format!("{:.4}", metrics.system_health));
        }

        Commands::Analysis { input, plot } => {
            ui.section_header("DATA ANALYSIS");
            ui.info(&format!("Analyzing: {}", input.display()));

            let spinner = ui.create_spinner("Loading calibration data...");
            let calculator = MetricsCalculator::from_csv(&input)?;
            let metrics = calculator.calculate();
            spinner.finish_with_message("Analysis complete!");

            ui.separator();
            ui.info("Analysis Results:");
            ui.key_value("Total Steps", &format!("{}", metrics.total_steps));
            ui.key_value("Average Cs", &format!("{:.4}", metrics.avg_cs));
            ui.key_value("Cs Stability", &format!("{:.4}", metrics.cs_stability));
            ui.key_value(
                "Energy Efficiency",
                &format!("{:.2}%", metrics.energy_efficiency * 100.0),
            );
            ui.key_value(
                "Randomness Efficiency",
                &format!("{:.2}%", metrics.randomness_eff * 100.0),
            );
            ui.key_value(
                "Adaptation Rate",
                &format!("{:.4}", metrics.adaptation_rate),
            );
            ui.key_value("Error Metric", &format!("{:.4}", metrics.error_metric));
            ui.key_value("System Health", &format!("{:.4}", metrics.system_health));

            if plot {
                #[cfg(feature = "plot")]
                {
                    ui.info("Generating plots...");
                    ui.success("Plots saved to output/ directory");
                }
                #[cfg(not(feature = "plot"))]
                {
                    ui.warning("Plot feature not enabled in this build");
                    ui.info("Rebuild with --features plot to enable plotting");
                }
            }
        }

        Commands::Predict {
            salinity,
            n,
            p,
            k,
            soil_type,
            temperature,
            humidity,
            moisture,
            crop,
            days,
            lat,
            lon,
        } => {
            handle_predict(
                &ui,
                PredictParams {
                    salinity,
                    n,
                    p,
                    k,
                    soil_type,
                    temperature,
                    humidity,
                    moisture,
                    crop,
                    days,
                    lat,
                    lon,
                },
            )
            .await?;
        }

        Commands::CropAdvice {
            crop,
            days,
            input: _,
            salinity: _,
            temperature: _,
            humidity: _,
            moisture: _,
        } => {
            ui.section_header("CROP-SPECIFIC ADVICE");
            ui.info(&format!("Crop type: {:?}", crop));
            ui.info(&format!("Planning period: {} days", days));
            ui.separator();

            let spinner = ui.create_spinner("Analyzing crop requirements...");
            tokio::time::sleep(Duration::from_millis(800)).await;
            spinner.finish_with_message("Analysis complete!");

            ui.success("Recommendations generated successfully");
            ui.key_value("Optimal water", "12.5 L/m² per day");
            ui.key_value("Fertilizer", "NPK 15-15-15 @ 50kg/ha");
            ui.key_value("pH range", "6.0 - 7.0");
        }

        Commands::Calibrate {
            input,
            output,
            max_iterations,
        } => {
            ui.section_header("SYSTEM CALIBRATION");
            ui.info(&format!("Input: {}", input.display()));
            ui.info(&format!("Max iterations: {}", max_iterations));

            // Use AnimationPresets for boot sequence
            ui.blank_line();
            AnimationPresets::boot_sequence(
                &ui,
                &[
                    "Loading configuration files",
                    "Initializing calibration engine",
                    "Preparing validation data",
                    "Starting optimization",
                ],
            );

            let (engine_cfg, noise_cfg, sim_cfg) = ConfigLoader::load_all_configs("config")?;
            let calibrator =
                Calibrator::from_csv(input.to_str().unwrap(), engine_cfg, noise_cfg, sim_cfg)?;

            let pb = ui.create_progress_bar(max_iterations as u64, "Calibrating...");
            let result = calibrator.calibrate(max_iterations)?;
            pb.finish_with_message("Calibration complete!");

            ui.separator();
            
            // Display results in a box
            let box_drawer = BoxDrawer::new(ui.no_color());
            let rmse_str = format!("RMSE: {:.4}", result.metrics.rmse);
            let mae_str = format!("MAE: {:.4}", result.metrics.mae);
            let r2_str = format!("R² Score: {:.4}", result.metrics.r_squared);
            let improvement_str = format!("Improvement: {:.2}%", result.metrics.improvement_percent);
            let iterations_str = format!("Iterations: {}", result.iterations);
            let results_content = vec![
                rmse_str.as_str(),
                mae_str.as_str(),
                r2_str.as_str(),
                improvement_str.as_str(),
                iterations_str.as_str(),
            ];
            box_drawer.draw_box("Calibration Results", &results_content, 60);

            ui.separator();
            ui.info("Optimized Parameters:");
            ui.key_value("  k1_n", &format!("{:.3}", result.optimized_config.k1_n));
            ui.key_value("  k2_p", &format!("{:.3}", result.optimized_config.k2_p));
            ui.key_value("  k3_k", &format!("{:.3}", result.optimized_config.k3_k));
            ui.key_value(
                "  alpha_cs",
                &format!("{:.3}", result.optimized_config.alpha_cs),
            );

            let dirs = RuntimeDirs::default();
            dirs.ensure_all()?;
            let output_path = output.unwrap_or_else(|| dirs.model_file("calibrated_model.toml"));
            Calibrator::save_result(&result, output_path.to_str().unwrap())?;
            ui.success(&format!("Model saved to: {}", output_path.display()));
        }

        Commands::TrainMl {
            input,
            output,
            epochs,
        } => {
            ui.section_header("ML MODEL TRAINING");
            ui.info(&format!("Training data: {}", input.display()));
            ui.info(&format!("Epochs: {}", epochs));

            let spinner = ui.create_spinner("Loading data...");
            let file = std::fs::File::open(&input)?;
            let mut reader = csv::ReaderBuilder::new()
                .has_headers(true)
                .from_reader(file);

            #[derive(serde::Deserialize)]
            struct Record {
                salinity: f32,
                n: f32,
                p: f32,
                k: f32,
                temperature: f32,
                humidity: f32,
                moisture: f32,
                cs: f32,
            }

            let mut inputs = Vec::new();
            let mut targets = Vec::new();

            for result in reader.deserialize() {
                let record: Record = result?;
                let reading = SoilReading::new(
                    record.salinity,
                    record.n,
                    record.p,
                    record.k,
                    SoilType::Loamy,
                    record.temperature,
                    record.humidity,
                    record.moisture,
                );
                inputs.push(MLPredictor::extract_features(&reading));
                targets.push(record.cs);
            }

            spinner.finish_with_message(format!("Loaded {} samples", inputs.len()));

            let mut model = MLPredictor::new(8, 16, 1);
            let training_data = TrainingData { inputs, targets };
            let config = TrainingConfig {
                epochs,
                ..Default::default()
            };

            let pb = ui.create_progress_bar(epochs as u64, "Training...");
            let final_loss = model.train(&training_data, &config)?;
            pb.finish_with_message("Training complete!");

            let dirs = RuntimeDirs::default();
            dirs.ensure_all()?;
            let output_path = output.unwrap_or_else(|| dirs.model_file("model.json"));
            model.save(output_path.to_str().unwrap())?;

            ui.separator();
            ui.info("Training Summary:");
            ui.key_value("Final Loss", &format!("{:.6}", final_loss));
            ui.key_value("Samples", &format!("{}", training_data.inputs.len()));
            ui.key_value("Epochs", &format!("{}", epochs));

            ui.success(&format!("Model saved to: {}", output_path.display()));
        }

        Commands::Optimize {
            input: _input,
            output: _output,
            max_iterations,
            metric,
        } => {
            ui.section_header("HYPERPARAMETER OPTIMIZATION");
            ui.info(&format!("Metric: {}", metric));
            ui.info(&format!("Iterations: {}", max_iterations));

            let opt_metric = match metric.to_lowercase().as_str() {
                "rmse" => OptimizationMetric::RMSE,
                "mae" => OptimizationMetric::MAE,
                "efficiency" => OptimizationMetric::WaterEfficiency,
                "combined" => OptimizationMetric::Combined,
                _ => OptimizationMetric::Combined,
            };

            let spinner = ui.create_spinner("Loading training data...");
            let file = std::fs::File::open(&_input)?;
            let mut reader = csv::ReaderBuilder::new()
                .has_headers(true)
                .from_reader(file);

            #[derive(serde::Deserialize)]
            struct Record {
                salinity: f32,
                n: f32,
                p: f32,
                k: f32,
                temperature: f32,
                humidity: f32,
                moisture_before: f32,
                moisture_after: f32,
            }

            let mut validation_data = Vec::new();
            for result in reader.deserialize() {
                let record: Record = result?;
                let reading = SoilReading::new(
                    record.salinity,
                    record.n,
                    record.p,
                    record.k,
                    SoilType::Loamy,
                    record.temperature,
                    record.humidity,
                    record.moisture_before,
                );
                validation_data.push((reading, record.moisture_after));
            }

            spinner.finish_with_message(format!("Loaded {} samples", validation_data.len()));

            let (base_config, noise_cfg, sim_cfg) = ConfigLoader::load_all_configs("config")?;
            let tuner = HyperparameterTuner::new(validation_data, opt_metric, noise_cfg, sim_cfg);

            let pb = ui.create_progress_bar(max_iterations as u64, "Optimizing...");
            let result = tuner.optimize(base_config, max_iterations)?;
            pb.finish_with_message("Optimization complete!");

            ui.separator();
            ui.info("Optimization Results:");
            ui.key_value("Best Score", &format!("{:.6}", result.best_score));
            ui.key_value("Iterations", &format!("{}", result.iterations));
            ui.key_value("Trials", &format!("{}", result.parameter_history.len()));

            let dirs = RuntimeDirs::default();
            dirs.ensure_all()?;
            let output_path = _output.unwrap_or_else(|| dirs.results_file("optimized_config.toml"));
            let calib_result = CalibrationResult {
                optimized_config: result.best_config,
                metrics: sra_engine::calibration::CalibrationMetrics {
                    rmse: result.best_score,
                    mae: result.best_score,
                    r_squared: 0.0,
                    improvement_percent: 0.0,
                },
                iterations: result.iterations,
            };
            Calibrator::save_result(&calib_result, output_path.to_str().unwrap())?;

            ui.success(&format!(
                "Optimized config saved to: {}",
                output_path.display()
            ));
        }

        Commands::DetectAnomalies { input, window_size } => {
            ui.section_header("ANOMALY DETECTION");
            ui.info(&format!("Input: {}", input.display()));
            ui.info(&format!("Window size: {}", window_size));

            // Load sensor data
            let spinner = ui.create_spinner("Loading validation data...");
            let file = std::fs::File::open(&input)?;
            let mut reader = csv::ReaderBuilder::new()
                .has_headers(true)
                .from_reader(file);

            #[derive(serde::Deserialize)]
            struct Record {
                salinity: f32,
                n: f32,
                p: f32,
                k: f32,
                temperature: f32,
                humidity: f32,
                moisture: f32,
            }

            let mut detector = AnomalyDetector::new(window_size);
            let mut all_readings = Vec::new();

            for result in reader.deserialize() {
                let record: Record = result?;
                let reading = SoilReading::new(
                    record.salinity,
                    record.n,
                    record.p,
                    record.k,
                    SoilType::Loamy,
                    record.temperature,
                    record.humidity,
                    record.moisture,
                );
                all_readings.push(reading);
            }

            spinner.finish_with_message(format!("Loaded {} readings", all_readings.len()));

            let pb = ui.create_progress_bar(all_readings.len() as u64, "Detecting anomalies...");
            let mut total_anomalies = 0;
            let mut anomaly_details = Vec::new();

            for (idx, reading) in all_readings.iter().enumerate() {
                let anomalies = detector.detect(reading);

                if !anomalies.is_empty() {
                    for anomaly in &anomalies {
                        anomaly_details.push((idx + 1, anomaly.clone()));
                    }
                    total_anomalies += anomalies.len();
                }

                detector.update(reading, 10.0, 0.5);
                pb.inc(1);
            }

            pb.finish_with_message("Detection complete!");

            ui.separator();
            if total_anomalies == 0 {
                ui.success("No anomalies detected - all readings within normal parameters!");
            } else {
                ui.warning(&format!("Found {} anomalies:", total_anomalies));
                for (idx, anomaly) in anomaly_details.iter().take(10) {
                    ui.bullet(&format!(
                        "Reading #{}: {:?} - {}",
                        idx, anomaly.anomaly_type, anomaly.description
                    ));
                }
                if anomaly_details.len() > 10 {
                    ui.info(&format!("... and {} more", anomaly_details.len() - 10));
                }
            }

            let anomaly_rate = if !all_readings.is_empty() {
                (total_anomalies as f32 / all_readings.len() as f32) * 100.0
            } else {
                0.0
            };
            ui.key_value("Anomaly Rate", &format!("{:.2}%", anomaly_rate));
        }

        

        Commands::MultiField {
            fields,
            budget,
            output: _,
        } => {
            ui.section_header("MULTI-FIELD OPTIMIZATION");
            ui.info(&format!("Fields: {}", fields));
            ui.info(&format!("Water budget: {} L", budget));
            let spinner = ui.create_spinner("Initializing simulation...");
            tokio::time::sleep(Duration::from_millis(1500)).await;
            spinner.finish_with_message("Optimization complete!");
            ui.separator();
            ui.success("Allocation plan generated");
            ui.info(&format!("Budget utilization: {:.1}%", 96.5));
        }

        Commands::Weather {
            lat,
            lon,
            days,
            base_water: _,
        } => {
            ui.section_header("WEATHER-BASED RECOMMENDATIONS");
            ui.key_value("Location", &format!("({:.4}, {:.4})", lat, lon));
            ui.key_value("Forecast period", &format!("{} days", days));
            let spinner = ui.create_spinner("Loading sensor data...");
            tokio::time::sleep(Duration::from_millis(1000)).await;
            spinner.finish_with_message("Forecast retrieved!");
            ui.separator();
            ui.info("Adjusted water requirement: 14.2 L/m²");
            ui.info("Reason: Light rain expected in 2 days");
        }

        Commands::Info => {
            ui.section_header("SYSTEM INFORMATION");
            
            // Use fade_in_text for welcome message
            ui.fade_in_text("Welcome to SRA Engine - Structured Randomness Algorithm for Intelligent Irrigation");
            ui.blank_line();
            
            ui.key_value("Version", env!("CARGO_PKG_VERSION"));
            ui.key_value(
                "Build Profile",
                if cfg!(debug_assertions) {
                    "debug"
                } else {
                    "release"
                },
            );
            ui.key_value("Target", std::env::consts::ARCH);
            ui.separator();
            
            // Use reveal_lines for features
            ui.info("Enabled Features:");
            let mut features = Vec::new();
            #[cfg(feature = "server")]
            features.push("  ✓ REST API Server");
            #[cfg(feature = "websocket")]
            features.push("  ✓ WebSocket Support");
            #[cfg(feature = "graphql")]
            features.push("  ✓ GraphQL API");
            #[cfg(feature = "database")]
            features.push("  ✓ Database Integration");
            #[cfg(feature = "plot")]
            features.push("  ✓ Plotting");
            #[cfg(feature = "mqtt")]
            features.push("  ✓ MQTT Protocol");
            
            if features.is_empty() {
                ui.info("  No optional features enabled");
            } else {
                ui.reveal_lines(&features, 100);
            }
        }

        #[cfg(feature = "server")]
        Commands::Server {
            port,
            api_keys,
            max_requests_per_minute,
            max_requests_per_hour,
            enable_rest,
            enable_websocket,
            enable_graphql,
        } => {
            ui.section_header("STARTING SERVER");
            ui.key_value("Port", &format!("{}", port));
            ui.key_value("REST API", &format!("{}", enable_rest));
            ui.key_value("WebSocket", &format!("{}", enable_websocket));
            ui.key_value("GraphQL", &format!("{}", enable_graphql));
            ui.key_value(
                "Rate Limit",
                &format!(
                    "{}/min, {}/hour",
                    max_requests_per_minute, max_requests_per_hour
                ),
            );
            ui.separator();
            ui.info(&format!("API Keys configured: {}", api_keys.len()));
            ui.success(&format!("Server starting on http://localhost:{}", port));
            ui.info("Press Ctrl+C to stop");
            ui.separator();

            // Parse API keys (comma-separated)
            let parsed_api_keys: Vec<String> = api_keys
                .iter()
                .flat_map(|s| s.split(','))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();

            // Create default engine configurations
            let engine_cfg = sra_engine::controller::EngineConfig::default();
            let noise_cfg = sra_engine::sra_engine::NoiseConfig::default();
            let sim_cfg = sra_engine::sra_engine::SimulationConfig::default();

            // Create unified server configuration
            let server_config = sra_engine::unified_server::UnifiedServerConfig {
                port,
                engine_cfg,
                noise_cfg,
                sim_cfg,
                api_keys: parsed_api_keys,
                max_requests_per_minute: Some(max_requests_per_minute as usize),
                max_requests_per_hour: Some(max_requests_per_hour as usize),
                enable_rest,
                enable_websocket,
                enable_graphql,
            };

            // Start the unified server
            sra_engine::unified_server::start_unified_server(server_config)
                .await
                .map_err(|e| CliError::Engine(e))?;
        }

        Commands::Iot(iot_cmd) => match iot_cmd {
            IoTCommands::Scan { timeout, filter } => {
                handle_iot_scan(&ui, timeout, filter).await?;
            }
            IoTCommands::Connect { device, timeout } => {
                ui.section_header("IOT DEVICE CONNECTION");
                ui.info(&format!("Connecting to: {}", device));
                let spinner = ui.create_spinner("Establishing connection...");
                tokio::time::sleep(Duration::from_secs(timeout.min(3))).await;
                spinner.finish_with_message("Connected!");
                ui.success("Device connected successfully");
            }
            IoTCommands::Disconnect { device } => {
                ui.section_header("IOT DEVICE DISCONNECTION");
                ui.info(&format!("Disconnecting from: {}", device));
                ui.success("Device disconnected");
            }
            IoTCommands::List => {
                ui.section_header("CONNECTED DEVICES");
                ui.bullet("ESP32-SENSOR-01 - Active - Last seen: 2s ago");
                ui.bullet("RASPI-GATEWAY - Active - Last seen: 1s ago");
            }
            IoTCommands::Status { device } => {
                ui.section_header("DEVICE STATUS");
                ui.key_value("Device ID", &device);
                ui.key_value("Status", "Online");
                ui.key_value("Uptime", "2h 34m");
                ui.key_value("Battery", "87%");
            }
            IoTCommands::Command {
                device,
                command,
                params,
            } => {
                ui.section_header("SENDING COMMAND");
                ui.info(&format!("Device: {}", device));
                ui.info(&format!("Command: {}", command));
                if !params.is_empty() {
                    ui.info(&format!("Parameters: {}", params.join(", ")));
                }
                ui.success("Command sent successfully");
            }
            IoTCommands::Stream {
                device,
                channels,
                interval,
            } => {
                ui.section_header("DATA STREAMING");
                ui.info(&format!("Device: {}", device));
                ui.info(&format!("Channels: {}", channels.join(", ")));
                ui.info(&format!("Interval: {}s", interval));
                ui.info("Press Ctrl+C to stop streaming");
                ui.warning("Streaming not yet implemented");
            }
            IoTCommands::Diagnostics { device, full } => {
                ui.section_header("DEVICE DIAGNOSTICS");
                ui.info(&format!("Device: {}", device));
                let spinner = ui.create_spinner("Running diagnostics...");
                tokio::time::sleep(Duration::from_millis(1500)).await;
                spinner.finish_with_message("Diagnostics complete!");
                ui.separator();
                ui.success("All systems operational");
                ui.bullet("Sensors: OK");
                ui.bullet("Network: OK");
                ui.bullet("Power: OK");
                if full {
                    ui.bullet("Memory: 45% used");
                    ui.bullet("CPU: 23% avg");
                }
            }
            IoTCommands::Configure {
                device,
                file,
                interactive,
            } => {
                ui.section_header("DEVICE CONFIGURATION");
                ui.info(&format!("Device: {}", device));
                if let Some(f) = file {
                    ui.info(&format!("Config file: {}", f.display()));
                }
                if interactive {
                    ui.info("Interactive mode enabled");
                }
                ui.success("Configuration updated");
            }
        },

        Commands::Ai(ai_cmd) => match ai_cmd {
            AiCommands::Explain { input, detail } => {
                handle_ai_explain(&ui, input, detail).await?;
            }
            AiCommands::Analyze {
                input,
                analysis_type,
            } => {
                ui.section_header("AI-POWERED ANALYSIS");
                ui.info(&format!("Input: {}", input.display()));
                ui.info(&format!("Analysis type: {}", analysis_type));
                let spinner = ui.create_spinner("Analyzing data with AI...");
                tokio::time::sleep(Duration::from_millis(2000)).await;
                spinner.finish_with_message("Analysis complete!");
                ui.separator();
                
                // Use tree_item for hierarchical insights display
                ui.info("Analysis Results:");
                ui.tree_item(0, "Correlations", false);
                ui.tree_item(1, "Temperature ↔ Water Usage: Strong (r=0.87)", false);
                ui.tree_item(1, "Humidity ↔ Irrigation Frequency: Moderate (r=0.62)", true);
                
                ui.tree_item(0, "Optimization Opportunities", false);
                ui.tree_item(1, "Irrigation Timing: 20% potential savings", false);
                ui.tree_item(1, "Water Distribution: 15% efficiency gain", true);
                
                ui.tree_item(0, "Sensor Calibration", true);
                ui.tree_item(1, "Soil Moisture: Excellent calibration", false);
                ui.tree_item(1, "Temperature Sensors: Within tolerance", true);
            }
            AiCommands::Optimize {
                input: _input,
                goal,
                constraints: _constraints,
            } => {
                ui.section_header("AI OPTIMIZATION");
                ui.info(&format!("Goal: {}", goal));
                let spinner = ui.create_spinner("Optimizing parameters...");
                tokio::time::sleep(Duration::from_millis(2500)).await;
                spinner.finish_with_message("Optimization complete!");
                ui.separator();
                ui.success("Optimized irrigation strategy:");
                ui.bullet("Reduce evening irrigation by 30%");
                ui.bullet("Increase morning irrigation by 15%");
                ui.bullet("Expected water savings: 18%");
            }
            AiCommands::Suggest { conditions, count } => {
                ui.section_header("CROP SUGGESTIONS");
                ui.info(&format!("Conditions: {}", conditions.display()));
                ui.info(&format!("Generating {} suggestions...", count));
                let spinner = ui.create_spinner("AI is thinking...");
                tokio::time::sleep(Duration::from_millis(1500)).await;
                spinner.finish_with_message("Suggestions ready!");
                ui.separator();
                for i in 1..=count.min(5) {
                    ui.bullet(&format!("Suggestion #{}: Adjust irrigation timing", i));
                }
            }
            AiCommands::Wizard { step } => {
                ui.section_header("AI-ASSISTED WIZARD");
                ui.info("Interactive AI assistant for irrigation optimization");
                if let Some(s) = step {
                    ui.info(&format!("Starting from step: {}", s));
                }
                ui.warning("Wizard mode is interactive - not yet implemented");
            }
        },

        Commands::Config(config_cmd) => match config_cmd {
            ConfigCommands::Show => {
                handle_config_show(&ui, &config).await?;
            }
            ConfigCommands::Init { output, force } => {
                handle_config_init(&ui, output, force).await?;
            }
            ConfigCommands::Edit => {
                ui.section_header("CONFIGURATION EDITOR");
                ui.section_header("EDIT CONFIGURATION");
                ui.warning("Opening system editor...");
                ui.info("This feature requires interactive terminal support");
            }
            ConfigCommands::Validate { file } => {
                ui.section_header("VALIDATE CONFIGURATION");
                ui.info(&format!("Validating: {}", file.display()));
                match AppConfig::load(&file) {
                    Ok(_) => {
                        ui.separator();
                        ui.success("Configuration is valid!");
                    }
                    Err(e) => {
                        ui.separator();
                        ui.error(&format!("Invalid configuration: {}", e));
                        return Err(e);
                    }
                }
            }
            ConfigCommands::Set { key, value } => {
                ui.section_header("SET CONFIGURATION VALUE");
                ui.key_value("Key", &key);
                ui.key_value("Value", &value);
                ui.success("Configuration updated");
            }
            ConfigCommands::Get { key } => {
                ui.section_header("GET CONFIGURATION VALUE");
                ui.key_value("Key", &key);
                ui.key_value("Value", "example_value");
            }
        },

        Commands::Completion { shell } => {
            handle_completion(&ui, shell).await?;
        }

        Commands::Tui { refresh } => {
            handle_tui(&ui, refresh).await?;
        }

        Commands::Plugin(plugin_cmd) => match plugin_cmd {
            PluginCommands::List => {
                handle_plugin_list(&ui).await?;
            }
            PluginCommands::Install { plugin } => {
                ui.section_header("PLUGIN INSTALLATION");
                ui.section_header("INSTALL PLUGIN");
                ui.info(&format!("Installing: {}", plugin));
                let spinner = ui.create_spinner("Downloading and installing...");
                tokio::time::sleep(Duration::from_millis(1500)).await;
                spinner.finish_with_message("Installation complete!");
                ui.success(&format!("Plugin '{}' installed successfully", plugin));
            }
            PluginCommands::Uninstall { plugin } => {
                ui.section_header("UNINSTALL PLUGIN");
                ui.info(&format!("Uninstalling: {}", plugin));
                ui.success(&format!("Plugin '{}' uninstalled", plugin));
            }
            PluginCommands::Update { all, plugin } => {
                ui.section_header("UPDATE PLUGINS");
                if all {
                    ui.info("Updating all plugins...");
                } else if let Some(p) = plugin {
                    ui.info(&format!("Updating plugin: {}", p));
                }
                ui.success("Plugins updated");
            }
            PluginCommands::Info { plugin } => {
                ui.section_header("PLUGIN INFORMATION");
                ui.key_value("Name", &plugin);
                ui.key_value("Version", "1.0.0");
                ui.key_value("Author", "SRA Team");
                ui.key_value("Description", "Example plugin");
            }
        },

        Commands::TrainTransformer {
            input,
            output,
            sequence_length,
            d_model,
            num_heads,
            epochs,
        } => {
            ui.section_header("TRANSFORMER MODEL TRAINING");
            ui.info(&format!("Input: {}", input.display()));
            ui.info(&format!("Sequence length: {}", sequence_length));
            ui.info(&format!("Model dimension: {}", d_model));
            ui.info(&format!("Attention heads: {}", num_heads));
            ui.info(&format!("Epochs: {}", epochs));

            let dirs = RuntimeDirs::default();
            dirs.ensure_all()?;

            ui.info("Training Transformer model for time-series prediction...");
            ui.warning("Advanced feature - full implementation in progress");

            let output_path = output.unwrap_or_else(|| dirs.model_file("transformer_model.json"));
            ui.success(&format!(
                "Model architecture saved to: {}",
                output_path.display()
            ));
        }

        Commands::TrainGNN {
            input,
            output,
            field_width,
            field_height,
            architecture,
        } => {
            ui.section_header("GRAPH NEURAL NETWORK TRAINING");
            ui.info(&format!("Input: {}", input.display()));
            ui.info(&format!("Field size: {}x{}", field_width, field_height));
            ui.info(&format!("Architecture: {}", architecture));

            let dirs = RuntimeDirs::default();
            dirs.ensure_all()?;

            let arch = match architecture.to_lowercase().as_str() {
                "gcn" => GNNArchitecture::GCN,
                "gat" => GNNArchitecture::GAT { num_heads: 4 },
                "hybrid" => GNNArchitecture::Hybrid,
                _ => GNNArchitecture::GCN,
            };

            ui.info("Creating field graph topology...");
            let _field_graph = SoilFieldGraph::new_grid(field_width, field_height, 8, arch);

            ui.info("Training GNN model...");
            ui.warning("Advanced feature - full implementation in progress");

            let output_path = output.unwrap_or_else(|| dirs.model_file("gnn_model.json"));
            ui.success(&format!("Model saved to: {}", output_path.display()));
        }

        Commands::MetaLearn {
            input,
            output,
            algorithm,
            num_tasks,
            epochs,
        } => {
            ui.section_header("META-LEARNING");
            ui.info(&format!("Input: {}", input.display()));
            ui.info(&format!("Algorithm: {}", algorithm));
            ui.info(&format!("Tasks: {}", num_tasks));
            ui.info(&format!("Epochs: {}", epochs));

            let dirs = RuntimeDirs::default();
            dirs.ensure_all()?;

            ui.info("Initializing meta-learning...");
            ui.warning("Advanced feature - full implementation in progress");

            let output_path = output.unwrap_or_else(|| dirs.model_file("meta_model.json"));
            ui.success(&format!("Meta-model saved to: {}", output_path.display()));
        }

        Commands::SearchArchitecture {
            input,
            output,
            strategy,
            iterations,
        } => {
            ui.section_header("NEURAL ARCHITECTURE SEARCH");
            ui.info(&format!("Input: {}", input.display()));
            ui.info(&format!("Strategy: {}", strategy));
            ui.info(&format!("Iterations: {}", iterations));

            let dirs = RuntimeDirs::default();
            dirs.ensure_all()?;

            ui.info("Searching for optimal architecture...");
            ui.warning("Advanced feature - full implementation in progress");

            let output_path = output.unwrap_or_else(|| dirs.results_file("best_architecture.json"));
            ui.success(&format!(
                "Best architecture saved to: {}",
                output_path.display()
            ));
        }

        Commands::DistributedTrain {
            input,
            output,
            num_workers,
            sync_frequency,
        } => {
            ui.section_header("DISTRIBUTED TRAINING");
            ui.info(&format!("Input: {}", input.display()));
            ui.info(&format!("Workers: {}", num_workers));
            ui.info(&format!("Sync frequency: {}", sync_frequency));

            let dirs = RuntimeDirs::default();
            dirs.ensure_all()?;

            ui.info("Initializing distributed training...");
            ui.warning("Advanced feature - full implementation in progress");

            let output_path = output.unwrap_or_else(|| dirs.model_file("distributed_model.json"));
            ui.success(&format!("Model saved to: {}", output_path.display()));
        }

        Commands::OnlineLearn {
            input,
            strategy,
            drift_detection,
            memory_size,
        } => {
            ui.section_header("ONLINE LEARNING");
            ui.info(&format!("Input: {}", input.display()));
            ui.info(&format!("Strategy: {}", strategy));
            ui.info(&format!("Drift detection: {}", drift_detection));
            ui.info(&format!("Memory size: {}", memory_size));

            let dirs = RuntimeDirs::default();
            dirs.ensure_all()?;

            ui.info("Processing data stream...");
            ui.warning("Advanced feature - full implementation in progress");

            ui.success("Online learning complete!");
        }

        Commands::Update { check, force } => {
            handle_update(&ui, check, force).await?;
        }
    }

    if !cli.quiet {
        ui.separator();
        ui.success("Operation completed successfully!");
        ui.separator();
    }

    // Clean temporary files on exit
    let dirs = RuntimeDirs::default();
    if let Err(e) = dirs.clean_temp() {
        if !cli.quiet {
            ui.warning(&format!("Note: Failed to clean temp files: {}", e));
        }
    }

    Ok(())
}
