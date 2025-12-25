use crate::soil_data::{SoilReading, SoilType};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rand_distr::{Distribution, Normal};

pub struct SimulationGenerator {
    rng: StdRng,
    base_reading: SoilReading,
}

impl SimulationGenerator {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            base_reading: SoilReading::default(),
        }
    }

    pub fn with_base_reading(seed: u64, base: SoilReading) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            base_reading: base,
        }
    }

    /// Generate a soil reading with realistic variations
    pub fn generate_reading(&mut self, step: usize) -> SoilReading {
        let time_factor = step as f32 * 0.01;

        // Salinity: slow drift with noise
        let salinity_noise = Normal::new(0.0, 0.05).unwrap();
        let salinity = (self.base_reading.salinity
            + 0.1 * (time_factor * 0.1).sin()
            + salinity_noise.sample(&mut self.rng))
        .clamp(0.0, 3.0);

        // NPK: gradual depletion with noise
        let npk_noise = Normal::new(0.0, 1.0).unwrap();
        let depletion = (step as f32 * 0.002).min(0.3);

        let n =
            (self.base_reading.n * (1.0 - depletion) + npk_noise.sample(&mut self.rng)).max(5.0);

        let p = (self.base_reading.p * (1.0 - depletion * 0.8)
            + npk_noise.sample(&mut self.rng) * 0.5)
            .max(3.0);

        let k = (self.base_reading.k * (1.0 - depletion * 0.9)
            + npk_noise.sample(&mut self.rng) * 0.5)
            .max(2.0);

        // Temperature: diurnal variation
        let temp_noise = Normal::new(0.0, 2.0).unwrap();
        let temperature = (self.base_reading.temperature
            + 5.0 * (time_factor * 0.5).sin()
            + temp_noise.sample(&mut self.rng))
        .clamp(15.0, 40.0);

        // Humidity: inversely related to temperature
        let humidity_noise = Normal::new(0.0, 5.0).unwrap();
        let humidity = (60.0 - (temperature - 25.0) * 0.8 + humidity_noise.sample(&mut self.rng))
            .clamp(20.0, 90.0);

        // Moisture: influenced by previous irrigation (simplified)
        let moisture_noise = Normal::new(0.0, 3.0).unwrap();
        let moisture_decay = 0.98_f32.powi(step as i32 % 10);
        let moisture = (self.base_reading.moisture * moisture_decay
            + humidity * 0.1
            + moisture_noise.sample(&mut self.rng))
        .clamp(10.0, 90.0);

        // Soil type: occasional change (rare)
        let soil_type = if self.rng.gen::<f32>() < 0.01 {
            match self.rng.gen_range(0..6) {
                0 => SoilType::Sandy,
                1 => SoilType::Loamy,
                2 => SoilType::Clay,
                3 => SoilType::Silty,
                4 => SoilType::Peaty,
                _ => SoilType::Chalky,
            }
        } else {
            self.base_reading.soil_type
        };

        SoilReading {
            salinity,
            n,
            p,
            k,
            soil_type,
            temperature,
            humidity,
            moisture,
        }
    }

    /// Generate a sequence of readings
    pub fn generate_sequence(&mut self, count: usize) -> Vec<SoilReading> {
        (0..count).map(|step| self.generate_reading(step)).collect()
    }

    /// Generate readings with a specific environmental scenario
    pub fn generate_drought_scenario(&mut self, step: usize) -> SoilReading {
        let mut reading = self.generate_reading(step);
        reading.humidity *= 0.5;
        reading.moisture *= 0.6;
        reading.temperature += 5.0;
        reading
    }

    pub fn generate_flood_scenario(&mut self, step: usize) -> SoilReading {
        let mut reading = self.generate_reading(step);
        reading.humidity *= 1.3;
        reading.moisture = (reading.moisture * 1.5).min(95.0);
        reading.salinity *= 1.2;
        reading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reproducible_generation() {
        let mut gen1 = SimulationGenerator::new(42);
        let mut gen2 = SimulationGenerator::new(42);

        let reading1 = gen1.generate_reading(0);
        let reading2 = gen2.generate_reading(0);

        assert_eq!(reading1.salinity, reading2.salinity);
        assert_eq!(reading1.n, reading2.n);
    }

    #[test]
    fn test_reading_validity() {
        let mut gen = SimulationGenerator::new(42);

        for step in 0..100 {
            let reading = gen.generate_reading(step);
            assert!(reading.validate().is_ok());
        }
    }

    #[test]
    fn test_sequence_generation() {
        let mut gen = SimulationGenerator::new(42);
        let sequence = gen.generate_sequence(50);
        assert_eq!(sequence.len(), 50);
    }
}
