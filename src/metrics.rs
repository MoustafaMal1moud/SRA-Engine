use crate::error::Result;
use csv::ReaderBuilder;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize)]
struct LogRecord {
    step: usize,
    #[serde(rename = "Cs")]
    cs: f32,
    #[serde(rename = "N")]
    n: f32,
    #[serde(rename = "R")]
    r: f32,
    #[serde(rename = "WaterNeeded")]
    water_needed: f32,
    error: f32,
    efficiency: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemMetrics {
    pub total_steps: usize,
    pub avg_cs: f32,
    pub cs_stability: f32,
    pub randomness_eff: f32,
    pub energy_efficiency: f32,
    pub cs_entropy: f32,
    pub rmse: f32,
    pub mae: f32,
    pub avg_water_needed: f32,
    pub adaptation_rate: f32,
    pub error_metric: f32,
    pub stability_index: f32,
    pub system_health: f32,
}

pub struct MetricsCalculator {
    records: Vec<LogRecord>,
}

impl MetricsCalculator {
    pub fn from_csv<P: AsRef<Path>>(path: P) -> Result<Self> {
        let file = File::open(path)?;
        let mut reader = ReaderBuilder::new().has_headers(true).from_reader(file);

        let mut records = Vec::new();
        for result in reader.deserialize() {
            let record: LogRecord = result?;
            records.push(record);
        }

        Ok(Self { records })
    }

    pub fn calculate(&self) -> SystemMetrics {
        let n = self.records.len();
        if n == 0 {
            return SystemMetrics::default();
        }

        // Average Cs
        let avg_cs = self.records.iter().map(|r| r.cs).sum::<f32>() / n as f32;

        // Cs stability: 1 - variance of differences
        let cs_diffs: Vec<f32> = self
            .records
            .windows(2)
            .map(|w| (w[1].cs - w[0].cs).abs())
            .collect();

        let cs_diff_mean = if !cs_diffs.is_empty() {
            cs_diffs.iter().sum::<f32>() / cs_diffs.len() as f32
        } else {
            0.0
        };

        let cs_diff_var = if !cs_diffs.is_empty() {
            cs_diffs
                .iter()
                .map(|d| (d - cs_diff_mean).powi(2))
                .sum::<f32>()
                / cs_diffs.len() as f32
        } else {
            0.0
        };

        let cs_stability = (1.0 - cs_diff_var).max(0.0);

        // Randomness efficiency: |R| / (|R| + |N|)
        let randomness_eff = self
            .records
            .iter()
            .map(|r| r.r.abs() / (r.r.abs() + r.n.abs() + 1e-6))
            .sum::<f32>()
            / n as f32;

        // Energy efficiency: avg(WaterNeeded / N)
        let energy_efficiency = self.records.iter().map(|r| r.efficiency).sum::<f32>() / n as f32;

        // Cs entropy: -Σ(p_i * log(p_i))
        let cs_entropy = self.calculate_entropy();

        // RMSE and MAE
        let rmse = (self.records.iter().map(|r| r.error.powi(2)).sum::<f32>() / n as f32).sqrt();
        let mae = self.records.iter().map(|r| r.error.abs()).sum::<f32>() / n as f32;

        // Average water needed
        let avg_water_needed = self.records.iter().map(|r| r.water_needed).sum::<f32>() / n as f32;

        // Adaptation rate: average absolute change in Cs
        let adaptation_rate = if !cs_diffs.is_empty() {
            cs_diffs.iter().sum::<f32>() / cs_diffs.len() as f32
        } else {
            0.0
        };

        // Error metric: normalized RMSE
        let error_metric = rmse / (avg_water_needed + 1e-6);

        // Stability index: combination of Cs stability and low variance
        let stability_index = (cs_stability + (1.0 - adaptation_rate).max(0.0)) / 2.0;

        // System health: overall performance score (0-1)
        let system_health = (cs_stability * 0.3
            + (1.0 - error_metric.min(1.0)) * 0.3
            + stability_index * 0.2
            + energy_efficiency.min(2.0) * 0.1
            + randomness_eff * 0.1)
            .clamp(0.0, 1.0);

        SystemMetrics {
            total_steps: n,
            avg_cs,
            cs_stability,
            randomness_eff,
            energy_efficiency,
            cs_entropy,
            rmse,
            mae,
            avg_water_needed,
            adaptation_rate,
            error_metric,
            stability_index,
            system_health,
        }
    }

    fn calculate_entropy(&self) -> f32 {
        // Discretize Cs into bins for entropy calculation
        const BINS: usize = 10;
        let mut histogram = vec![0; BINS];

        for record in &self.records {
            let bin = ((record.cs * BINS as f32) as usize).min(BINS - 1);
            histogram[bin] += 1;
        }

        let total = self.records.len() as f32;
        let mut entropy = 0.0;

        for &count in &histogram {
            if count > 0 {
                let p = count as f32 / total;
                entropy -= p * p.ln();
            }
        }

        entropy
    }

    pub fn print_summary(&self) {
        let metrics = self.calculate();
        println!("\n=== SRA Engine Metrics Summary ===");
        println!("Total Steps:           {}", metrics.total_steps);
        println!("Average Cs:            {:.4}", metrics.avg_cs);
        println!("Cs Stability:          {:.4}", metrics.cs_stability);
        println!("Randomness Efficiency: {:.4}", metrics.randomness_eff);
        println!("Energy Efficiency:     {:.4}", metrics.energy_efficiency);
        println!("Cs Entropy:            {:.4}", metrics.cs_entropy);
        println!("RMSE:                  {:.4}", metrics.rmse);
        println!("MAE:                   {:.4}", metrics.mae);
        println!(
            "Avg Water Needed:      {:.2} L/m²",
            metrics.avg_water_needed
        );
        println!("Adaptation Rate:       {:.4}", metrics.adaptation_rate);
        println!("Error Metric:          {:.4}", metrics.error_metric);
        println!("Stability Index:       {:.4}", metrics.stability_index);
        println!("System Health:         {:.4}", metrics.system_health);
        println!("==================================\n");
    }
}

impl Default for SystemMetrics {
    fn default() -> Self {
        Self {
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
        }
    }
}
