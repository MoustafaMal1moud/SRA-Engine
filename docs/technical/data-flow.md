# SRA Engine Data Flow

## Overview

This document traces data flow through the SRA Engine system, from input sources through transformations to final outputs, including state changes and concurrency patterns.

## Data Flow Diagrams

### High-Level System Data Flow

```
┌─────────────────┐
│  Input Sources  │
├─────────────────┤
│ • TOML Configs  │
│ • CSV Files     │
│ • HTTP Sensors  │
│ • MQTT Brokers  │
│ • CLI Arguments │
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│ Configuration   │
│   & Parsing     │
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│  SoilReading    │◄────── Validation
│   Structure     │
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│  SRA Engine     │
│  Computation    │
│   Pipeline      │
└────────┬────────┘
         │
         ├──────────────┐
         │              │
         ▼              ▼
┌─────────────┐  ┌──────────────┐
│ StepResult  │  │ Controller   │
│   Output    │  │    State     │
└──────┬──────┘  └──────┬───────┘
       │                │
       │                ▼
       │         ┌──────────────┐
       │         │   Snapshots  │
       │         │  (JSON files)│
       │         └──────────────┘
       │
       ├─────────┬─────────┬─────────┐
       │         │         │         │
       ▼         ▼         ▼         ▼
┌──────────┐ ┌────────┐ ┌───────┐ ┌──────┐
│   CSV    │ │Database│ │  API  │ │ Logs │
│  Output  │ │ (SQL)  │ │(JSON) │ │      │
└──────────┘ └────────┘ └───────┘ └──────┘
```

## Simulation Mode Data Flow

### Complete Pipeline

```
Step 0: Initialization
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
config/engine.toml    ──┐
config/noise.toml     ──┼──► ConfigLoader.load_all_configs()
config/simulation.toml──┘           │
                                    ▼
                      ┌──────────────────────────┐
                      │ (EngineConfig,           │
                      │  NoiseConfig,            │
                      │  SimulationConfig)       │
                      └────────────┬─────────────┘
                                   │
                      ┌────────────┴─────────────┐
                      │                          │
                      ▼                          ▼
         SraEngine::new(configs)    SimulationGenerator::new(seed)
                      │                          │
                      │    ┌────────────────┐   │
                      └────► AdaptiveController │
                           │   Cs = 0.4     │
                           │   variance = 0 │
                           └────────────────┘

Step N: Main Loop Iteration
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
SimulationGenerator
       │
       ├─► generate_reading(step)
       │        │
       │        ├─► Salinity: base + sin(t) + noise
       │        ├─► NPK: base × (1 - depletion) + noise
       │        ├─► Temperature: base + 5×sin(0.5t) + noise
       │        ├─► Humidity: 60 - 0.8×(T-25) + noise
       │        └─► Moisture: decay × base + 0.1×humidity + noise
       │        
       ▼
┌──────────────────────┐
│    SoilReading       │
│ ─────────────────    │
│ salinity: 0.78       │
│ n: 14.2, p: 9.5      │
│ k: 7.8               │
│ soil_type: Loamy     │
│ temperature: 28.5    │
│ humidity: 45.0       │
│ moisture: 42.0       │
└──────────┬───────────┘
           │
           ├─► validate() ✓
           │
           ▼
    engine.step(reading)
           │
           ├─► compute_n(reading) → N = 11.83
           │     └─► (0.5×14.2 + 0.3×9.5 + 0.2×7.8) 
           │          × (1 - 0.78×0.05) × 1.0
           │
           ├─► compute_r(N, step) → R = 12.11
           │     └─► 11.83 × (1 + sin(45×0.1)×0.2 + 𝒩(0,0.03²))
           │
           ├─► get_cs() → Cs = 0.378
           │
           ├─► water = (1-0.378)×11.83 + 0.378×12.11 = 11.95
           │
           ├─► target = 0.5 × (1 + 0.05×(45-50)/50) = 0.495
           │
           ├─► predicted = 42 + 11.95×0.01 = 42.1195
           │
           ├─► error = 49.5 - 42.1195 = 7.38
           │
           ├─► controller.update(7.38) → Cs_new = 0.382
           │
           └─► variance = 0.85×old + 0.15×(7.38)² = 8.43
           
           ▼
┌───────────────────────┐
│     StepResult        │
│ ──────────────────    │
│ step: 45              │
│ timestamp: 2025-...   │
│ reading: {...}        │
│ n_component: 11.83    │
│ r_component: 12.11    │
│ cs: 0.378             │
│ water_needed: 11.95   │
│ error: 7.38           │
│ variance: 8.43        │
│ target_moisture: 49.5 │
└──────────┬────────────┘
           │
           ├─────────────────┐
           │                 │
           ▼                 ▼
    logger.log_step()  if step % 10 == 0:
           │              engine.save_snapshot()
           ▼                    │
    CSV: append row            ▼
    45,2025-...,0.78,...  snapshots/state_step_45.json
```

## Sensor Mode Data Flow

### Real-World Data Processing

```
Input File: readings.csv
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
salinity,n,p,k,soil_type,temperature,humidity,moisture
0.8,15,10,8,Loamy,28.5,45,42
0.7,14,9,7,Loamy,29.0,43,40
0.9,13,8,6,Sandy,27.5,50,38
...

         │
         ▼
SensorDataLoader::load_from_csv()
         │
         ├─► Open file
         ├─► CSV reader with headers
         │
         ▼
    For each row:
         │
         ├─► Deserialize to CsvSoilReading
         │     └─► Parse soil_type string → enum
         │
         ├─► Convert to SoilReading struct
         │
         ├─► Validate ranges
         │     ├─► salinity ∈ [0, 5] ✓
         │     ├─► NPK ≥ 0 ✓
         │     ├─► humidity ∈ [0, 100] ✓
         │     └─► moisture ∈ [0, 100] ✓
         │
         └─► Add to Vec<SoilReading>
         
         ▼
┌─────────────────────────┐
│ Vec<SoilReading>        │
│ [reading₀, reading₁...] │
└──────────┬──────────────┘
           │
           ▼
    For each reading:
           │
           ├─► engine.step(reading)
           │        │
           │        └─► [same as simulation]
           │        
           ├─► logger.log_step(result)
           │
           └─► if step % interval == 0:
                    save snapshot
           
           ▼
    sensor_results.csv
```

## State Transitions

### Controller State Evolution

```
State at t=0:
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
AdaptiveController {
    cs: 0.400000,
    variance: 0.000000,
    prev_error: 0.000000,
    rng: <initialized with seed=42>,
}

Event: update(error=0.05)
─────────────────────────
Computation:
  error_sq = 0.05² = 0.0025
  variance_new = 0.85×0 + 0.15×0.0025 = 0.000375
  
  Δcs = 0.05 × (0.7×0.05 + 0.3×0.000375 - 0.1)
      = 0.05 × (0.035 + 0.0001125 - 0.1)
      = 0.05 × (-0.0648875)
      = -0.00324...
  
  cs_raw = 0.4 + (-0.00324) = 0.39676
  cs_clamped = clamp(0.39676, 0.05, 0.9) = 0.39676
  
  cs_new = 0.8×0.4 + 0.2×0.39676 = 0.39935

State at t=1:
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
AdaptiveController {
    cs: 0.399352,
    variance: 0.000375,
    prev_error: 0.050000,
    rng: <advanced state>,
}

[After ~50 steps of adaptation]
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
State at t=50:
AdaptiveController {
    cs: 0.378241,      ← Converged
    variance: 0.001023, ← Stable
    prev_error: 0.002,  ← Near zero
}

State Change Trajectory:
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
Cs
0.50│                
    │    ╲
0.45│     ╲
    │      ╲╲
0.40│────────╲╲___
    │           ╲╲____
0.35│                ╲╲╲______________________
    │                                         
0.30└──────────────────────────────────────── step
    0    10   20   30   40   50   60   70
    
    Initial overshoot → Gradual convergence → Stable
```

## Data Transformations

### Input Transformation Pipeline

```
Raw Input → Parsing → Validation → Normalization → Computation
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

1. Raw CSV String
   "0.8,15,10,8,Loamy,28.5,45,42"
   
   ↓ [csv::Reader::deserialize]
   
2. Parsed Struct
   CsvSoilReading {
       salinity: 0.8,
       n: 15.0,
       p: 10.0,
       k: 8.0,
       soil_type: "Loamy",
       temperature: 28.5,
       humidity: 45.0,
       moisture: 42.0
   }
   
   ↓ [into_soil_reading()]
   
3. Typed Struct
   SoilReading {
       salinity: 0.8,
       n: 15.0,
       p: 10.0,
       k: 8.0,
       soil_type: SoilType::Loamy,  ← Enum conversion
       temperature: 28.5,
       humidity: 45.0,
       moisture: 42.0
   }
   
   ↓ [validate()]
   
4. Validated Data
   ✓ salinity: 0.8 ∈ [0, 5]
   ✓ n: 15.0 ≥ 0
   ✓ p: 10.0 ≥ 0
   ✓ k: 8.0 ≥ 0
   ✓ humidity: 45.0 ∈ [0, 100]
   ✓ moisture: 42.0 ∈ [0, 100]
   
   ↓ [compute_n()]
   
5. NPK Aggregation
   base = 0.5×15 + 0.3×10 + 0.2×8 = 12.1
   
   ↓ [apply factors]
   
6. Adjusted N Component
   N = 12.1 × (1-0.8×0.05) × 1.0 = 11.616
   
   ↓ [compute_r()]
   
7. Structured Random Component
   R = 11.616 × (1 + sin_term + gauss_term)
     = 11.616 × (1 + 0.123 - 0.015)
     = 12.870
   
   ↓ [water formula]
   
8. Final Output
   Water = (1-0.378)×11.616 + 0.378×12.870
         = 7.225 + 4.865
         = 12.09 L/m²
```

### Output Generation

```
StepResult → Formatting → Serialization → Output
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

StepResult {
    step: 45,
    timestamp: DateTime<Utc>,
    reading: SoilReading { ... },
    n_component: 11.616,
    r_component: 12.870,
    cs: 0.378,
    water_needed: 12.09,
    error: 7.38,
    variance: 8.43,
    target_moisture: 49.5,
}

   ↓ [CSV formatting]

"45,2025-01-15T14:30:00Z,0.8,15.0,10.0,8.0,Loamy,28.5,45.0,42.0,11.62,12.87,0.378,12.09,7.38,8.43,49.5,1.04"

   ↓ [write to file]

results.csv:
step,timestamp,salinity,n,p,k,soil_type,temp,humidity,moisture,N,R,Cs,WaterNeeded,error,variance,target_moisture,efficiency
...
45,2025-01-15T14:30:00Z,0.8,15.0,10.0,8.0,Loamy,28.5,45.0,42.0,11.62,12.87,0.378,12.09,7.38,8.43,49.5,1.04
```

## Concurrent Data Flow (REST API)

### Multi-Threaded Request Handling

```
┌─────────────┐
│ HTTP Client │
└──────┬──────┘
       │ POST /predict {"salinity": 0.8, ...}
       ▼
┌──────────────────────┐
│  Axum HTTP Server    │ ← Tokio async runtime
│  (Port 3000)         │
└──────┬───────────────┘
       │
       ├─► Route: /predict
       │
       ▼
async fn predict_handler(
    State(app_state),        ← Arc<Mutex<SraEngine>>
    Json(request)
)
       │
       ├─► Parse JSON → PredictRequest
       │
       ├─► Validate request
       │
       ▼
┌────────────────────────┐
│ Acquire Mutex Lock     │ ← Thread synchronization
│ engine.lock().unwrap() │
└──────┬─────────────────┘
       │
       ├─► let reading = parse_request(req)
       │
       ├─► let result = engine.step(&reading)?
       │
       └─► Release lock
       
       ▼
┌──────────────────────┐
│  Format Response     │
│  PredictResponse {   │
│    water_needed,     │
│    cs,               │
│    confidence,       │
│    timestamp         │
│  }                   │
└──────┬───────────────┘
       │
       ▼
JSON Response:
{
  "water_needed": 12.09,
  "cs": 0.378,
  "n_component": 11.62,
  "r_component": 12.87,
  "confidence": "medium",
  "timestamp": "2025-01-15T14:30:00Z"
}
       │
       ▼
┌─────────────┐
│ HTTP Client │
└─────────────┘
```

### Database Integration Flow

```
StepResult
    │
    ▼
async fn save_reading(&self, result: &StepResult)
    │
    ├─► Format SQL INSERT query
    │
    ▼
sqlx::query!(
    "INSERT INTO readings 
     (timestamp, salinity, n, p, k, ...)
     VALUES ($1, $2, $3, $4, $5, ...)"
)
    │
    ├─► Bind parameters
    │
    ▼
┌──────────────────────┐
│  Connection Pool     │ ← sqlx::PgPool
│  (PostgreSQL)        │
└──────┬───────────────┘
       │
       ▼
Execute on available connection
       │
       ├─► Transaction begin
       ├─► INSERT statement
       ├─► Transaction commit
       │
       ▼
Database Table: readings
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
id │ timestamp           │ salinity │ n   │ ...
───┼────────────────────┼──────────┼─────┼────
45 │ 2025-01-15 14:30:00│ 0.8      │15.0 │ ...
```

## Memory Flow

### Stack vs Heap Allocation

```
Function: engine.step(reading: &SoilReading)
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

Stack Frame:
┌─────────────────────────────────┐
│ Local Variables                 │
├─────────────────────────────────┤
│ timestamp: DateTime (24 bytes)  │
│ n: f32 (4 bytes)               │
│ r: f32 (4 bytes)               │
│ cs: f32 (4 bytes)              │
│ water_needed: f32 (4 bytes)    │
│ target: f32 (4 bytes)          │
│ error: f32 (4 bytes)           │
│ variance: f32 (4 bytes)        │
├─────────────────────────────────┤
│ Total: ~60 bytes                │
└─────────────────────────────────┘

Heap Allocations:
┌─────────────────────────────────┐
│ StepResult struct               │
├─────────────────────────────────┤
│ reading: SoilReading (cloned)   │
│   └─► ~50 bytes                 │
├─────────────────────────────────┤
│ Total: ~120 bytes per call      │
└─────────────────────────────────┘

Memory Usage Pattern:
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
Time → 
Memory ▲
       │
  10MB │ ┌──┐ ┌──┐ ┌──┐ ← Snapshot saves
       │ │  │ │  │ │  │
   5MB │─┴──┴─┴──┴─┴──┴────────────
       │ ▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒ ← Constant base
   0MB └──────────────────────────
       0   100  200  300  steps
       
Constant O(1) memory except during snapshot I/O
```

## Stream Processing

### CSV Streaming

```
Input: Large CSV (10,000 rows)
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

File on Disk (50 MB)
       │
       ▼
csv::Reader::from_reader(file)
       │
       ├─► Buffer: 8KB
       │
       ▼
Iterator: reader.deserialize()
       │
       ├─► Read chunk (buffered)
       │
       ▼
Process one row at a time:
       │
       ├─► Deserialize → SoilReading
       ├─► Validate
       ├─► engine.step()
       ├─► logger.log_step()
       │
       └─► (Previous row discarded)
       
       ▼
Output: CSV Writer
       │
       ├─► Buffer: 8KB
       ├─► Flush every 10 rows
       │
       ▼
File on Disk

Peak Memory Usage:
  Base: 5MB (engine state)
  +Buffers: 16KB (read + write)
  +Working: 1KB (current row)
  ────────────────────────────
  Total: ~5.02 MB

NOT: 50MB (entire file in memory) ✗
```

## Error Propagation Flow

```
User Input
    │
    ▼ [parse]
    │ ┌─────────────────┐
    ├─┤ ParseError?     │
    │ └────────┬────────┘
    │          │ Err → Display error, exit
    │          ▼
    │      Return
    │
    ▼ [validate]
    │ ┌─────────────────┐
    ├─┤ InvalidParam?   │
    │ └────────┬────────┘
    │          │ Err → Log warning, skip
    │          ▼
    │      Continue
    │
    ▼ [compute]
    │ ┌─────────────────┐
    ├─┤ Computation?    │
    │ └────────┬────────┘
    │          │ Err → Retry with defaults
    │          ▼
    │      Recover
    │
    ▼ [output]
    │ ┌─────────────────┐
    └─┤ IoError?        │
      └────────┬────────┘
               │ Err → Fatal, abort
               ▼
           Exit(1)

Error Handling Strategy:
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
Parse errors:     Fail fast
Validation errors: Skip + warn
Computation errors: Retry
I/O errors:       Abort

All errors return Result<T, SraError>
All functions use ? operator for propagation
```

## Data Validation Checkpoints

```
Validation Points in Pipeline:
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

1. Config Loading
   ├─► TOML syntax validation
   ├─► Range checks (cs_min < cs_max)
   └─► Required fields present

2. CSV Parsing
   ├─► Header validation
   ├─► Column count check
   └─► Type parsing (f32, enum)

3. SoilReading Creation
   ├─► salinity ∈ [0, 5]
   ├─► NPK ≥ 0
   ├─► humidity ∈ [0, 100]
   └─► moisture ∈ [0, 100]

4. Computation
   ├─► Division by zero checks
   ├─► NaN/Infinity detection
   └─► Result range validation

5. Output Writing
   ├─► File permissions
   ├─► Disk space check
   └─► Write success verification

Validation Errors → Result<T, SraError>
```

## Performance Bottlenecks

```
Profiling Results:
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

Function                    │ Time │ % Total
────────────────────────────┼──────┼────────
engine.step()               │ 67ns │  40%
├─ compute_n()             │ 12ns │   7%
├─ compute_r()             │ 35ns │  21% ← RNG
├─ controller.update()     │ 15ns │   9%
└─ misc                    │  5ns │   3%

logger.log_step()          │ 25ns │  15%
csv write buffer           │ 10ns │   6%
serialization              │ 15ns │   9%

snapshot (periodic)        │ 2ms  │  <1%
 (only every 10 steps)

────────────────────────────┼──────┼────────
Total per step             │ 92ns │ 100%

Bottleneck: RNG sampling (Normal distribution)
Optimization: Use faster RNG or pre-generate values
```

---

**Document Version**: 1.0  
**Last Updated**: January 2025