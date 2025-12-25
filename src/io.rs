use crate::controller::EngineConfig;
use crate::error::{Result, SraError};
use crate::soil_data::{SoilReading, SoilType};
use crate::sra_engine::{NoiseConfig, SimulationConfig};
use csv::ReaderBuilder;
use serde::Deserialize;
use std::fs;
use std::path::Path;

pub struct ConfigLoader;

impl ConfigLoader {
    pub fn load_engine_config<P: AsRef<Path>>(path: P) -> Result<EngineConfig> {
        let contents = fs::read_to_string(path)?;
        let config: EngineConfig = toml::from_str(&contents)?;
        Ok(config)
    }

    pub fn load_noise_config<P: AsRef<Path>>(path: P) -> Result<NoiseConfig> {
        let contents = fs::read_to_string(path)?;
        let config: NoiseConfig = toml::from_str(&contents)?;
        Ok(config)
    }

    pub fn load_simulation_config<P: AsRef<Path>>(path: P) -> Result<SimulationConfig> {
        let contents = fs::read_to_string(path)?;
        let config: SimulationConfig = toml::from_str(&contents)?;
        Ok(config)
    }

    pub fn load_all_configs(
        config_dir: &str,
    ) -> Result<(EngineConfig, NoiseConfig, SimulationConfig)> {
        let engine_path = format!("{}/engine.toml", config_dir);
        let noise_path = format!("{}/noise.toml", config_dir);
        let sim_path = format!("{}/simulation.toml", config_dir);

        let engine_cfg = if Path::new(&engine_path).exists() {
            Self::load_engine_config(&engine_path)?
        } else {
            log::warn!("engine.toml not found, using defaults");
            EngineConfig::default()
        };

        let noise_cfg = if Path::new(&noise_path).exists() {
            Self::load_noise_config(&noise_path)?
        } else {
            log::warn!("noise.toml not found, using defaults");
            NoiseConfig::default()
        };

        let sim_cfg = if Path::new(&sim_path).exists() {
            Self::load_simulation_config(&sim_path)?
        } else {
            log::warn!("simulation.toml not found, using defaults");
            SimulationConfig::default()
        };

        Ok((engine_cfg, noise_cfg, sim_cfg))
    }
}

#[derive(Debug, Deserialize)]
struct CsvSoilReading {
    salinity: f32,
    n: f32,
    p: f32,
    k: f32,
    soil_type: String,
    temperature: f32,
    humidity: f32,
    moisture: f32,
}

impl CsvSoilReading {
    fn into_soil_reading(self) -> Result<SoilReading> {
        let soil_type = match self.soil_type.to_lowercase().as_str() {
            "sandy" => SoilType::Sandy,
            "loamy" => SoilType::Loamy,
            "clay" => SoilType::Clay,
            "silty" => SoilType::Silty,
            "peaty" => SoilType::Peaty,
            "chalky" => SoilType::Chalky,
            _ => {
                return Err(SraError::InvalidParameter(format!(
                    "Unknown soil type: {}",
                    self.soil_type
                )))
            }
        };

        Ok(SoilReading {
            salinity: self.salinity,
            n: self.n,
            p: self.p,
            k: self.k,
            soil_type,
            temperature: self.temperature,
            humidity: self.humidity,
            moisture: self.moisture,
        })
    }
}

pub struct SensorDataLoader;

impl SensorDataLoader {
    pub fn load_from_csv<P: AsRef<Path>>(path: P) -> Result<Vec<SoilReading>> {
        let file = fs::File::open(path)?;
        let mut reader = ReaderBuilder::new().has_headers(true).from_reader(file);

        let mut readings = Vec::new();
        for result in reader.deserialize() {
            let csv_reading: CsvSoilReading = result?;
            let reading = csv_reading.into_soil_reading()?;
            reading.validate().map_err(SraError::InvalidParameter)?;
            readings.push(reading);
        }

        Ok(readings)
    }

    pub fn load_single_reading<P: AsRef<Path>>(path: P) -> Result<SoilReading> {
        let contents = fs::read_to_string(path)?;
        let reading: SoilReading = serde_json::from_str(&contents)?;
        reading.validate().map_err(SraError::InvalidParameter)?;
        Ok(reading)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_configs() {
        let engine_cfg = EngineConfig::default();
        assert_eq!(engine_cfg.init_cs, 0.4);

        let noise_cfg = NoiseConfig::default();
        assert_eq!(noise_cfg.sin_freq, 0.1);

        let sim_cfg = SimulationConfig::default();
        assert_eq!(sim_cfg.steps, 500);
    }
}
