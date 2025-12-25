use crate::controller::EngineConfig;
use crate::error::Result;
use crate::soil_data::SoilReading;
use crate::sra_engine::{NoiseConfig, SimulationConfig, SraEngine};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Field {
    pub id: String,
    pub name: String,
    pub area: f32,     // hectares
    pub priority: f32, // 0.0 - 1.0
    pub current_reading: SoilReading,
    pub target_moisture: f32,
    pub engine_config: EngineConfig,
}

impl Field {
    pub fn new(id: String, name: String, area: f32, priority: f32, reading: SoilReading) -> Self {
        Self {
            id,
            name,
            area,
            priority,
            current_reading: reading,
            target_moisture: 50.0,
            engine_config: EngineConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaterAllocation {
    pub field_id: String,
    pub water_amount: f32, // L/m²
    pub total_volume: f32, // liters (amount * area * 10000)
    pub priority_score: f32,
    pub urgency: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationResult {
    pub allocations: Vec<WaterAllocation>,
    pub total_water_used: f32,
    pub budget_utilized: f32, // percentage
    pub fields_satisfied: usize,
}

pub struct MultiFieldOptimizer {
    fields: Vec<Field>,
    total_water_budget: f32, // liters per day
    noise_config: NoiseConfig,
    sim_config: SimulationConfig,
}

impl MultiFieldOptimizer {
    pub fn new(fields: Vec<Field>, total_water_budget: f32) -> Self {
        Self {
            fields,
            total_water_budget,
            noise_config: NoiseConfig::default(),
            sim_config: SimulationConfig::default(),
        }
    }

    pub fn with_configs(
        fields: Vec<Field>,
        total_water_budget: f32,
        noise_config: NoiseConfig,
        sim_config: SimulationConfig,
    ) -> Self {
        Self {
            fields,
            total_water_budget,
            noise_config,
            sim_config,
        }
    }

    /// Optimize water allocation across all fields
    pub fn optimize(&self) -> Result<OptimizationResult> {
        log::info!(
            "Optimizing water allocation for {} fields",
            self.fields.len()
        );
        log::info!("Total water budget: {:.2} L", self.total_water_budget);

        // Step 1: Calculate water needs for each field
        let mut field_needs = Vec::new();

        for field in &self.fields {
            let mut engine = SraEngine::new(
                field.engine_config.clone(),
                self.noise_config.clone(),
                self.sim_config.clone(),
            );

            let result = engine.step(&field.current_reading)?;

            // Calculate urgency based on moisture deficit
            let moisture_deficit = field.target_moisture - field.current_reading.moisture;
            let urgency = (moisture_deficit / 50.0).clamp(0.0, 1.0);

            // Priority score combines field priority and urgency
            let priority_score = field.priority * 0.6 + urgency * 0.4;

            // Total volume needed for this field
            let area_m2 = field.area * 10000.0; // hectares to m²
            let total_volume = result.water_needed * area_m2;

            field_needs.push((
                field.id.clone(),
                result.water_needed,
                total_volume,
                priority_score,
                urgency,
            ));
        }

        // Step 2: Sort by priority score (highest first)
        field_needs.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap());

        // Step 3: Allocate water using priority-weighted distribution
        let mut allocations = Vec::new();
        let mut remaining_budget = self.total_water_budget;

        // First pass: satisfy high priority fields fully
        for (field_id, water_per_m2, total_volume, priority_score, urgency) in &field_needs {
            if priority_score > &0.7 && remaining_budget >= *total_volume {
                allocations.push(WaterAllocation {
                    field_id: field_id.clone(),
                    water_amount: *water_per_m2,
                    total_volume: *total_volume,
                    priority_score: *priority_score,
                    urgency: *urgency,
                });
                remaining_budget -= total_volume;
            }
        }

        // Second pass: distribute remaining water proportionally
        let remaining_fields: Vec<_> = field_needs
            .iter()
            .filter(|(id, _, _, _, _)| !allocations.iter().any(|a| &a.field_id == id))
            .collect();

        if !remaining_fields.is_empty() && remaining_budget > 0.0 {
            let total_priority: f32 = remaining_fields.iter().map(|(_, _, _, p, _)| p).sum();

            for (field_id, _water_per_m2, _total_volume, priority_score, urgency) in
                remaining_fields
            {
                let proportion = priority_score / total_priority;
                let allocated_volume = remaining_budget * proportion;

                // Calculate actual water per m² based on allocated volume
                let field = self.fields.iter().find(|f| &f.id == field_id).unwrap();
                let area_m2 = field.area * 10000.0;
                let allocated_per_m2 = allocated_volume / area_m2;

                allocations.push(WaterAllocation {
                    field_id: field_id.clone(),
                    water_amount: allocated_per_m2,
                    total_volume: allocated_volume,
                    priority_score: *priority_score,
                    urgency: *urgency,
                });
            }
        }

        // Count fields that received at least 80% of their water requirement
        let mut fields_satisfied = 0;
        for alloc in &allocations {
            // Find the original water need for this field
            if let Some((_, water_per_m2, _, _, _)) = field_needs
                .iter()
                .find(|(id, _, _, _, _)| id == &alloc.field_id)
            {
                if alloc.water_amount >= water_per_m2 * 0.8 {
                    fields_satisfied += 1;
                }
            }
        }

        let total_water_used: f32 = allocations.iter().map(|a| a.total_volume).sum();
        let budget_utilized = (total_water_used / self.total_water_budget) * 100.0;

        log::info!("Optimization complete:");
        log::info!(
            "  - Water used: {:.2} L ({:.1}%)",
            total_water_used,
            budget_utilized
        );
        log::info!(
            "  - Fields satisfied: {}/{}",
            fields_satisfied,
            self.fields.len()
        );

        Ok(OptimizationResult {
            allocations,
            total_water_used,
            budget_utilized,
            fields_satisfied,
        })
    }

    /// Add a new field to the optimizer
    pub fn add_field(&mut self, field: Field) {
        self.fields.push(field);
    }

    /// Update field reading
    pub fn update_field_reading(&mut self, field_id: &str, reading: SoilReading) -> Result<()> {
        if let Some(field) = self.fields.iter_mut().find(|f| f.id == field_id) {
            field.current_reading = reading;
            Ok(())
        } else {
            Err(crate::error::SraError::StateNotFound(format!(
                "Field not found: {}",
                field_id
            )))
        }
    }

    /// Generate optimization report
    pub fn generate_report(&self, result: &OptimizationResult) -> String {
        let mut report = String::new();

        report.push_str("\n╔═════════════════════════════════════════════════════╗\n");
        report.push_str("║       Multi-Field Water Allocation Report            ║\n");
        report.push_str("╚═════════════════════════════════════════════════════╝\n\n");

        report.push_str("💧 Water Budget:\n");
        report.push_str(&format!(
            "   • Total Budget:    {:.0} L\n",
            self.total_water_budget
        ));
        report.push_str(&format!(
            "   • Water Used:      {:.0} L\n",
            result.total_water_used
        ));
        report.push_str(&format!(
            "   • Utilization:     {:.1}%\n",
            result.budget_utilized
        ));
        report.push_str(&format!(
            "   • Fields Satisfied: {}/{}\n\n",
            result.fields_satisfied,
            self.fields.len()
        ));

        report.push_str("🌾 Field Allocations:\n");
        for alloc in &result.allocations {
            let field = self.fields.iter().find(|f| f.id == alloc.field_id).unwrap();
            report.push_str(&format!("\n   📍 {} ({})\n", field.name, field.id));
            report.push_str(&format!("      • Area:         {:.2} ha\n", field.area));
            report.push_str(&format!("      • Priority:     {:.2}\n", field.priority));
            report.push_str(&format!("      • Urgency:      {:.2}\n", alloc.urgency));
            report.push_str(&format!(
                "      • Water/m²:     {:.2} L\n",
                alloc.water_amount
            ));
            report.push_str(&format!(
                "      • Total Volume: {:.0} L\n",
                alloc.total_volume
            ));
        }

        report.push_str("\n✅ Optimization Complete\n");

        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_multi_field_optimization() {
        let field1 = Field::new(
            "F1".to_string(),
            "North Field".to_string(),
            1.0,
            0.9,
            SoilReading::default(),
        );

        let field2 = Field::new(
            "F2".to_string(),
            "South Field".to_string(),
            2.0,
            0.5,
            SoilReading {
                moisture: 25.0, // Very dry
                ..Default::default()
            },
        );

        let optimizer = MultiFieldOptimizer::new(
            vec![field1, field2],
            100000.0, // 100,000 liters
        );

        let result = optimizer.optimize().unwrap();

        assert_eq!(result.allocations.len(), 2);
        assert!(result.total_water_used > 0.0);
        assert!(result.budget_utilized <= 100.0);
    }
}
