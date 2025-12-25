# SRA Engine Architecture

## System Overview

The SRA Engine follows a **layered architecture** with clear separation of concerns, enabling modularity, testability, and extensibility while maintaining high performance.

## Architectural Layers

```
┌─────────────────────────────────────────────────────────────────┐
│                      CLI Interface Layer                         │
│  (User Commands, Argument Parsing, Output Formatting)           │
└───────────────────────────────┬─────────────────────────────────┘
                                │
┌───────────────────────────────┴─────────────────────────────────┐
│                   Application Layer                              │
│  (Command Handlers, Workflow Orchestration)                      │
└───────────────────────────────┬─────────────────────────────────┘
                                │
┌───────────────────────────────┴─────────────────────────────────┐
│                      Core Engine Layer                           │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐          │
│  │ SRA Engine   │  │ Adaptive Cs  │  │ Physics Model│          │
│  │ (N+R → Water)│◄─┤  Controller  │  │ (Moisture)   │          │
│  └──────────────┘  └──────────────┘  └──────────────┘          │
└───────────────────────────────┬─────────────────────────────────┘
                                │
┌───────────────────────────────┴─────────────────────────────────┐
│                  Intelligence Layer                              │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐          │
│  │ ML Predictor │  │ Hyper-Tuner  │  │   Anomaly    │          │
│  │ (Neural Net) │  │ (Optimizer)  │  │   Detector   │          │
│  └──────────────┘  └──────────────┘  └──────────────┘          │
└───────────────────────────────┬─────────────────────────────────┘
                                │
┌───────────────────────────────┴─────────────────────────────────┐
│                 Integration Layer                                │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐          │
│  │  REST API    │  │  Database    │  │   Sensors    │          │
│  │  (8 routes)  │  │ (PostgreSQL) │  │ (Multi-type) │          │
│  └──────────────┘  └──────────────┘  └──────────────┘          │
└─────────────────────────────────────────────────────────────────┘
```

## Module Dependency Graph

```
                    ┌─────────────┐
                    │   main.rs   │
                    │   (CLI)     │
                    └──────┬──────┘
                           │
        ┌──────────────────┴──────────────────┐
        │                                     │
   ┌────▼─────┐                         ┌────▼──────┐
   │  lib.rs  │                         │ io.rs     │
   │ (Exports)│                         │ (Config)  │
   └────┬─────┘                         └───────────┘
        │
   ┌────▼────────────────────────────────────┐
   │                                          │
┌──▼───────────┐                    ┌────────▼─────┐
│ sra_engine.rs│◄───────────────────┤controller.rs │
│              │                    │              │
└──┬───────┬───┘                    └──────────────┘
   │       │
   │       └──────────┐
   │                  │
┌──▼──────────┐  ┌───▼──────────┐
│soil_data.rs │  │soil_physics.rs│
└─────────────┘  └───────────────┘
   │
   ├──────────┬──────────┬──────────┐
   │          │          │          │
┌──▼──┐  ┌───▼───┐  ┌───▼───┐  ┌──▼──────┐
│sim.rs│ │logger.rs│ │metrics.rs│ │error.rs│
└──────┘  └────────┘  └─────────┘  └─────────┘

   ┌─────────────────────────────────┐
   │      Advanced Modules           │
   ├─────────────────────────────────┤
   │  ml/                            │
   │   ├── predictor.rs              │
   │   ├── hyperparameter_tuner.rs   │
   │   └── anomaly_detector.rs       │
   │                                 │
   │  advanced/                      │
   │   ├── crop_models.rs            │
   │   ├── multi_field.rs            │
   │   └── weather.rs                │
   │                                 │
   │  Optional:                      │
   │   ├── rest_server.rs            │
   │   ├── database.rs               │
   │   └── sensors.rs                │
   └─────────────────────────────────┘
```

## Core Data Types

### Primary Structures

#### SoilReading

```rust
pub struct SoilReading {
    pub salinity: f32,      // 0.0 - 3.0 g/L
    pub n: f32,             // Nitrogen (ppm)
    pub p: f32,             // Phosphorus (ppm)
    pub k: f32,             // Potassium (ppm)
    pub soil_type: SoilType,
    pub temperature: f32,   // Celsius
    pub humidity: f32,      // 0-100%
    pub moisture: f32,      // 0-100%
}
```

**Purpose**: Encapsulates all environmental and soil parameters for a single measurement point.

**Validation**:
- Salinity: [0.0, 5.0]
- NPK: ≥ 0
- Humidity/Moisture: [0.0, 100.0]

#### StepResult

```rust
pub struct StepResult {
    pub step: usize,
    pub timestamp: DateTime<Utc>,
    pub reading: SoilReading,
    pub n_component: f32,
    pub r_component: f32,
    pub cs: f32,
    pub water_needed: f32,
    pub error: f32,
    pub variance: f32,
    pub target_moisture: f32,
}
```

**Purpose**: Complete output from one SRA computation step, including intermediate values for analysis.

#### EngineConfig

```rust
pub struct EngineConfig {
    pub init_cs: f32,          // Initial Cs value
    pub cs_min: f32,           // Minimum Cs
    pub cs_max: f32,           // Maximum Cs
    pub alpha_cs: f32,         // Learning rate
    pub beta_error: f32,       // Error weight
    pub gamma_var: f32,        // Variance weight
    pub delta: f32,            // Stability offset
    pub beta_smooth: f32,      // Smoothing factor
    pub alpha_var: f32,        // Variance EMA factor
    pub state_save_interval: usize,
    pub seed: u64,             // RNG seed
    pub k1_n: f32,             // Nitrogen coefficient
    pub k2_p: f32,             // Phosphorus coefficient
    pub k3_k: f32,             // Potassium coefficient
}
```

**Purpose**: Configuration for Cs adaptation behavior and NPK weighting.

**Load**: From `config/engine.toml` or defaults.

### Trait Abstractions

#### SensorInterface

```rust
#[async_trait]
pub trait SensorInterface: Send + Sync {
    async fn read(&mut self) -> Result<SoilReading>;
    fn sensor_type(&self) -> &str;
    fn is_connected(&self) -> bool;
}
```

**Implementations**:
- `MockSensor` - For testing
- `HttpSensor` - REST API endpoints
- `FileSensor` - CSV/JSON files
- `MqttSensor` - IoT devices (optional)

## Component Architecture

### 1. Controller Module

**File**: `controller.rs`

**Responsibility**: Manage Cs adaptation state and RNG lifecycle

```rust
pub struct AdaptiveController {
    cs: f32,                // Current coefficient
    variance: f32,          // Error variance tracker
    prev_error: f32,        // Previous error
    rng: StdRng,           // Seeded RNG
    cfg: EngineConfig,     // Configuration
    seed: u64,             // For serialization
}
```

**Key Methods**:

| Method | Signature | Purpose |
|--------|-----------|---------|
| `new()` | `(f32, u64, EngineConfig) -> Self` | Initialize with seed |
| `update()` | `(&mut self, f32) -> f32` | Adapt Cs based on error |
| `get_cs()` | `(&self) -> f32` | Current Cs value |
| `get_rng()` | `(&mut self) -> &mut StdRng` | Access RNG |
| `save_state()` | `(&self, Path) -> Result<()>` | Persist to JSON |
| `load_state()` | `(Path) -> Result<Self>` | Resume from JSON |

**State Machine**:

```
Initialization
      │
      ├─► Adaptation Loop
      │        │
      │        ├─► Compute Δ Cs
      │        ├─► Clamp [min, max]
      │        ├─► Smooth transition
      │        └─► Update variance
      │
      └─► Persistence (every N steps)
```

### 2. SRA Engine Module

**File**: `sra_engine.rs`

**Responsibility**: Orchestrate SRA computation pipeline

```rust
pub struct SraEngine {
    controller: AdaptiveController,
    noise_cfg: NoiseConfig,
    sim_cfg: SimulationConfig,
    step: usize,
}
```

**Computation Flow**:

```
Input: SoilReading
      │
      ├─► compute_n(reading) → N
      │     └─► (k1·N + k2·P + k3·K) × salinity_factor × retention
      │
      ├─► compute_r(N, step) → R
      │     └─► N × (1 + sin(ω·step)·A + 𝒩(0,σ²))
      │
      ├─► Get Cs from controller
      │
      ├─► Water = (1 - Cs)·N + Cs·R
      │
      ├─► Compute error = target - predicted
      │
      ├─► controller.update(error) → new Cs
      │
      └─► Output: StepResult
```

**Stateless Functions** (for testability):
- `compute_n(&self, reading) -> f32` - Pure function
- `compute_target_moisture(&self, humidity) -> f32` - Pure function

**Stateful Operations**:
- `compute_r(&mut self, n, step) -> f32` - Requires RNG mutation
- `step(&mut self, reading) -> Result<StepResult>` - Updates internal state

### 3. Soil Physics Module

**File**: `soil_physics.rs`

**Responsibility**: Physics-based moisture prediction

```rust
pub struct SoilPhysicsModel {
    pub field_capacity: f32,
    pub wilting_point: f32,
    pub infiltration_rate: f32,
    pub base_et_rate: f32,
    pub soil_params: SoilTypeParams,
}
```

**Physics Calculations**:

```
predict_moisture(current, water, temp, humidity, time):
    │
    ├─► infiltration = water × infiltration_rate
    ├─► et_loss = base_et × temp_factor × humidity_factor × time
    ├─► drainage = excess beyond field_capacity × 0.1
    │
    └─► new_moisture = current + infiltration - et_loss - drainage
                      clamped to [wilting_point, field_capacity]
```

**Soil Type Parameters**:

| Soil Type | Porosity | Hydraulic Conductivity | Field Capacity |
|-----------|----------|------------------------|----------------|
| Sandy | 0.43 | 21.0 cm/h | 35% |
| Loamy | 0.46 | 2.5 cm/h | 50% |
| Clay | 0.48 | 0.2 cm/h | 70% |
| Silty | 0.45 | 1.0 cm/h | 50% |
| Peaty | 0.60 | 6.0 cm/h | 85% |
| Chalky | 0.42 | 5.0 cm/h | 35% |

### 4. ML Module Architecture

**Directory**: `ml/`

#### Predictor (Neural Network)

```rust
pub struct MLPredictor {
    input_size: usize,        // 8 features
    hidden_size: usize,       // 16 neurons (default)
    output_size: usize,       // 1 (Cs)
    
    w1: Vec<Vec<f32>>,        // Input → Hidden weights
    b1: Vec<f32>,             // Hidden biases
    w2: Vec<Vec<f32>>,        // Hidden → Output weights
    b2: Vec<f32>>,            // Output bias
    
    // Normalization parameters
    input_mean: Vec<f32>,
    input_std: Vec<f32>,
    output_mean: f32,
    output_std: f32,
}
```

**Network Architecture**:

```
Input (8) → ReLU → Hidden (16) → Sigmoid → Output (1)
                                             ↓
                                          Cs ∈ [0,1]
```

**Features Extracted**:
1. Salinity
2. Nitrogen (N)
3. Phosphorus (P)
4. Potassium (K)
5. Temperature
6. Humidity
7. Soil Moisture
8. Soil Retention Factor

#### Hyperparameter Tuner

```rust
pub struct HyperparameterTuner {
    validation_data: Vec<(SoilReading, f32)>,
    metric: OptimizationMetric,
    noise_cfg: NoiseConfig,
    sim_cfg: SimulationConfig,
}
```

**Optimization Strategy**:

```
Phase 1: Grid Search on Cs Parameters
    ├─► alpha_cs: [0.01, 0.02, 0.05, 0.08, 0.1, 0.15]
    ├─► beta_error: [0.3, 0.5, 0.7, 0.9, 1.0]
    └─► gamma_var: [0.0, 0.1, 0.3, 0.5, 0.7]

Phase 2: Fine-tune Stability Parameters
    ├─► delta: [0.0, 0.05, 0.1, 0.15, 0.2]
    └─► beta_smooth: [0.1, 0.2, 0.3, 0.5]

Evaluation Metrics:
    ├─► RMSE (accuracy)
    ├─► MAE (robustness)
    ├─► Water Efficiency (resource usage)
    └─► Combined (70% accuracy + 30% efficiency)
```

#### Anomaly Detector

```rust
pub struct AnomalyDetector {
    // Statistical baselines
    salinity_stats: Statistics,
    n_stats: Statistics,
    temperature_stats: Statistics,
    humidity_stats: Statistics,
    moisture_stats: Statistics,
    
    // Sliding window
    recent_readings: VecDeque<SoilReading>,
    window_size: usize,
    
    // Detection threshold
    z_score_threshold: f32,  // Default: 3.0σ
}
```

**Detection Types**:
1. **SensorFailure**: NaN, Infinity, stuck values
2. **OutOfRange**: Physically impossible readings
3. **UnusualReading**: Statistical outliers (>3σ)
4. **SuddenSpike**: Rapid changes between readings
5. **RapidChange**: Suspicious gradual trends
6. **DataInconsistency**: Contradictory measurements

### 5. Advanced Features

#### Crop Models

```rust
pub struct CropModel {
    pub crop_type: CropType,        // Wheat, Corn, Tomato, etc.
    pub growth_stage: GrowthStage,  // Germination → Harvest
    pub days_since_planting: u32,
}
```

**Crop-Specific Water Coefficients (Kc)**:

| Crop | Germination | Vegetative | Flowering | Maturity |
|------|-------------|------------|-----------|----------|
| Wheat | 0.4 | 0.7 | 1.15 | 0.4 |
| Corn | 0.3 | 0.8 | 1.2 | 0.6 |
| Tomato | 0.6 | 0.9 | 1.15 | 0.8 |
| Rice | 1.1 | 1.1 | 1.2 | 0.9 |

#### Multi-Field Optimizer

```rust
pub struct MultiFieldOptimizer {
    fields: Vec<Field>,
    total_water_budget: f32,
    noise_config: NoiseConfig,
    sim_config: SimulationConfig,
}
```

**Allocation Algorithm**:

```
1. Calculate water needs for each field (using SRA)
2. Compute urgency = moisture_deficit / 50
3. Priority score = field_priority × 0.6 + urgency × 0.4
4. Sort fields by priority (descending)
5. Phase 1: Satisfy high-priority fields (>0.7) fully
6. Phase 2: Distribute remaining water proportionally
```

#### Weather Service

```rust
pub struct WeatherService {
    api_key: Option<String>,
    cache: Vec<WeatherForecast>,
}
```

**Adjustment Logic**:

```
Base Water → Weather Analysis → Adjusted Water
              │
              ├─► Rain expected? → Reduce by 80% of rainfall
              ├─► High ET? → Increase by (ET - 6.0) × 0.5
              ├─► Hot & dry? → +2.0 L/m²
              └─► High wind? → +1.0 L/m²
```

## Concurrency Model

### Synchronous Core

The SRA Engine core is **single-threaded** and **deterministic**:

```rust
pub fn step(&mut self, reading: &SoilReading) -> Result<StepResult>
```

**Rationale**:
- Ensures reproducibility (seeded RNG)
- Simplifies state management
- Avoids data races
- Predictable performance

### Asynchronous Integration Layer

External integrations use `async`/`await`:

```rust
#[async_trait]
pub trait SensorInterface: Send + Sync {
    async fn read(&mut self) -> Result<SoilReading>;
}
```

**Async Components**:
- REST API server (`axum`)
- Database operations (`sqlx`)
- HTTP sensors (`reqwest`)
- MQTT sensors (`rumqttc`)
- Weather API calls

### Threading Model

```
Main Thread:
    ├─► CLI parsing
    ├─► Configuration loading
    └─► Command dispatch
         │
         ├─► Simulation Loop (sync)
         │    └─► SraEngine.step() iterations
         │
         ├─► REST Server (async)
         │    └─► Tokio runtime
         │         └─► Request handlers
         │              └─► Arc<Mutex<SraEngine>>
         │
         └─► Database Operations (async)
              └─► Connection pool
```

## Error Handling

### Error Type Hierarchy

```rust
#[derive(Error, Debug)]
pub enum SraError {
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
    
    #[error("Configuration error: {0}")]
    Config(String),
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    
    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),
    
    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),
    
    #[error("State not found: {0}")]
    StateNotFound(String),
    
    #[error("Computation error: {0}")]
    Computation(String),
    
    #[error("Unknown error: {0}")]
    Unknown(String),
}
```

### Error Propagation

```rust
pub type Result<T> = std::result::Result<T, SraError>;
```

All fallible operations return `Result<T>`:

```rust
pub fn step(&mut self, reading: &SoilReading) -> Result<StepResult> {
    reading.validate().map_err(SraError::InvalidParameter)?;
    // ... computation
    Ok(result)
}
```

## Configuration Management

### TOML Configuration Files

**Structure**:

```
config/
├── engine.toml        # Cs adaptation parameters
├── noise.toml         # Structured randomness settings
└── simulation.toml    # Simulation parameters
```

**Loading Hierarchy**:

```
1. Load from config/ directory (if exists)
2. Fall back to defaults (EngineConfig::default())
3. Override with CLI arguments (--config flag)
4. Validate all parameters
```

### Configuration Validation

```rust
impl EngineConfig {
    pub fn validate(&self) -> Result<()> {
        if self.cs_min >= self.cs_max {
            return Err(SraError::Config(
                "cs_min must be < cs_max".to_string()
            ));
        }
        if self.alpha_cs <= 0.0 {
            return Err(SraError::Config(
                "alpha_cs must be positive".to_string()
            ));
        }
        // ... more validations
        Ok(())
    }
}
```

## State Persistence

### Snapshot Format

```json
{
  "cs": 0.3782,
  "variance": 0.001234,
  "last_step": 150,
  "timestamp": "2025-01-15T14:30:00Z"
}
```

### Snapshot Strategy

```
Every state_save_interval steps:
    ├─► Serialize controller state
    ├─► Write to snapshots/state_step_{N}.json
    └─► Log confirmation

On completion:
    └─► Write final_state.json
```

### Resume Capability

```rust
// Save
engine.save_snapshot("snapshots/state_100.json")?;

// Load
let controller = AdaptiveController::load_state("snapshots/state_100.json")?;
let engine = SraEngine::with_controller(controller, noise_cfg, sim_cfg);
```

## Performance Optimizations

### Memory Efficiency

1. **Streaming CSV I/O**: Never load entire dataset into memory
2. **Stack Allocation**: Most computations use stack-allocated variables
3. **Constant Memory**: O(1) memory usage regardless of step count

### Computational Efficiency

1. **Zero-Cost Abstractions**: Rust's trait system compiles to direct calls
2. **Link-Time Optimization**: `lto = true` in release profile
3. **SIMD Potential**: Vectorizable loops in N/R computation

### Caching Strategy

```rust
// No caching in core engine (deterministic recomputation)
// Caching only in integration layer:
pub struct WeatherService {
    cache: Vec<WeatherForecast>,  // Cache API responses
}
```

## Extensibility Points

### 1. Custom Soil Models

```rust
pub trait SoilModel {
    fn retention_factor(&self) -> f32;
    fn field_capacity(&self) -> f32;
    fn wilting_point(&self) -> f32;
}

// Implement for new soil types
impl SoilModel for VolcanicSoil { ... }
```

### 2. Alternative Adaptation Strategies

```rust
pub trait AdaptationStrategy {
    fn update_cs(&mut self, error: f32, variance: f32) -> f32;
}

// Implement different adaptation algorithms
impl AdaptationStrategy for PIDController { ... }
impl AdaptationStrategy for RLAgent { ... }
```

### 3. Custom Metrics

```rust
pub trait MetricCalculator {
    fn compute(&self, results: &[StepResult]) -> f32;
}

// Add domain-specific metrics
impl MetricCalculator for CropYieldPredictor { ... }
```

## Deployment Architectures

### Standalone CLI

```
User → CLI → SRA Engine → CSV Output
```

### REST API Server

```
Client (Web/Mobile)
    ↓ HTTP/JSON
REST API (Axum)
    ↓
Arc<Mutex<SraEngine>>
    ↓
PostgreSQL (optional)
```

### IoT Edge Device

```
Sensors → MQTT → SRA Engine (Raspberry Pi) → Local Storage
                      ↓
                  Cloud Sync (periodic)
```

### Cloud Deployment

```
Load Balancer
    ↓
Multiple API Instances (stateless)
    ↓
Shared PostgreSQL Cluster
    ↓
Metrics & Monitoring (Prometheus)
```

---

**Document Version**: 1.0  
**Last Updated**: January 2025