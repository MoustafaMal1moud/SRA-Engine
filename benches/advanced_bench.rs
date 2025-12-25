use ::sra_engine::*;
use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};

// ============================================================================
// Multi-Field Optimization Benchmarks
// ============================================================================

fn benchmark_single_field_optimization(c: &mut Criterion) {
    let reading = SoilReading {
        moisture: 0.4,
        soil_type: SoilType::Loamy,
        ..Default::default()
    };

    let field = Field {
        id: "field_001".to_string(),
        name: "Test Field".to_string(),
        area: 10.0,
        priority: 1.0,
        current_reading: reading,
        target_moisture: 0.6,
        engine_config: EngineConfig::default(),
    };

    let total_water_available = 500.0;

    c.bench_function("optimize_single_field", |b| {
        b.iter(|| {
            let fields = vec![field.clone()];
            let optimizer =
                MultiFieldOptimizer::new(black_box(fields), black_box(total_water_available));
            optimizer.optimize()
        });
    });
}

fn benchmark_multi_field_optimization(c: &mut Criterion) {
    let mut group = c.benchmark_group("multi_field_optimization");

    for &num_fields in &[2, 5, 10, 20, 50] {
        let mut fields = Vec::new();
        for i in 0..num_fields {
            let reading = SoilReading {
                moisture: 0.3 + (i as f32 * 0.01),
                soil_type: match i % 3 {
                    0 => SoilType::Loamy,
                    1 => SoilType::Clay,
                    _ => SoilType::Sandy,
                },
                ..Default::default()
            };

            fields.push(Field {
                id: format!("field_{:03}", i),
                name: format!("Field {}", i),
                area: 10.0 + (i as f32 * 0.5),
                priority: 1.0 + (i as f32 * 0.1),
                current_reading: reading,
                target_moisture: 0.6,
                engine_config: EngineConfig::default(),
            });
        }

        let total_water_available = 1000.0;

        group.throughput(Throughput::Elements(num_fields as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(num_fields),
            &fields,
            |b, fields| {
                b.iter(|| {
                    let optimizer = MultiFieldOptimizer::new(
                        black_box(fields.clone()),
                        black_box(total_water_available),
                    );
                    optimizer.optimize()
                });
            },
        );
    }
    group.finish();
}

fn benchmark_field_priority_calculation(c: &mut Criterion) {
    let reading1 = SoilReading {
        moisture: 0.3,
        soil_type: SoilType::Loamy,
        ..Default::default()
    };

    let reading2 = SoilReading {
        moisture: 0.4,
        soil_type: SoilType::Clay,
        ..Default::default()
    };

    let fields = vec![
        Field {
            id: "field_001".to_string(),
            name: "Field 1".to_string(),
            area: 10.0,
            priority: 2.0,
            current_reading: reading1,
            target_moisture: 0.6,
            engine_config: EngineConfig::default(),
        },
        Field {
            id: "field_002".to_string(),
            name: "Field 2".to_string(),
            area: 15.0,
            priority: 1.5,
            current_reading: reading2,
            target_moisture: 0.6,
            engine_config: EngineConfig::default(),
        },
    ];

    c.bench_function("calculate_field_priorities", |b| {
        b.iter(|| {
            for field in black_box(&fields) {
                let moisture_deficit = field.target_moisture - field.current_reading.moisture;
                let priority_score = field.priority * moisture_deficit;
                black_box(priority_score);
            }
        });
    });
}

// ============================================================================
// Crop Model Benchmarks
// ============================================================================

fn benchmark_crop_water_requirements(c: &mut Criterion) {
    let mut group = c.benchmark_group("crop_water_requirements");

    for crop_type in [
        CropType::Wheat,
        CropType::Corn,
        CropType::Rice,
        CropType::Soybean,
        CropType::Cotton,
    ] {
        let crop_model = CropModel::new(crop_type, 30);

        group.bench_with_input(
            BenchmarkId::from_parameter(format!("{:?}", crop_type)),
            &crop_model,
            |b, model| {
                b.iter(|| black_box(model.get_requirements()));
            },
        );
    }
    group.finish();
}

fn benchmark_crop_coefficient_calculation(c: &mut Criterion) {
    let crop_model = CropModel::new(CropType::Wheat, 30);

    c.bench_function("calculate_crop_coefficient", |b| {
        b.iter(|| {
            let requirements = crop_model.get_requirements();
            let kc = requirements.base_water_coefficient;
            black_box(kc);
        });
    });
}

fn benchmark_evapotranspiration_calculation(c: &mut Criterion) {
    let crop_model = CropModel::new(CropType::Wheat, 30);

    c.bench_function("calculate_evapotranspiration", |b| {
        b.iter(|| {
            let temp = black_box(25.0);
            let _humidity = black_box(60.0);
            let _wind_speed = black_box(2.5);
            let solar_radiation = black_box(20.0);

            // Simplified Penman-Monteith
            let et0 = 0.408 * solar_radiation * (temp / (temp + 15.0));
            let requirements = crop_model.get_requirements();
            let kc = requirements.base_water_coefficient;
            let etc = et0 * kc;
            black_box(etc);
        });
    });
}

// ============================================================================
// Weather Integration Benchmarks
// ============================================================================

fn benchmark_weather_forecast_parsing(c: &mut Criterion) {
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

    c.bench_function("parse_weather_forecast", |b| {
        b.iter(|| {
            for day in black_box(&forecast.days) {
                let avg_temp = (day.temperature_high + day.temperature_low) / 2.0;
                let rain_impact = day.precipitation_mm / 10.0;
                black_box((avg_temp, rain_impact));
            }
        });
    });
}

fn benchmark_weather_aware_recommendation(c: &mut Criterion) {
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
            DayForecast {
                date: "2024-01-17".to_string(),
                temperature_high: 32.0,
                temperature_low: 22.0,
                precipitation_mm: 15.0,
                humidity: 70.0,
                wind_speed: 20.0,
                evapotranspiration: 4.0,
            },
        ],
    };

    let base_water_needed = 100.0;

    c.bench_function("weather_aware_recommendation", |b| {
        b.iter(|| {
            // Simple weather-aware calculation
            let mut adjusted = black_box(base_water_needed);
            for day in &forecast.days {
                if day.precipitation_mm > 10.0 {
                    adjusted *= 0.7; // Reduce if heavy rain expected
                }
                if day.temperature_high > 30.0 {
                    adjusted *= 1.2; // Increase for high temps
                }
            }
            black_box(adjusted);
        });
    });
}

fn benchmark_weather_adjustment_calculation(c: &mut Criterion) {
    let mut group = c.benchmark_group("weather_adjustment_calculation");

    let scenarios = vec![
        ("sunny_hot", 35.0, 0.0, 40.0),
        ("rainy_cool", 20.0, 20.0, 80.0),
        ("moderate", 25.0, 5.0, 60.0),
        ("extreme_heat", 42.0, 0.0, 30.0),
        ("heavy_rain", 22.0, 50.0, 90.0),
    ];

    for (name, temp, rain, humidity) in scenarios {
        let forecast = WeatherForecast {
            days: vec![DayForecast {
                date: "2024-01-15".to_string(),
                temperature_high: temp,
                temperature_low: temp - 10.0,
                precipitation_mm: rain,
                humidity,
                wind_speed: 15.0,
                evapotranspiration: 5.0,
            }],
        };

        group.bench_with_input(
            BenchmarkId::from_parameter(name),
            &forecast,
            |b, forecast| {
                b.iter(|| {
                    let mut adjusted = 100.0;
                    for day in &forecast.days {
                        if day.precipitation_mm > 10.0 {
                            adjusted *= 0.7;
                        }
                        if day.temperature_high > 30.0 {
                            adjusted *= 1.2;
                        }
                    }
                    black_box(adjusted);
                });
            },
        );
    }
    group.finish();
}

// ============================================================================
// Complex Scenario Benchmarks
// ============================================================================

fn benchmark_complete_field_optimization_with_weather(c: &mut Criterion) {
    let mut group = c.benchmark_group("complete_optimization_with_weather");
    group.sample_size(10); // Reduce sample size as this is expensive

    for &num_fields in &[5, 10, 20] {
        let mut fields = Vec::new();
        for i in 0..num_fields {
            let reading = SoilReading {
                moisture: 0.4,
                soil_type: SoilType::Loamy,
                ..Default::default()
            };

            fields.push(Field {
                id: format!("field_{:03}", i),
                name: format!("Field {}", i),
                area: 10.0,
                priority: 1.0,
                current_reading: reading,
                target_moisture: 0.6,
                engine_config: EngineConfig::default(),
            });
        }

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

        group.bench_with_input(
            BenchmarkId::from_parameter(num_fields),
            &(fields, forecast),
            |b, (fields, forecast)| {
                b.iter(|| {
                    let optimizer =
                        MultiFieldOptimizer::new(black_box(fields.clone()), black_box(1000.0));
                    let result = optimizer.optimize().unwrap();

                    for allocation in &result.allocations {
                        let mut adjusted = allocation.water_amount;
                        for day in &forecast.days {
                            if day.precipitation_mm > 10.0 {
                                adjusted *= 0.7;
                            }
                            if day.temperature_high > 30.0 {
                                adjusted *= 1.2;
                            }
                        }
                        black_box(adjusted);
                    }
                });
            },
        );
    }
    group.finish();
}

fn benchmark_crop_rotation_planning(c: &mut Criterion) {
    c.bench_function("crop_rotation_planning", |b| {
        b.iter(|| {
            let crop_sequence = [
                CropType::Wheat,
                CropType::Soybean,
                CropType::Corn,
                CropType::Cotton,
            ];

            for (i, crop_type) in crop_sequence.iter().enumerate() {
                let days = 30 * (i as u32 + 1);
                let crop_model = CropModel::new(*crop_type, days);
                let requirements = crop_model.get_requirements();
                black_box(requirements);
            }
        });
    });
}

// ============================================================================
// Performance Scaling Benchmarks
// ============================================================================

fn benchmark_optimization_scaling(c: &mut Criterion) {
    let mut group = c.benchmark_group("optimization_scaling");

    for &num_fields in &[10, 50, 100] {
        let fields: Vec<Field> = (0..num_fields)
            .map(|i| {
                let reading = SoilReading {
                    moisture: 0.4,
                    soil_type: SoilType::Loamy,
                    ..Default::default()
                };

                Field {
                    id: format!("field_{:03}", i),
                    name: format!("Field {}", i),
                    area: 10.0,
                    priority: 1.0 + (i as f32 * 0.01),
                    current_reading: reading,
                    target_moisture: 0.6,
                    engine_config: EngineConfig::default(),
                }
            })
            .collect();

        group.throughput(Throughput::Elements(num_fields as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(num_fields),
            &fields,
            |b, fields| {
                b.iter(|| {
                    let optimizer =
                        MultiFieldOptimizer::new(black_box(fields.clone()), black_box(10000.0));
                    optimizer.optimize()
                });
            },
        );
    }
    group.finish();
}

// ============================================================================
// Configuration
// ============================================================================

criterion_group!(
    multi_field_benches,
    benchmark_single_field_optimization,
    benchmark_multi_field_optimization,
    benchmark_field_priority_calculation,
);

criterion_group!(
    crop_model_benches,
    benchmark_crop_water_requirements,
    benchmark_crop_coefficient_calculation,
    benchmark_evapotranspiration_calculation,
);

criterion_group!(
    weather_benches,
    benchmark_weather_forecast_parsing,
    benchmark_weather_aware_recommendation,
    benchmark_weather_adjustment_calculation,
);

criterion_group!(
    complex_benches,
    benchmark_complete_field_optimization_with_weather,
    benchmark_crop_rotation_planning,
);

criterion_group!(scaling_benches, benchmark_optimization_scaling,);

criterion_main!(
    multi_field_benches,
    crop_model_benches,
    weather_benches,
    complex_benches,
    scaling_benches,
);
