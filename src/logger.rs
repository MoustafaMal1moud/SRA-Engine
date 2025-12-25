use crate::error::Result;
use crate::sra_engine::StepResult;
use csv::Writer;
use log::{debug, info};
use std::fs::File;
use std::path::Path;

pub struct CsvLogger {
    writer: Writer<File>,
}

impl CsvLogger {
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self> {
        let file = File::create(path)?;
        let mut writer = Writer::from_writer(file);

        // Write header
        writer.write_record([
            "step",
            "timestamp",
            "salinity",
            "n",
            "p",
            "k",
            "soil_type",
            "temp",
            "humidity",
            "moisture",
            "N",
            "R",
            "Cs",
            "WaterNeeded",
            "error",
            "variance",
            "target_moisture",
            "efficiency",
        ])?;

        writer.flush()?;

        Ok(Self { writer })
    }

    pub fn log_step(&mut self, result: &StepResult) -> Result<()> {
        let efficiency = if result.n_component != 0.0 {
            result.water_needed / result.n_component
        } else {
            1.0
        };

        self.writer.write_record(&[
            result.step.to_string(),
            result.timestamp.to_rfc3339(),
            format!("{:.2}", result.reading.salinity),
            format!("{:.1}", result.reading.n),
            format!("{:.1}", result.reading.p),
            format!("{:.1}", result.reading.k),
            format!("{:?}", result.reading.soil_type),
            format!("{:.1}", result.reading.temperature),
            format!("{:.1}", result.reading.humidity),
            format!("{:.2}", result.reading.moisture),
            format!("{:.2}", result.n_component),
            format!("{:.2}", result.r_component),
            format!("{:.4}", result.cs),
            format!("{:.2}", result.water_needed),
            format!("{:.4}", result.error),
            format!("{:.6}", result.variance),
            format!("{:.2}", result.target_moisture),
            format!("{:.4}", efficiency),
        ])?;

        // Flush every 10 steps for safety
        if result.step % 10 == 0 {
            self.writer.flush()?;
            info!(
                "Step={:4} | Cs={:.4} | N={:.2} | R={:.2} | Water={:.2} L/m² | Err={:.4}",
                result.step,
                result.cs,
                result.n_component,
                result.r_component,
                result.water_needed,
                result.error
            );
        } else {
            debug!(
                "Step={:4} | Cs={:.4} | Water={:.2} L/m²",
                result.step, result.cs, result.water_needed
            );
        }

        Ok(())
    }

    pub fn flush(&mut self) -> Result<()> {
        self.writer.flush()?;
        Ok(())
    }
}

impl Drop for CsvLogger {
    fn drop(&mut self) {
        let _ = self.writer.flush();
    }
}
