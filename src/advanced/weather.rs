use crate::error::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherForecast {
    pub days: Vec<DayForecast>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DayForecast {
    pub date: String,
    pub temperature_high: f32,
    pub temperature_low: f32,
    pub precipitation_mm: f32,
    pub humidity: f32,
    pub wind_speed: f32,         // km/h
    pub evapotranspiration: f32, // mm
}

impl Default for DayForecast {
    fn default() -> Self {
        Self {
            date: chrono::Utc::now().format("%Y-%m-%d").to_string(),
            temperature_high: 25.0,
            temperature_low: 15.0,
            precipitation_mm: 0.0,
            humidity: 50.0,
            wind_speed: 10.0,
            evapotranspiration: 5.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WaterAdjustment {
    pub base_recommendation: f32,
    pub weather_adjustment: f32,
    pub final_recommendation: f32,
    pub reasoning: String,
}

pub struct WeatherService {
    api_key: Option<String>,
    cache: Vec<WeatherForecast>,
}

impl WeatherService {
    pub fn new(api_key: Option<String>) -> Self {
        Self {
            api_key,
            cache: Vec::new(),
        }
    }

    /// Fetch weather forecast (stub - integrate with real API)
    pub async fn fetch_forecast(
        &mut self,
        latitude: f32,
        longitude: f32,
        days: usize,
    ) -> Result<WeatherForecast> {
        log::info!(
            "Fetching weather forecast for ({}, {}) - {} days",
            latitude,
            longitude,
            days
        );

        // TODO: Integrate with real weather API
        // Options: OpenWeather, Weather.gov, Visual Crossing, etc.

        if let Some(_key) = &self.api_key {
            // Stub: Would make actual API call here
            log::warn!("Weather API integration not yet implemented - using mock data");
        }

        // Generate mock forecast for now
        let forecast = self.generate_mock_forecast(days);
        self.cache.push(forecast.clone());

        Ok(forecast)
    }

    /// Calculate water adjustment based on forecast
    pub fn calculate_adjustment(
        &self,
        base_recommendation: f32,
        forecast: &WeatherForecast,
        lookahead_days: usize,
    ) -> WaterAdjustment {
        let days_to_check = lookahead_days.min(forecast.days.len());
        let relevant_days = &forecast.days[..days_to_check];

        let mut adjustment = 0.0;
        let mut reasons = Vec::new();

        // Check for rain
        let total_rain: f32 = relevant_days.iter().map(|d| d.precipitation_mm).sum();
        if total_rain > 0.0 {
            let rain_reduction = (total_rain * 0.8).min(base_recommendation * 0.5);
            adjustment -= rain_reduction;
            reasons.push(format!("Rain expected ({:.1}mm)", total_rain));
        }

        // Check for high evapotranspiration
        let avg_et: f32 = relevant_days
            .iter()
            .map(|d| d.evapotranspiration)
            .sum::<f32>()
            / relevant_days.len() as f32;
        if avg_et > 6.0 {
            let et_increase = (avg_et - 6.0) * 0.5;
            adjustment += et_increase;
            reasons.push(format!("High evapotranspiration ({:.1}mm/day)", avg_et));
        }

        // Check for hot dry weather
        let avg_temp_high: f32 = relevant_days
            .iter()
            .map(|d| d.temperature_high)
            .sum::<f32>()
            / relevant_days.len() as f32;
        let avg_humidity: f32 =
            relevant_days.iter().map(|d| d.humidity).sum::<f32>() / relevant_days.len() as f32;

        if avg_temp_high > 30.0 && avg_humidity < 40.0 {
            adjustment += 2.0;
            reasons.push("Hot and dry conditions".to_string());
        }

        // Check for wind
        let avg_wind: f32 =
            relevant_days.iter().map(|d| d.wind_speed).sum::<f32>() / relevant_days.len() as f32;
        if avg_wind > 20.0 {
            adjustment += 1.0;
            reasons.push("High wind speeds".to_string());
        }

        let final_recommendation = (base_recommendation + adjustment).max(0.0);

        let reasoning = if reasons.is_empty() {
            "No significant weather adjustments needed".to_string()
        } else {
            reasons.join(", ")
        };

        WaterAdjustment {
            base_recommendation,
            weather_adjustment: adjustment,
            final_recommendation,
            reasoning,
        }
    }

    /// Generate mock forecast for testing
    fn generate_mock_forecast(&self, days: usize) -> WeatherForecast {
        let mut forecast_days = Vec::new();

        for i in 0..days {
            let date = chrono::Utc::now() + chrono::Duration::days(i as i64);

            // Vary conditions slightly
            let temp_var = (i as f32 * 0.5).sin() * 5.0;
            let rain_chance = if i == 2 || i == 5 { 10.0 } else { 0.0 };

            forecast_days.push(DayForecast {
                date: date.format("%Y-%m-%d").to_string(),
                temperature_high: 25.0 + temp_var,
                temperature_low: 15.0 + temp_var * 0.5,
                precipitation_mm: rain_chance,
                humidity: 50.0 + (i as f32 * 2.0),
                wind_speed: 10.0 + (i as f32 * 1.5),
                evapotranspiration: 5.0 + temp_var * 0.2,
            });
        }

        WeatherForecast {
            days: forecast_days,
        }
    }

    /// Load forecast from JSON file
    pub fn load_forecast_from_file(path: &str) -> Result<WeatherForecast> {
        let contents = std::fs::read_to_string(path)?;
        let forecast: WeatherForecast = serde_json::from_str(&contents)?;
        Ok(forecast)
    }

    /// Save forecast to JSON file
    pub fn save_forecast(&self, forecast: &WeatherForecast, path: &str) -> Result<()> {
        let json = serde_json::to_string_pretty(forecast)?;
        std::fs::write(path, json)?;
        Ok(())
    }
}

/// Weather-aware water recommendation
pub fn weather_aware_recommendation(
    base_water: f32,
    forecast: &WeatherForecast,
    lookahead_days: usize,
) -> f32 {
    let service = WeatherService::new(None);
    let adjustment = service.calculate_adjustment(base_water, forecast, lookahead_days);
    adjustment.final_recommendation
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_weather_fetch() {
        let mut service = WeatherService::new(None);
        let forecast = service.fetch_forecast(40.7128, -74.0060, 7).await.unwrap();
        assert_eq!(forecast.days.len(), 7);
    }

    #[test]
    fn test_adjustment_calculation() {
        let service = WeatherService::new(None);
        let forecast = service.generate_mock_forecast(7);

        let adjustment = service.calculate_adjustment(10.0, &forecast, 3);

        assert!(adjustment.final_recommendation >= 0.0);
        assert!(!adjustment.reasoning.is_empty());
    }

    #[test]
    fn test_rain_reduction() {
        let service = WeatherService::new(None);

        // Create forecast with heavy rain
        let mut forecast = service.generate_mock_forecast(3);
        forecast.days[0].precipitation_mm = 20.0;

        let adjustment = service.calculate_adjustment(15.0, &forecast, 3);

        // Should reduce water due to rain
        assert!(adjustment.weather_adjustment < 0.0);
        assert!(adjustment.final_recommendation < 15.0);
    }
}
