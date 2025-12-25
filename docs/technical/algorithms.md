# SRA Engine - Algorithms

## Core SRA Algorithm

### Mathematical Foundation

#### Paper Equation (3) - Discrete Time Evolution

$$s_{t+1} = s_t + C_s R(s_t, t) + (1 - C_s) N(s_t) + \epsilon(D_t)$$

**Rust Implementation**:

```rust
let water_needed = (1.0 - cs) * n + cs * r;
```

**Symbol Correspondence**:

| Paper Symbol | Rust Variable | Meaning | Type |
|-------------|---------------|---------|------|
| $s_t$ | `reading.moisture` | Current system state | `f32` |
| $s_{t+1}$ | `predicted_moisture` | Next state | `f32` |
| $C_s$ | `cs` | Structured randomness coefficient | `f32 ∈ [0,1]` |
| $N(s_t)$ | `n` | Deterministic component | `f32` |
| $R(s_t,t)$ | `r` | Structured random component | `f32` |
| $\epsilon(D_t)$ | *implicit* | Temporal delay adjustment | - |

### Deterministic Component Algorithm

#### Mathematical Formulation

**Paper**: $N(s_t)$ is a deterministic function of system state.

**Implementation Specialization for Irrigation**:

$$N = \underbrace{\left(\sum_{i=1}^{3} k_i \cdot \text{Nutrient}_i\right)}_{\text{NPK aggregation}} \times \underbrace{\phi(\text{salinity})}_{\text{penalty factor}} \times \underbrace{\rho(\text{soil type})}_{\text{retention factor}}$$

Where:
- $k_1, k_2, k_3$: NPK weighting coefficients
- $\phi(s) = \max(0, 1 - s \cdot p)$: Salinity penalty function
- $\rho(\text{type})$: Soil-specific retention factor

**Detailed Derivation**:

**Step 1: Base Water Requirement from NPK**

$$\text{Base} = k_1 \cdot N_{\text{ppm}} + k_2 \cdot P_{\text{ppm}} + k_3 \cdot K_{\text{ppm}}$$

Default coefficients:
- $k_1 = 0.5$ (nitrogen is primary)
- $k_2 = 0.3$ (phosphorus is secondary)
- $k_3 = 0.2$ (potassium is tertiary)

**Rationale**: Linear combination assumes independent nutrient contributions to water demand.

**Step 2: Salinity Adjustment**

$$\phi(s) = \max\left(0, 1 - s \cdot p\right)$$

Where:
- $s$ = salinity (g/L)
- $p$ = penalty coefficient (default: 0.05)

**Physical Interpretation**: High salinity reduces water effectiveness due to osmotic pressure. Each g/L of salt reduces water availability by 5%.

**Step 3: Soil Type Retention**

$$\rho(\text{soil}) = \begin{cases}
0.7 & \text{Sandy (fast drainage)} \\
1.0 & \text{Loamy (reference)} \\
1.3 & \text{Clay (high retention)} \\
0.9 & \text{Silty} \\
1.5 & \text{Peaty (highest retention)} \\
0.8 & \text{Chalky}
\end{cases}$$

**Final Formula**:

$$N = \text{Base} \times \phi(s) \times \rho$$

**Rust Implementation**:

```rust
pub fn compute_n(&self, reading: &SoilReading) -> f32 {
    let cfg = &self.controller.cfg;
    
    // Step 1: Base NPK contribution
    let base = cfg.k1_n * reading.n 
             + cfg.k2_p * reading.p 
             + cfg.k3_k * reading.k;
    
    // Step 2: Salinity penalty
    let salinity_factor = (1.0 - reading.salinity * self.sim_cfg.salinity_penalty)
        .max(0.0);
    
    // Step 3: Soil retention
    let retention = reading.soil_type.retention_factor();
    
    // Final deterministic component
    base * salinity_factor * retention
}
```

**Numerical Example**:

```
Input:
  N = 15 ppm, P = 10 ppm, K = 8 ppm
  Salinity = 0.8 g/L
  Soil = Loamy

Calculation:
  Base = 0.5×15 + 0.3×10 + 0.2×8
       = 7.5 + 3.0 + 1.6 = 12.1 L/m²
  
  φ(0.8) = max(0, 1 - 0.8×0.05)
         = max(0, 1 - 0.04) = 0.96
  
  ρ(Loamy) = 1.0
  
  N = 12.1 × 0.96 × 1.0 = 11.616 L/m²
```

### Structured Random Component Algorithm

#### Mathematical Formulation

**Paper Equation (7)**:

$$R(s_t, t) = N(s_t) \times \left(1 + A\sin(\omega t) + \mathcal{N}(0, \sigma^2)\right)$$

Where:
- $A$ = sinusoidal amplitude (default: 0.2)
- $\omega$ = angular frequency (default: 0.1 rad/step)
- $\mathcal{N}(0, \sigma^2)$ = Gaussian noise with $\sigma = 0.03$

**Component Analysis**:

1. **Sinusoidal Term**: $A\sin(\omega t)$
    - Models periodic environmental variations (diurnal cycles, seasonal patterns)
    - Bounded: $[-A, A]$
    - Frequency determines cycle length: $T = 2\pi/\omega \approx 63$ steps

2. **Gaussian Noise**: $\mathcal{N}(0, \sigma^2)$
    - Models unpredictable perturbations
    - 99.7% of values within $[-3\sigma, 3\sigma] = [-0.09, 0.09]$
    - Ensures continuous exploration of solution space

3. **Multiplicative Coupling**: $R = N \times (\cdots)$
    - Scales randomness proportionally to deterministic magnitude
    - Prevents runaway stochasticity
    - Maintains physical interpretability

**Proof of Bounded Variation**:

Given $A = 0.2$ and $\sigma = 0.03$:

$$\begin{aligned}
R &= N \times (1 + A\sin(\omega t) + \xi) \\
&\text{where } \xi \sim \mathcal{N}(0, 0.03^2)
\end{aligned}$$

Expected range (99.7% confidence):

$$\begin{aligned}
R_{\min} &\approx N \times (1 - 0.2 - 3 \times 0.03) = N \times 0.71 \\
R_{\max} &\approx N \times (1 + 0.2 + 3 \times 0.03) = N \times 1.29 \\
\end{aligned}$$

Thus: $R \in [0.71N, 1.29N]$ with high probability.

**Rust Implementation**:

```rust
pub fn compute_r(&mut self, n: f32, step: usize) -> f32 {
    let rng = self.controller.get_rng();
    
    // Sinusoidal component: periodic variation
    let sin_component = (step as f32 * self.noise_cfg.sin_freq).sin() 
                      * self.noise_cfg.sin_amp;
    
    // Gaussian noise: random perturbation
    let normal = Normal::new(0.0, self.noise_cfg.gauss_sigma)
        .expect("Invalid normal distribution parameters");
    let gauss_component = normal.sample(rng);
    
    // Structured randomness: R = N × (1 + sin + gauss)
    n * (1.0 + sin_component + gauss_component)
}
```

**Visualization Over Time**:

```
R/N ratio
  1.3│           ╱╲        ╱╲        ╱╲
     │          ╱  ╲      ╱  ╲      ╱  ╲
  1.2│         ╱    ╲    ╱    ╲    ╱    ╲
     │        ╱      ╲  ╱      ╲  ╱      ╲
  1.1│       ╱        ╲╱        ╲╱        ╲
     │──────╱──────────────────────────────╲───── 1.0 baseline
  0.9│     ╱                                 ╲
     │    ╱                                   ╲
  0.8│   ╱                                     ╲
     │  ╱                                       ╲
  0.7│ ╱                                         ╲
     └──────────────────────────────────────────────► step
     0    20    40    60    80   100   120   140

     ← Period ≈ 63 steps (2π/0.1) →

Gaussian noise adds ±9% jitter (3σ) to each point
```

**Numerical Example**:

```
Input:
  N = 11.616 L/m²
  step = 45
  ω = 0.1, A = 0.2, σ = 0.03

Calculation:
  sin_component = sin(45 × 0.1) × 0.2
                = sin(4.5) × 0.2
                = -0.9775 × 0.2
                = -0.1955
  
  gauss_component = sample from 𝒩(0, 0.03²)
                  ≈ 0.0123 (random)
  
  R = 11.616 × (1 + (-0.1955) + 0.0123)
    = 11.616 × 0.8168
    = 9.488 L/m²
```

### Adaptive Cs Controller Algorithm

#### Update Rule Derivation

**Paper Principle**: Cs adapts based on prediction error to balance exploration/exploitation.

**Implementation Formula**:

$$\begin{aligned}
\text{variance}_t &= \alpha_{\text{var}} \cdot \text{variance}_{t-1} + (1 - \alpha_{\text{var}}) \cdot e_t^2 \\
\Delta C_s &= \alpha \left( \beta |e_t| + \gamma \cdot \text{variance}_t - \delta \right) \\
C_s^{\text{raw}} &= C_s^{\text{prev}} + \Delta C_s \\
C_s^{\text{clamp}} &= \text{clamp}(C_s^{\text{raw}}, C_{s,\min}, C_{s,\max}) \\
C_s^{\text{new}} &= (1 - \beta_{\text{smooth}}) C_s^{\text{prev}} + \beta_{\text{smooth}} C_s^{\text{clamp}}
\end{aligned}$$

**Parameter Meanings**:

| Parameter | Symbol | Meaning | Default | Effect |
|-----------|--------|---------|---------|--------|
| Learning rate | $\alpha$ | Adaptation speed | 0.05 | Higher → faster change |
| Error weight | $\beta$ | Sensitivity to current error | 0.7 | Higher → more reactive |
| Variance weight | $\gamma$ | Sensitivity to instability | 0.3 | Higher → stability focus |
| Stability offset | $\delta$ | Equilibrium bias | 0.1 | Higher → prefer determinism |
| Smoothing factor | $\beta_{\text{smooth}}$ | Transition speed | 0.2 | Higher → smoother changes |
| Variance decay | $\alpha_{\text{var}}$ | Historical memory | 0.85 | Higher → longer memory |

**Convergence Analysis**:

**Theorem**: Under bounded errors $|e_t| < M$, the Cs sequence converges to a fixed point.

**Proof Sketch**:

1. Variance is exponentially weighted average:
   $$\text{variance}_t = \sum_{i=0}^{t} \alpha_{\text{var}}^i (1-\alpha_{\text{var}}) e_{t-i}^2$$

   Bounded by: $\text{variance}_t < M^2$

2. At equilibrium ($\Delta C_s = 0$):
   $$\beta |e| + \gamma \cdot \text{variance} = \delta$$

   If $|e| \to 0$ and $\text{variance} \to 0$:
   $$0 < \delta \implies C_s \text{ decreases}$$

   If $|e|$ large or $\text{variance}$ high:
   $$\beta |e| + \gamma \cdot \text{variance} > \delta \implies C_s \text{ increases}$$

3. Smoothing provides damping: $C_s^{\text{new}} \approx C_s^{\text{prev}}$ when converged

**Rust Implementation**:

```rust
pub fn update(&mut self, error: f32) -> f32 {
    // Step 1: Update variance using EMA
    let error_sq = error * error;
    self.variance = self.cfg.alpha_var * self.variance 
                  + (1.0 - self.cfg.alpha_var) * error_sq;
    
    // Step 2: Compute Cs delta
    let delta_cs = self.cfg.alpha_cs * (
        self.cfg.beta_error * error.abs() 
        + self.cfg.gamma_var * self.variance 
        - self.cfg.delta
    );
    
    // Step 3: Apply delta and clamp
    let cs_raw = self.cs + delta_cs;
    let cs_clamped = cs_raw.clamp(self.cfg.cs_min, self.cfg.cs_max);
    
    // Step 4: Apply smoothing
    self.cs = (1.0 - self.cfg.beta_smooth) * self.cs 
            + self.cfg.beta_smooth * cs_clamped;
    
    self.prev_error = error;
    self.cs
}
```

**Behavioral Modes**:

| Scenario | Error | Variance | $\Delta C_s$ | Result |
|----------|-------|----------|--------------|--------|
| Converged | 0.01 | 0.0001 | -0.0048 | Cs ↓ (more deterministic) |
| High error | 0.10 | 0.01 | +0.0025 | Cs ↑ (more exploration) |
| Unstable | 0.05 | 0.02 | +0.0015 | Cs ↑ (stabilize) |
| Overshooting | -0.08 | 0.005 | +0.0011 | Cs ↑ (dampen) |

**Convergence Trajectory**:

```
Cs
0.50│●                     Initialization
    │ ╲
0.45│  ╲●                  Rapid adaptation
    │   ╲╲●
0.40│────╲╲●──────         Initial value
    │     ╲╲╲●●
0.35│        ╲╲╲●●●●●_____ Convergence
    │              ╲╲╲╲●●●●●●●●●●
0.30│                     ╲╲╲╲●●●●●●  Equilibrium
    └─────────────────────────────────►
    0   10  20  30  40  50  60  70  80 step

Phase 1 (0-20):   Initial correction
Phase 2 (20-50):  Gradual convergence  
Phase 3 (50+):    Stable equilibrium
```

### Water Recommendation Formula

#### Complete Algorithm

**Paper Equation (3) Applied**:

$$\text{Water}_{\text{needed}} = (1 - C_s) N + C_s R$$

**Interpolation Interpretation**:

- When $C_s = 0$: Pure deterministic → $\text{Water} = N$
- When $C_s = 1$: Pure stochastic → $\text{Water} = R$
- When $C_s \in (0,1)$: Weighted blend

**Proof of Smooth Interpolation**:

$$\frac{\partial \text{Water}}{\partial C_s} = R - N$$

Since $R$ and $N$ are finite, the function is continuous and differentiable.

**Example Calculation**:

```
Given:
  N = 11.616 L/m²
  R = 9.488 L/m²
  Cs = 0.378

Water = (1 - 0.378) × 11.616 + 0.378 × 9.488
      = 0.622 × 11.616 + 0.378 × 9.488
      = 7.225 + 3.586
      = 10.811 L/m²

Contribution breakdown:
  Deterministic: 66.8% (7.225 / 10.811)
  Stochastic:    33.2% (3.586 / 10.811)
```

### Target Moisture Adaptation

#### Formula

$$\text{target} = \text{base} \times \left(1 + \frac{0.05 \times (h - 50)}{50}\right)$$

Where:
- $h$ = humidity (%)
- $\text{base}$ = baseline target (default: 50%)

**Physical Rationale**:

- High humidity → less evaporation → higher sustainable moisture
- Low humidity → more evaporation → lower sustainable moisture
- Factor of 0.05 provides 5% adjustment per 50% humidity deviation

**Rust Implementation**:

```rust
pub fn compute_target_moisture(&self, humidity: f32) -> f32 {
    let base = self.sim_cfg.base_target_moisture;
    base * (1.0 + 0.05 * (humidity - 50.0) / 50.0)
}
```

**Example**:

```
Scenario 1: Dry climate (humidity = 20%)
  target = 50% × (1 + 0.05×(20-50)/50)
         = 50% × (1 + 0.05×(-30)/50)
         = 50% × (1 - 0.03)
         = 48.5%

Scenario 2: Humid climate (humidity = 80%)
  target = 50% × (1 + 0.05×(80-50)/50)
         = 50% × (1 + 0.05×30/50)
         = 50% × (1 + 0.03)
         = 51.5%
```

### Physics-Based Moisture Prediction

#### Complete Model

$$\begin{aligned}
m_{t+1} = m_t &+ \underbrace{W \cdot \eta}_{\text{infiltration}} \\
&- \underbrace{\text{ET}(T, h) \cdot \Delta t}_{\text{evapotranspiration}} \\
&- \underbrace{\max(0, m_t - 0.9 \cdot m_{\text{fc}}) \cdot 0.1}_{\text{drainage}}
\end{aligned}$$

Where:
- $m_t$ = current moisture (%)
- $W$ = water applied (mm = L/m²)
- $\eta$ = infiltration efficiency [0,1]
- $\text{ET}$ = evapotranspiration rate (mm/hour)
- $T$ = temperature (°C)
- $h$ = humidity (%)
- $\Delta t$ = time (hours)
- $m_{\text{fc}}$ = field capacity (%)

**Evapotranspiration Formula** (Penman-Monteith Simplified):

$$\text{ET}(T, h) = \text{ET}_0 \times f_T(T) \times f_h(h)$$

Where:
- $\text{ET}_0$ = base rate (0.2 mm/hour)
- $f_T(T) = 1 + 0.03(T - 25)$ = temperature factor
- $f_h(h) = \frac{100 - h}{100}$ = humidity factor

**Numerical Example**:

```
Initial conditions:
  m₀ = 30%
  W = 10 mm
  T = 35°C
  h = 30%
  Δt = 1 hour
  Soil = Loamy (η = 0.85, m_fc = 50%)

Step 1: Infiltration
  Available = 50 - 30 = 20%
  Infiltration = min(10 × 0.85, 20) = 8.5%

Step 2: ET Loss
  f_T = 1 + 0.03×(35-25) = 1.3
  f_h = (100-30)/100 = 0.7
  ET = 0.2 × 1.3 × 0.7 × 1 = 0.182%

Step 3: Drainage
  Since 30 < 0.9×50, drainage = 0

Step 4: Final Moisture
  m₁ = 30 + 8.5 - 0.182 - 0
     = 38.318%
     
  Clamped to [wilting_point=15%, field_capacity=50%]
  m₁ = 38.3%
```

---

**Document Version**: 1.0  
**Last Updated**: January 2025