# SRA Engine Implementation Guide

## Module-by-Module Implementation

### 1. Controller Module (`controller.rs`)

#### Adaptive Controller Implementation

**Core Structure**:

```rust
pub struct AdaptiveController {
    cs: f32,              // Current Cs coefficient [0, 1]
    variance: f32,        // Error variance tracker
    prev_error: f32,      // Last error for delta computation
    rng: StdRng,         // Seeded random number generator
    cfg: EngineConfig,   // Configuration parameters
    seed: u64,           // For state persistence
}
```

**Initialization**:

```rust
impl AdaptiveController {
    pub fn new(init_cs: f32, seed: u64, cfg: EngineConfig) -> Self {
        let rng = StdRng::seed_from_u64(seed);
        Self {
            cs: init_cs,
            variance: 0.0,
            prev_error: 0.0,
            rng,
            cfg,
            seed,
        }
    }
}
```

**Key Design Decision**: RNG is excluded from serialization and reconstructed from seed on load, ensuring reproducibility.

#### Cs Update Algorithm

**Implementation of Paper Equation System**:

```rust
pub fn update(&mut self, error: f32) -> f32 {
    // Step 1: Update variance using exponential moving average
    // variance_t = α_var × variance_{t-1} + (1 - α_var) × error²
    let error_sq = error * error;
    self.variance = self.cfg.alpha_var * self.variance 
                  + (1.0 - self.cfg.alpha_var) * error_sq;
    
    // Step 2: Compute Cs delta
    // ΔCs = α × (β×|error| + γ×variance - δ)
    let delta_cs = self.cfg.alpha_cs * (
        self.cfg.beta_error * error.abs() 
        + self.cfg.gamma_var * self.variance 
        - self.cfg.delta
    );
    
    // Step 3: Apply delta and clamp to bounds
    let cs_raw = self.cs + delta_cs;
    let cs_clamped = cs_raw.clamp(self.cfg.cs_min, self.cfg.cs_max);
    
    // Step 4: Apply smoothing for gradual transitions
    // Cs_new = (1 - β_smooth) × Cs_old + β_smooth × Cs_clamped
    self.cs = (1.0 - self.cfg.beta_smooth) * self.cs 
            + self.cfg.beta_smooth * cs_clamped;
    
    self.prev_error = error;
    self.cs
}
```

**Behavioral Analysis**:

| Scenario | Error | Variance | ΔCs | Result |
|----------|-------|----------|-----|--------|
| Stable, accurate | 0.01 | 0.0001 | ≈ -0.005 | Cs decreases → more deterministic |
| High error | 0.10 | 0.01 | ≈ +0.003 | Cs increases → more stochastic |
| Variable environment | 0.05 | 0.005 | ≈ +0.001 | Cs increases → exploration |
| Converged | 0.00 | 0.0001 | ≈ -0.005 | Cs stabilizes → equilibrium |

#### State Persistence

**Serialization**:

```rust
pub fn save_state<P: AsRef<Path>>(&self, path: P) -> Result<()> {
    let json = serde_json::to_string_pretty(self)?;
    fs::write(path, json)?;
    Ok(())
}
```

**Deserialization with RNG Reconstruction**:

```rust
impl<'de> Deserialize<'de> for AdaptiveController {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where D: serde::Deserializer<'de> {
        #[derive(Deserialize)]
        struct AdaptiveControllerData {
            cs: f32,
            variance: f32,
            prev_error: f32,
            cfg: EngineConfig,
            seed: u64,
        }
        
        let data = AdaptiveControllerData::deserialize(deserializer)?;
        Ok(AdaptiveController {
            cs: data.cs,
            variance: data.variance,
            prev_error: data.prev_error,
            rng: StdRng::seed_from_u64(data.seed), // Reconstruct RNG
            cfg: data.cfg,
            seed: data.seed,
        })
    }
}
```

**State File Format** (`snapshots/state_step_100.json`):

```json
{
  "cs": 0.3782451,
  "variance": 0.0012345,
  "prev_error": 0.0234,
  "cfg": {
    "init_cs": 0.4,
    "cs_min": 0.05,
    "cs_max": 0.9,
    "alpha_cs": 0.05,
    "beta_error": 0.7,
    "gamma_var": 0.3,
    "delta": 0.1,
    "beta_smooth": 0.2,
    "alpha_var": 0.85,
    "state_save_interval": 10,
    "seed": 42,
    "k1_n": 0.5,
    "k2_p": 0.3,
    "k3_k": 0.2
  },
  "seed": 42
}
```

### 2. SRA Engine Module (`sra_engine.rs`)

#### Engine Structure

```rust
pub struct SraEngine {
    controller: AdaptiveController,
    noise_cfg: NoiseConfig,
    sim_cfg: SimulationConfig,
    step: usize,
}
```

#### Deterministic Component (N)

**Implementation of NPK-based water calculation**:

```rust
pub fn compute_n(&self, reading: &SoilReading) -> f32 {
    let cfg = &self.controller.cfg;
    
    // Base NPK contribution
    // N = k₁·N_soil + k₂·P_soil + k₃·K_soil
    let base = cfg.k1_n * reading.n 
             + cfg.k2_p * reading.p 
             + cfg.k3_k * reading.k;
    
    // Salinity penalty: reduces water effectiveness
    // factor = max(0, 1 - salinity × penalty)
    let salinity_factor = (1.0 - reading.salinity * self.sim_cfg.salinity_penalty)
        .max(0.0);
    
    // Soil type retention factor
    // Different soils retain water differently
    let retention = reading.soil_type.retention_factor();
    
    // Final N component
    base * salinity_factor * retention
}
```

**Example Calculation**:

```
Input: N=15 ppm, P=10 ppm, K=8 ppm, Salinity=0.8 g/L, Soil=Loamy

Step 1: Base = 0.5×15 + 0.3×10 + 0.2×8
            = 7.5 + 3.0 + 1.6 = 12.1

Step 2: Salinity factor = max(0, 1 - 0.8×0.05)
                        = max(0, 1 - 0.04) = 0.96

Step 3: Retention = Loamy.retention_factor() = 1.0

Result: N = 12.1 × 0.96 × 1.0 = 11.616 L/m²
```

#### Structured Random Component (R)

**Implementation of Paper Equation (7)**:

```rust
pub fn compute_r(&mut self, n: f32, step: usize) -> f32 {
    let rng = self.controller.get_rng();
    
    // Sinusoidal component: periodic variation
    // sin(step × ω) × A
    let sin_component = (step as f32 * self.noise_cfg.sin_freq).sin() 
                      * self.noise_cfg.sin_amp;
    
    // Gaussian noise component: random perturbation
    // 𝒩(0, σ²)
    let normal = Normal::new(0.0, self.noise_cfg.gauss_sigma)
        .expect("Invalid normal distribution parameters");
    let gauss_component = normal.sample(rng);
    
    // Structured randomness: R = N × (1 + sin + gauss)
    n * (1.0 + sin_component + gauss_component)
}
```

**Example Calculation**:

```
Input: N=12.1, step=45, freq=0.1, amp=0.2, σ=0.03

Step 1: sin_component = sin(45 × 0.1) × 0.2
                      = sin(4.5) × 0.2
                      = -0.977 × 0.2 = -0.1954

Step 2: gauss_component = 𝒩(0, 0.03²) 
                        ≈ 0.0123 (sampled)

Step 3: R = 12.1 × (1 + (-0.1954) + 0.0123)
          = 12.1 × 0.8169
          = 9.884 L/m²
```

**Visualization of R over time**:

```
R value
  │
14│     ╱╲        ╱╲
  │    ╱  ╲      ╱  ╲
12│   ╱    ╲    ╱    ╲  ← N × (1 + sin)
  │  ╱      ╲  ╱      ╲
10│-╱--------╲╱--------╲- ← N baseline
  │           
  └─────────────────────── step
  0    50   100   150   200

Gaussian noise adds ±3σ jitter to each point
```

#### Main Step Function

**Complete computation pipeline**:

```rust
pub fn step(&mut self, reading: &SoilReading) -> Result<StepResult> {
    let timestamp = Utc::now();
    
    // 1. Compute deterministic component
    let n = self.compute_n(reading);
    
    // 2. Compute structured random component
    let r = self.compute_r(n, self.step);
    
    // 3. Get current Cs coefficient
    let cs = self.controller.get_cs();
    
    // 4. Calculate water recommendation
    // Paper Equation (3): Water = (1-Cs)×N + Cs×R
    let water_needed = (1.0 - cs) * n + cs * r;
    
    // 5. Compute target moisture (humidity-dependent)
    let target_moisture = self.compute_target_moisture(reading.humidity);
    
    // 6. Predict moisture change (simplified model)
    // Assumes 1 L/m² increases moisture by 1%
    let predicted_moisture = reading.moisture + water_needed * 0.01;
    
    // 7. Compute prediction error
    let error = target_moisture - predicted_moisture;
    
    // 8. Update Cs coefficient based on error
    self.controller.update(error);
    
    // 9. Get updated variance
    let variance = self.controller.get_variance();
    
    // 10. Increment step counter
    self.step += 1;
    
    Ok(StepResult {
        step: self.step,
        timestamp,
        reading: reading.clone(),
        n_component: n,
        r_component: r,
        cs,
        water_needed,
        error,
        variance,
        target_moisture,
    })
}
```

#### Target Moisture Adaptation

**Humidity-based adjustment**:

```rust
pub fn compute_target_moisture(&self, humidity: f32) -> f32 {
    let base = self.sim_cfg.base_target_moisture;
    
    // Higher humidity → higher target (less evaporation)
    // Lower humidity → lower target (more evaporation)
    // Formula: base × (1 + 0.05 × (humidity - 50) / 50)
    base * (1.0 + 0.05 * (humidity - 50.0) / 50.0)
}
```

**Example**:

```
Base target = 50%

Humidity = 20% (dry):
  target = 50% × (1 + 0.05×(20-50)/50)
         = 50% × (1 + 0.05×(-30)/50)
         = 50% × (1 - 0.03)
         = 48.5%

Humidity = 80% (humid):
  target = 50% × (1 + 0.05×(80-50)/50)
         = 50% × (1 + 0.05×30/50)
         = 50% × (1 + 0.03)
         = 51.5%
```

### 3. Soil Physics Module (`soil_physics.rs`)

#### Physics-Based Moisture Model

**Structure**:

```rust
pub struct SoilPhysicsModel {
    pub field_capacity: f32,        // Maximum water retention (%)
    pub wilting_point: f32,         // Minimum viable moisture (%)
    pub infiltration_rate: f32,     // Water absorption efficiency [0,1]
    pub base_et_rate: f32,          // Evapotranspiration rate (mm/hour)
    pub soil_params: SoilTypeParams,
}
```

#### Moisture Prediction Algorithm

**Complete physics-based calculation**:

```rust
pub fn predict_moisture(
    &self,
    current_moisture: f32,
    water_applied: f32,      // L/m² (= mm)
    temperature: f32,        // °C
    humidity: f32,          // %
    time_hours: f32,
) -> f32 {
    // 1. Calculate infiltration
    // How much water actually enters the soil
    let available_capacity = self.field_capacity - current_moisture;
    let infiltration = (water_applied * self.infiltration_rate)
        .min(available_capacity);
    
    // 2. Calculate evapotranspiration loss
    let et_loss = self.calculate_et(temperature, humidity, time_hours);
    
    // 3. Calculate drainage loss
    // Water that flows through soil beyond field capacity
    let drainage = if current_moisture > self.field_capacity * 0.9 {
        (current_moisture - self.field_capacity * 0.9) * 0.1
    } else {
        0.0
    };
    
    // 4. Update moisture with all factors
    let new_moisture = current_moisture + infiltration - et_loss - drainage;
    
    // 5. Clamp to physical limits
    new_moisture.clamp(self.wilting_point, self.field_capacity)
}
```

#### Evapotranspiration Calculation

**Penman-Monteith simplified**:

```rust
fn calculate_et(
    &self, 
    temperature: f32, 
    humidity: f32, 
    time_hours: f32
) -> f32 {
    // Temperature factor: increases with heat
    // Reference: 25°C, increases 3% per degree above
    let temp_factor = 1.0 + 0.03 * (temperature - 25.0);
    
    // Humidity factor: decreases with high humidity
    // More humid air → less evaporation
    let humidity_factor = (100.0 - humidity) / 100.0;
    
    // Wind factor (simplified, assume moderate)
    let wind_factor = 1.0;
    
    // ET = base_rate × temp × humidity × wind × time
    let et_mm = self.base_et_rate 
              * temp_factor 
              * humidity_factor 
              * wind_factor 
              * time_hours;
    
    et_mm.max(0.0)
}
```

**Example**:

```
Base ET = 0.2 mm/hour
Temp = 35°C, Humidity = 30%, Time = 1 hour

temp_factor = 1.0 + 0.03×(35-25) = 1.3
humidity_factor = (100-30)/100 = 0.7
wind_factor = 1.0

ET = 0.2 × 1.3 × 0.7 × 1.0 × 1
   = 0.182 mm
```

#### Soil Type Parameters

**Implementation for different soil types**:

```rust
fn params_for_soil_type(soil_type: SoilType) -> SoilTypeParams {
    match soil_type {
        SoilType::Sandy => SoilTypeParams {
            porosity: 0.43,
            hydraulic_conductivity: 21.0,  // cm/hour
            water_retention_curve_a: 0.145,
            water_retention_curve_n: 2.68,
        },
        SoilType::Loamy => SoilTypeParams {
            porosity: 0.46,
            hydraulic_conductivity: 2.5,
            water_retention_curve_a: 0.078,
            water_retention_curve_n: 1.56,
        },
        SoilType::Clay => SoilTypeParams {
            porosity: 0.48,
            hydraulic_conductivity: 0.2,
            water_retention_curve_a: 0.068,
            water_retention_curve_n: 1.31,
        },
        // ... other soil types
    }
}
```

### 4. Configuration System (`io.rs`)

#### TOML Configuration Loading

**Engine Configuration** (`config/engine.toml`):

```toml
# Cs adaptation parameters
init_cs = 0.4           # Initial randomness coefficient
cs_min = 0.05           # Minimum Cs (prevents full determinism)
cs_max = 0.9            # Maximum Cs (prevents full randomness)

alpha_cs = 0.05         # Learning rate (adaptation speed)
beta_error = 0.7        # Error term weight
gamma_var = 0.3         # Variance term weight
delta = 0.1             # Stability offset
beta_smooth = 0.2       # Transition smoothing

alpha_var = 0.85        # Variance EMA decay

# NPK coefficients
k1_n = 0.5              # Nitrogen weight
k2_p = 0.3              # Phosphorus weight
k3_k = 0.2              # Potassium weight

# System settings
seed = 42               # RNG seed for reproducibility
state_save_interval = 10 # Save snapshot every N steps
```

**Loading Implementation**:

```rust
impl ConfigLoader {
    pub fn load_engine_config<P: AsRef<Path>>(path: P) -> Result<EngineConfig> {
        let contents = fs::read_to_string(path)?;
        let config: EngineConfig = toml::from_str(&contents)?;
        config.validate()?;  // Validate after loading
        Ok(config)
    }
    
    pub fn load_all_configs(config_dir: &str) 
        -> Result<(EngineConfig, NoiseConfig, SimulationConfig)> 
    {
        let engine_path = format!("{}/engine.toml", config_dir);
        let noise_path = format!("{}/noise.toml", config_dir);
        let sim_path = format!("{}/simulation.toml", config_dir);
        
        // Load with fallback to defaults
        let engine_cfg = if Path::new(&engine_path).exists() {
            Self::load_engine_config(&engine_path)?
        } else {
            log::warn!("engine.toml not found, using defaults");
            EngineConfig::default()
        };
        
        // Similar for noise and simulation configs
        // ...
        
        Ok((engine_cfg, noise_cfg, sim_cfg))
    }
}
```

### 5. Simulation Generator (`sim.rs`)

#### Realistic Data Generation

**Structure**:

```rust
pub struct SimulationGenerator {
    rng: StdRng,
    base_reading: SoilReading,
}
```

**Generation Algorithm**:

```rust
pub fn generate_reading(&mut self, step: usize) -> SoilReading {
    let time_factor = step as f32 * 0.01;
    
    // 1. Salinity: slow drift with noise
    let salinity_noise = Normal::new(0.0, 0.05).unwrap();
    let salinity = (self.base_reading.salinity
        + 0.1 * (time_factor * 0.1).sin()
        + salinity_noise.sample(&mut self.rng))
        .clamp(0.0, 3.0);
    
    // 2. NPK: gradual depletion
    let npk_noise = Normal::new(0.0, 1.0).unwrap();
    let depletion = (step as f32 * 0.002).min(0.3);
    
    let n = (self.base_reading.n * (1.0 - depletion)
           + npk_noise.sample(&mut self.rng))
           .max(5.0);
    
    // 3. Temperature: diurnal variation
    let temp_noise = Normal::new(0.0, 2.0).unwrap();
    let temperature = (self.base_reading.temperature
        + 5.0 * (time_factor * 0.5).sin()
        + temp_noise.sample(&mut self.rng))
        .clamp(15.0, 40.0);
    
    // 4. Humidity: inversely related to temperature
    let humidity_noise = Normal::new(0.0, 5.0).unwrap();
    let humidity = (60.0 - (temperature - 25.0) * 0.8
                  + humidity_noise.sample(&mut self.rng))
                  .clamp(20.0, 90.0);
    
    // 5. Moisture: decay with noise
    let moisture_noise = Normal::new(0.0, 3.0).unwrap();
    let moisture_decay = 0.98_f32.powi(step as i32 % 10);
    let moisture = (self.base_reading.moisture * moisture_decay
                  + humidity * 0.1
                  + moisture_noise.sample(&mut self.rng))
                  .clamp(10.0, 90.0);
    
    SoilReading {
        salinity, n, p: /* similar */, k: /* similar */,
        soil_type: self.base_reading.soil_type,
        temperature, humidity, moisture,
    }
}
```

### 6. CLI Implementation (`main.rs`)

#### Command Structure

**Using clap for argument parsing**:

```rust
#[derive(Parser)]
#[command(name = "sra-engine")]
#[command(version = "0.2.0")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    
    #[arg(short, long, global = true)]
    verbose: bool,
    
    #[arg(short, long, global = true, default_value = "config")]
    config: String,
}

#[derive(Subcommand)]
enum Commands {
    Simulation {
        #[arg(short, long, default_value = "100")]
        steps: usize,
        #[arg(short, long)]
        output: String,
    },
    Predict {
        #[arg(long)] salinity: f32,
        #[arg(long)] n: f32,
        // ... other soil parameters
    },
    // ... other commands
}
```

#### Command Handlers

**Simulation command implementation**:

```rust
fn run_simulation(
    config_dir: &str,
    steps: usize,
    output: &str
) -> Result<()> {
    // 1. Load configurations
    let (engine_cfg, noise_cfg, sim_cfg) = 
        ConfigLoader::load_all_configs(config_dir)?;
    
    // 2. Initialize engine and generator
    let mut engine = SraEngine::new(engine_cfg.clone(), noise_cfg, sim_cfg);
    let mut sim = SimulationGenerator::new(engine_cfg.seed);
    
    // 3. Create CSV logger
    let mut logger = CsvLogger::new(output)?;
    
    // 4. Main simulation loop
    for step in 0..steps {
        let reading = sim.generate_reading(step);
        let result = engine.step(&reading)?;
        logger.log_step(&result)?;
        
        // Save snapshots periodically
        if step % engine_cfg.state_save_interval == 0 {
            let path = format!("snapshots/state_step_{}.json", step);
            engine.save_snapshot(&path)?;
        }
    }
    
    // 5. Flush and finalize
    logger.flush()?;
    engine.save_snapshot("snapshots/final_state.json")?;
    
    Ok(())
}
```

---

**Document Version**: 1.0  
**Last Updated**: January 2025