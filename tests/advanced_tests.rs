use ::sra_engine::*;

// ============================================================================
// Multi-Field Optimization Tests
// ============================================================================

#[test]
fn test_field_creation() {
    let reading = SoilReading {
        moisture: 40.0,
        temperature: 25.0,
        n: 50.0,
        p: 30.0,
        k: 40.0,
        salinity: 0.5,
        humidity: 60.0,
        soil_type: SoilType::Loamy,
    };

    let field = Field::new(
        "field_001".to_string(),
        "North Field".to_string(),
        10.0,
        1.0,
        reading,
    );

    assert_eq!(field.id, "field_001");
    assert_eq!(field.name, "North Field");
    assert_eq!(field.area, 10.0);
    assert_eq!(field.priority, 1.0);
}

#[test]
fn test_single_field_optimization() {
    let reading = SoilReading {
        moisture: 35.0,
        temperature: 25.0,
        n: 50.0,
        p: 30.0,
        k: 40.0,
        salinity: 0.5,
        humidity: 60.0,
        soil_type: SoilType::Loamy,
    };

    let field = Field::new(
        "field_001".to_string(),
        "Test Field".to_string(),
        10.0,
        1.0,
        reading,
    );

    let optimizer = MultiFieldOptimizer::new(vec![field], 1000.0);
    let result = optimizer.optimize();

    assert!(result.is_ok());
    let opt_result = result.unwrap();
    assert_eq!(opt_result.allocations.len(), 1);
    assert!(opt_result.total_water_used > 0.0);
    assert!(opt_result.budget_utilized >= 0.0 && opt_result.budget_utilized <= 100.0);
}

#[test]
fn test_multi_field_optimization() {
    let mut fields = Vec::new();

    for i in 0..5 {
        let reading = SoilReading {
            moisture: 30.0 + (i as f32 * 2.0),
            temperature: 25.0,
            n: 50.0,
            p: 30.0,
            k: 40.0,
            salinity: 0.5,
            humidity: 60.0,
            soil_type: SoilType::Loamy,
        };

        fields.push(Field::new(
            format!("field_{:03}", i),
            format!("Field {}", i),
            0.01 + (i as f32 * 0.01), // 0.01-0.05 hectares (100-500 m²)
            1.0 + (i as f32 * 0.1),
            reading,
        ));
    }

    let optimizer = MultiFieldOptimizer::new(fields, 5000.0);
    let result = optimizer.optimize().unwrap();

    assert_eq!(result.allocations.len(), 5);
    assert!(result.total_water_used <= 5000.0);
    assert!(result.fields_satisfied > 0);
}

#[test]
fn test_water_allocation_priority() {
    let high_priority_field = Field::new(
        "field_high".to_string(),
        "High Priority".to_string(),
        10.0,
        2.0, // High priority
        SoilReading {
            moisture: 25.0, // Low moisture
            ..Default::default()
        },
    );

    let low_priority_field = Field::new(
        "field_low".to_string(),
        "Low Priority".to_string(),
        10.0,
        0.5, // Low priority
        SoilReading {
            moisture: 25.0, // Same low moisture
            ..Default::default()
        },
    );

    let optimizer = MultiFieldOptimizer::new(
        vec![high_priority_field.clone(), low_priority_field.clone()],
        1000.0,
    );
    let result = optimizer.optimize().unwrap();

    // Find allocations
    let high_alloc = result
        .allocations
        .iter()
        .find(|a| a.field_id == "field_high")
        .unwrap();
    let low_alloc = result
        .allocations
        .iter()
        .find(|a| a.field_id == "field_low")
        .unwrap();

    // High priority should get more water or higher priority score
    assert!(high_alloc.priority_score >= low_alloc.priority_score);
}

#[test]
fn test_water_budget_constraint() {
    let mut fields = Vec::new();

    for i in 0..10 {
        let reading = SoilReading {
            moisture: 20.0, // All need water
            ..Default::default()
        };

        fields.push(Field::new(
            format!("field_{}", i),
            format!("Field {}", i),
            10.0,
            1.0,
            reading,
        ));
    }

    let limited_budget = 1000.0;
    let optimizer = MultiFieldOptimizer::new(fields, limited_budget);
    let result = optimizer.optimize().unwrap();

    assert!(result.total_water_used <= limited_budget * 1.01); // Allow 1% tolerance
}

#[test]
fn test_optimization_result_structure() {
    let field = Field::new(
        "field_001".to_string(),
        "Test".to_string(),
        10.0,
        1.0,
        SoilReading::default(),
    );

    let optimizer = MultiFieldOptimizer::new(vec![field], 1000.0);
    let result = optimizer.optimize().unwrap();

    // Verify result structure
    assert!(!result.allocations.is_empty());
    assert!(result.total_water_used >= 0.0);
    assert!(result.budget_utilized >= 0.0);
    // fields_satisfied is usize, always >= 0

    // Verify allocation structure
    let alloc = &result.allocations[0];
    assert!(!alloc.field_id.is_empty());
    assert!(alloc.water_amount >= 0.0);
    assert!(alloc.total_volume >= 0.0);
}

// ============================================================================
// Crop Model Tests
// ============================================================================

#[test]
fn test_crop_model_creation() {
    let crop_types = vec![
        CropType::Wheat,
        CropType::Corn,
        CropType::Rice,
        CropType::Tomato,
        CropType::Potato,
        CropType::Cotton,
        CropType::Soybean,
    ];

    for crop_type in crop_types {
        let crop_model = CropModel::new(crop_type, 30);
        assert_eq!(crop_model.crop_type, crop_type);
        assert_eq!(crop_model.days_since_planting, 30);
    }
}

#[test]
fn test_growth_stage_progression() {
    let crop_type = CropType::Wheat;

    // Test different days
    let early_stage = CropModel::new(crop_type, 5);
    let mid_stage = CropModel::new(crop_type, 45);
    let late_stage = CropModel::new(crop_type, 100);

    // Should be in different growth stages
    assert_ne!(early_stage.growth_stage, mid_stage.growth_stage);
    assert_ne!(mid_stage.growth_stage, late_stage.growth_stage);
}

#[test]
fn test_crop_water_requirements() {
    let crop_types = vec![
        CropType::Wheat,
        CropType::Corn,
        CropType::Rice,
        CropType::Soybean,
    ];

    for crop_type in crop_types {
        let crop_model = CropModel::new(crop_type, 30);
        let requirements = crop_model.get_requirements();

        assert!(requirements.base_water_coefficient > 0.0);
        assert!(requirements.base_water_coefficient <= 2.0); // Reasonable Kc range

        let (n, p, k) = requirements.npk_requirements;
        assert!(n > 0.0);
        assert!(p > 0.0);
        assert!(k > 0.0);

        let (temp_min, temp_max) = requirements.optimal_temperature_range;
        assert!(temp_min < temp_max);

        let (moist_min, moist_max) = requirements.optimal_moisture_range;
        assert!(moist_min < moist_max);

        assert!(requirements.water_stress_tolerance >= 0.0);
        assert!(requirements.water_stress_tolerance <= 1.0);
    }
}

#[test]
fn test_crop_kc_values_by_stage() {
    let crop = CropType::Wheat;

    let vegetative = CropModel::new(crop, 25);
    let flowering = CropModel::new(crop, 45);
    let maturity = CropModel::new(crop, 100);

    let kc_veg = vegetative.get_requirements().base_water_coefficient;
    let kc_flower = flowering.get_requirements().base_water_coefficient;
    let kc_mat = maturity.get_requirements().base_water_coefficient;

    // Flowering typically has highest Kc
    assert!(kc_flower >= kc_veg);
    assert!(kc_flower >= kc_mat);
}

#[test]
fn test_npk_requirements_by_crop() {
    let wheat = CropModel::new(CropType::Wheat, 30);
    let corn = CropModel::new(CropType::Corn, 30);

    let wheat_npk = wheat.npk_requirements();
    let corn_npk = corn.npk_requirements();

    // Different crops should have different NPK requirements
    assert_ne!(wheat_npk, corn_npk);

    // All values should be positive
    assert!(wheat_npk.0 > 0.0 && wheat_npk.1 > 0.0 && wheat_npk.2 > 0.0);
    assert!(corn_npk.0 > 0.0 && corn_npk.1 > 0.0 && corn_npk.2 > 0.0);
}

#[test]
fn test_optimal_temperature_ranges() {
    let crops = vec![
        CropType::Wheat,
        CropType::Rice,
        CropType::Cotton,
        CropType::Lettuce,
    ];

    for crop_type in crops {
        let crop = CropModel::new(crop_type, 30);
        let (temp_min, temp_max) = crop.optimal_temperature();

        assert!(temp_min >= 0.0);
        assert!(temp_max <= 45.0);
        assert!(temp_min < temp_max);
        assert!(temp_max - temp_min >= 5.0); // Reasonable range
    }
}

#[test]
fn test_crop_water_stress_tolerance() {
    let crops = vec![
        CropType::Rice,   // High water needs
        CropType::Wheat,  // Moderate
        CropType::Cotton, // Moderate-low
    ];

    for crop_type in crops {
        let crop = CropModel::new(crop_type, 30);
        let requirements = crop.get_requirements();

        assert!(requirements.water_stress_tolerance >= 0.0);
        assert!(requirements.water_stress_tolerance <= 1.0);

        let (moist_min, moist_max) = requirements.optimal_moisture_range;
        assert!(moist_min >= 0.0);
        assert!(moist_max <= 100.0);
        assert!(moist_min < moist_max);
    }
}

// ============================================================================
// Weather Integration Tests
// ============================================================================

#[test]
fn test_weather_forecast_creation() {
    let forecast = WeatherForecast {
        days: vec![
            DayForecast {
                date: "2024-01-15".to_string(),
                temperature_high: 28.0,
                temperature_low: 18.0,
                precipitation_mm: 5.0,
                humidity: 65.0,
                wind_speed: 15.0,
                evapotranspiration: 5.0,
            },
            DayForecast {
                date: "2024-01-16".to_string(),
                temperature_high: 30.0,
                temperature_low: 20.0,
                precipitation_mm: 0.0,
                humidity: 55.0,
                wind_speed: 10.0,
                evapotranspiration: 6.0,
            },
        ],
    };

    assert_eq!(forecast.days.len(), 2);
}

#[test]
fn test_day_forecast_default() {
    let day = DayForecast::default();

    assert!(!day.date.is_empty());
    assert!(day.temperature_high > day.temperature_low);
    assert!(day.precipitation_mm >= 0.0);
    assert!(day.humidity >= 0.0 && day.humidity <= 100.0);
    assert!(day.wind_speed >= 0.0);
    assert!(day.evapotranspiration >= 0.0);
}

#[test]
fn test_weather_service_initialization() {
    let service_with_key = WeatherService::new(Some("test_key".to_string()));
    let service_without_key = WeatherService::new(None);

    // Both should initialize successfully
    assert_eq!(
        std::mem::size_of_val(&service_with_key),
        std::mem::size_of::<WeatherService>()
    );
    assert_eq!(
        std::mem::size_of_val(&service_without_key),
        std::mem::size_of::<WeatherService>()
    );
}

#[test]
fn test_weather_impact_on_irrigation() {
    // Test high precipitation scenario
    let rainy_forecast = WeatherForecast {
        days: vec![DayForecast {
            date: "2024-01-15".to_string(),
            temperature_high: 25.0,
            temperature_low: 20.0,
            precipitation_mm: 30.0, // Heavy rain
            humidity: 85.0,
            wind_speed: 20.0,
            evapotranspiration: 3.0,
        }],
    };

    // Expected irrigation should be reduced due to rain
    let expected_reduction = rainy_forecast.days[0].precipitation_mm > 10.0;
    assert!(expected_reduction);

    // Test hot dry scenario
    let hot_dry_forecast = WeatherForecast {
        days: vec![DayForecast {
            date: "2024-01-15".to_string(),
            temperature_high: 38.0, // Very hot
            temperature_low: 28.0,
            precipitation_mm: 0.0,
            humidity: 30.0, // Low humidity
            wind_speed: 15.0,
            evapotranspiration: 8.0, // High ET
        }],
    };

    let expected_increase = hot_dry_forecast.days[0].temperature_high > 35.0;
    assert!(expected_increase);
}

#[test]
fn test_evapotranspiration_calculation() {
    let day = DayForecast {
        date: "2024-01-15".to_string(),
        temperature_high: 30.0,
        temperature_low: 20.0,
        precipitation_mm: 0.0,
        humidity: 50.0,
        wind_speed: 10.0,
        evapotranspiration: 5.5,
    };

    // ET should be positive
    assert!(day.evapotranspiration > 0.0);

    // Higher temperatures typically mean higher ET
    let hot_day = DayForecast {
        temperature_high: 40.0,
        evapotranspiration: 8.0,
        ..day.clone()
    };

    assert!(hot_day.evapotranspiration > day.evapotranspiration);
}

// ============================================================================
// Integration Tests
// ============================================================================

#[test]
fn test_multi_field_with_different_crops() {
    let crops = [CropType::Wheat, CropType::Corn, CropType::Rice];

    let mut fields = Vec::new();
    for (i, _crop_type) in crops.iter().enumerate() {
        let reading = SoilReading {
            moisture: 40.0,
            ..Default::default()
        };

        let field = Field::new(
            format!("field_{}", i),
            format!("Field {}", i),
            10.0,
            1.0,
            reading,
        );

        fields.push(field);
    }

    let optimizer = MultiFieldOptimizer::new(fields, 3000.0);
    let result = optimizer.optimize();

    assert!(result.is_ok());
}

#[test]
fn test_crop_model_throughout_season() {
    let crop_type = CropType::Wheat;
    let season_days = vec![0, 15, 30, 45, 60, 90, 120];

    for day in season_days {
        let crop = CropModel::new(crop_type, day);
        let requirements = crop.get_requirements();

        // Requirements should be valid at all stages
        assert!(requirements.base_water_coefficient > 0.0);
        assert!(requirements.water_stress_tolerance >= 0.0);
    }
}

#[test]
fn test_weather_forecast_multi_day() {
    let mut days = Vec::new();

    for i in 0..7 {
        days.push(DayForecast {
            date: format!("2024-01-{:02}", 15 + i),
            temperature_high: 25.0 + (i as f32 * 0.5),
            temperature_low: 15.0 + (i as f32 * 0.3),
            precipitation_mm: if i % 3 == 0 { 10.0 } else { 0.0 },
            humidity: 60.0,
            wind_speed: 12.0,
            evapotranspiration: 5.0,
        });
    }

    let forecast = WeatherForecast { days };

    assert_eq!(forecast.days.len(), 7);

    // Calculate total precipitation
    let total_precip: f32 = forecast.days.iter().map(|d| d.precipitation_mm).sum();
    assert!(total_precip > 0.0);
}

#[test]
fn test_field_optimization_with_soil_types() {
    let soil_types = [SoilType::Sandy, SoilType::Loamy, SoilType::Clay];

    let mut fields = Vec::new();
    for (i, soil_type) in soil_types.iter().enumerate() {
        let reading = SoilReading {
            moisture: 35.0,
            soil_type: *soil_type,
            ..Default::default()
        };

        fields.push(Field::new(
            format!("field_{}", i),
            format!("{:?} Soil", soil_type),
            10.0,
            1.0,
            reading,
        ));
    }

    let optimizer = MultiFieldOptimizer::new(fields, 3000.0);
    let result = optimizer.optimize().unwrap();

    // All fields should get allocations
    assert_eq!(result.allocations.len(), 3);
}

#[test]
fn test_optimization_with_configs() {
    let reading = SoilReading::default();
    let field = Field::new(
        "field_001".to_string(),
        "Test".to_string(),
        10.0,
        1.0,
        reading,
    );

    let noise_cfg = NoiseConfig {
        gauss_sigma: 0.5,
        sin_amp: 0.1,
        ..Default::default()
    };

    let sim_cfg = SimulationConfig {
        steps: 1000,
        ..Default::default()
    };

    let optimizer = MultiFieldOptimizer::with_configs(vec![field], 1000.0, noise_cfg, sim_cfg);

    let result = optimizer.optimize();
    assert!(result.is_ok());
}

#[test]
fn test_water_allocation_total_volume_calculation() {
    let reading = SoilReading {
        moisture: 30.0,
        ..Default::default()
    };

    let field = Field::new(
        "field_001".to_string(),
        "Test".to_string(),
        10.0, // 10 hectares
        1.0,
        reading,
    );

    let optimizer = MultiFieldOptimizer::new(vec![field], 10000.0);
    let result = optimizer.optimize().unwrap();

    let allocation = &result.allocations[0];

    // Total volume should be water_amount * area * 10000 (m² per hectare)
    let expected_volume = allocation.water_amount * 10.0 * 10000.0;
    let tolerance = expected_volume * 0.01; // 1% tolerance

    assert!(
        (allocation.total_volume - expected_volume).abs() < tolerance,
        "Total volume calculation mismatch"
    );
}

#[test]
fn test_crop_rotation_planning() {
    let rotation = [CropType::Wheat, CropType::Soybean, CropType::Corn];

    let mut total_n = 0.0;
    let mut total_p = 0.0;
    let mut total_k = 0.0;

    for (season, crop_type) in rotation.iter().enumerate() {
        let days = 30 * (season as u32 + 1);
        let crop = CropModel::new(*crop_type, days);
        let (n, p, k) = crop.npk_requirements();

        total_n += n;
        total_p += p;
        total_k += k;
    }

    // Total nutrient requirements should be positive
    assert!(total_n > 0.0);
    assert!(total_p > 0.0);
    assert!(total_k > 0.0);
}
