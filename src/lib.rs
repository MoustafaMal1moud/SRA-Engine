// Allow clippy warnings that are common in ML code and don't represent actual issues
#![allow(clippy::needless_range_loop)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::excessive_precision)]
#![allow(clippy::manual_range_contains)]
#![allow(clippy::ptr_arg)]

// Core modules
pub mod calibration;
pub mod controller;
pub mod error;
pub mod io;
pub mod logger;
pub mod metrics;
pub mod ml;
pub mod sensors;
pub mod sim;
pub mod soil_data;
pub mod soil_physics;
pub mod sra_engine;

// Advanced features module
pub mod advanced;

// Optional feature modules
#[cfg(feature = "server")]
pub mod rest_server;

#[cfg(feature = "websocket")]
pub mod websocket_server;

#[cfg(feature = "graphql")]
pub mod graphql_server;

#[cfg(any(feature = "server", feature = "websocket", feature = "graphql"))]
pub mod unified_server;

#[cfg(feature = "database")]
pub mod database;

// Re-export commonly used types
pub use calibration::{CalibrationData, CalibrationResult, Calibrator};
pub use controller::{AdaptiveController, EngineConfig};
pub use error::{Result, SraError};
pub use logger::CsvLogger;
pub use metrics::{MetricsCalculator, SystemMetrics};
pub use ml::{
    Anomaly, AnomalyDetector, AnomalyType, HyperparameterTuner, MLPredictor, OptimizationMetric,
    TrainingConfig, TrainingData,
};
pub use sensors::{MockSensor, SensorInterface, SensorManager};
pub use sim::SimulationGenerator;
pub use soil_data::{SoilReading, SoilType};
pub use soil_physics::SoilPhysicsModel;
pub use sra_engine::{NoiseConfig, SimulationConfig, SraEngine, StepResult};

// Re-export advanced features
pub use advanced::{
    weather_aware_recommendation, CropModel, CropType, CropWaterRequirements, DayForecast, Field,
    GrowthStage, MultiFieldOptimizer, OptimizationResult, WaterAdjustment, WaterAllocation,
    WeatherForecast, WeatherService,
};

/// Library version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Library name
pub const NAME: &str = "SRA Engine";

/// Full library description
pub const DESCRIPTION: &str =
    "Structured Randomness Algorithm (Napoleon Algorithm) for Intelligent Irrigation - \
     A production-ready adaptive control system bridging deterministic soil analysis \
     with structured stochastic variation.";

/// Get library information
pub fn info() -> LibraryInfo {
    LibraryInfo {
        name: NAME,
        version: VERSION,
        description: DESCRIPTION,
        features: get_enabled_features(),
    }
}

/// Library information structure
#[derive(Debug, Clone)]
pub struct LibraryInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
    pub features: Vec<&'static str>,
}

/// Get list of enabled features
fn get_enabled_features() -> Vec<&'static str> {
    let mut features = vec!["core"];

    #[cfg(feature = "server")]
    features.push("server");

    #[cfg(feature = "websocket")]
    features.push("websocket");

    #[cfg(feature = "graphql")]
    features.push("graphql");

    #[cfg(feature = "database")]
    features.push("database");

    #[cfg(feature = "plot")]
    features.push("plot");

    #[cfg(feature = "mqtt")]
    features.push("mqtt");

    features.push("advanced"); // Always available now

    features
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_library_info() {
        let info = info();
        assert_eq!(info.name, "SRA Engine");
        assert!(!info.features.is_empty());
        assert!(info.features.contains(&"core"));
        assert!(info.features.contains(&"advanced"));
    }

    #[test]
    fn test_version() {
        // VERSION is a const from CARGO_PKG_VERSION, so just verify it exists
        assert!(VERSION.starts_with(char::is_numeric));
    }
}
