use crate::error::{Result, SraError};
use crate::sra_engine::StepResult;
use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgPoolOptions, Pool, Postgres, Row};
use std::time::Duration;

#[derive(Clone)]
pub struct Database {
    pool: Pool<Postgres>,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct ReadingRecord {
    pub id: i32,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub salinity: f32,
    pub n: f32,
    pub p: f32,
    pub k: f32,
    pub soil_type: String,
    pub temperature: f32,
    pub humidity: f32,
    pub moisture: f32,
    pub water_needed: f32,
    pub cs: f32,
    pub error: f32,
    pub variance: f32,
}

#[derive(Debug, Serialize)]
pub struct DatabaseStats {
    pub total_readings: i64,
    pub avg_water_needed: f32,
    pub avg_cs: f32,
    pub date_range: (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>),
}

impl Database {
    pub async fn new(database_url: &str) -> Result<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(3))
            .connect(database_url)
            .await
            .map_err(|e| SraError::Unknown(format!("Database connection failed: {}", e)))?;

        Ok(Self { pool })
    }

    /// Initialize database schema
    pub async fn init_schema(&self) -> Result<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS readings (
                id SERIAL PRIMARY KEY,
                timestamp TIMESTAMPTZ NOT NULL DEFAULT NOW(),
                salinity REAL NOT NULL,
                n REAL NOT NULL,
                p REAL NOT NULL,
                k REAL NOT NULL,
                soil_type VARCHAR(20) NOT NULL,
                temperature REAL NOT NULL,
                humidity REAL NOT NULL,
                moisture REAL NOT NULL,
                water_needed REAL NOT NULL,
                cs REAL NOT NULL,
                n_component REAL NOT NULL,
                r_component REAL NOT NULL,
                error REAL NOT NULL,
                variance REAL NOT NULL,
                target_moisture REAL NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| SraError::Unknown(format!("Schema creation failed: {}", e)))?;

        // Create indexes
        sqlx::query("CREATE INDEX IF NOT EXISTS idx_timestamp ON readings(timestamp)")
            .execute(&self.pool)
            .await
            .map_err(|e| SraError::Unknown(format!("Index creation failed: {}", e)))?;

        sqlx::query("CREATE INDEX IF NOT EXISTS idx_soil_type ON readings(soil_type)")
            .execute(&self.pool)
            .await
            .map_err(|e| SraError::Unknown(format!("Index creation failed: {}", e)))?;

        log::info!("Database schema initialized");
        Ok(())
    }

    /// Save a step result to database
    pub async fn save_reading(&self, result: &StepResult) -> Result<i32> {
        let record = sqlx::query(
            r#"
            INSERT INTO readings (
                timestamp, salinity, n, p, k, soil_type,
                temperature, humidity, moisture,
                water_needed, cs, n_component, r_component,
                error, variance, target_moisture
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
            RETURNING id
            "#,
        )
        .bind(result.timestamp)
        .bind(result.reading.salinity)
        .bind(result.reading.n)
        .bind(result.reading.p)
        .bind(result.reading.k)
        .bind(format!("{:?}", result.reading.soil_type))
        .bind(result.reading.temperature)
        .bind(result.reading.humidity)
        .bind(result.reading.moisture)
        .bind(result.water_needed)
        .bind(result.cs)
        .bind(result.n_component)
        .bind(result.r_component)
        .bind(result.error)
        .bind(result.variance)
        .bind(result.target_moisture)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| SraError::Unknown(format!("Insert failed: {}", e)))?;

        Ok(record.get("id"))
    }

    /// Get recent readings
    pub async fn get_recent_readings(&self, limit: i64) -> Result<Vec<ReadingRecord>> {
        let readings = sqlx::query_as::<_, ReadingRecord>(
            r#"
            SELECT
                id, timestamp, salinity, n, p, k, soil_type,
                temperature, humidity, moisture,
                water_needed, cs, error, variance
            FROM readings
            ORDER BY timestamp DESC
            LIMIT $1
            "#,
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| SraError::Unknown(format!("Query failed: {}", e)))?;

        Ok(readings)
    }

    /// Get readings in date range
    pub async fn get_readings_by_date(
        &self,
        start: chrono::DateTime<chrono::Utc>,
        end: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<ReadingRecord>> {
        let readings = sqlx::query_as::<_, ReadingRecord>(
            r#"
            SELECT
                id, timestamp, salinity, n, p, k, soil_type,
                temperature, humidity, moisture,
                water_needed, cs, error, variance
            FROM readings
            WHERE timestamp BETWEEN $1 AND $2
            ORDER BY timestamp ASC
            "#,
        )
        .bind(start)
        .bind(end)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| SraError::Unknown(format!("Query failed: {}", e)))?;

        Ok(readings)
    }

    /// Get readings by soil type
    pub async fn get_readings_by_soil_type(&self, soil_type: &str) -> Result<Vec<ReadingRecord>> {
        let readings = sqlx::query_as::<_, ReadingRecord>(
            r#"
            SELECT
                id, timestamp, salinity, n, p, k, soil_type,
                temperature, humidity, moisture,
                water_needed, cs, error, variance
            FROM readings
            WHERE soil_type = $1
            ORDER BY timestamp DESC
            LIMIT 100
            "#,
        )
        .bind(soil_type)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| SraError::Unknown(format!("Query failed: {}", e)))?;

        Ok(readings)
    }

    /// Get database statistics
    pub async fn get_stats(&self) -> Result<DatabaseStats> {
        let row = sqlx::query(
            r#"
            SELECT
                COUNT(*) as total,
                AVG(water_needed) as avg_water,
                AVG(cs) as avg_cs,
                MIN(timestamp) as min_date,
                MAX(timestamp) as max_date
            FROM readings
            "#,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(|e| SraError::Unknown(format!("Stats query failed: {}", e)))?;

        Ok(DatabaseStats {
            total_readings: row.get("total"),
            avg_water_needed: row.get("avg_water"),
            avg_cs: row.get("avg_cs"),
            date_range: (row.get("min_date"), row.get("max_date")),
        })
    }

    /// Delete old readings (data retention)
    pub async fn cleanup_old_readings(&self, days: i64) -> Result<u64> {
        let cutoff = chrono::Utc::now() - chrono::Duration::days(days);

        let result = sqlx::query("DELETE FROM readings WHERE timestamp < $1")
            .bind(cutoff)
            .execute(&self.pool)
            .await
            .map_err(|e| SraError::Unknown(format!("Cleanup failed: {}", e)))?;

        log::info!("Cleaned up {} old readings", result.rows_affected());
        Ok(result.rows_affected())
    }

    /// Export readings to CSV
    pub async fn export_to_csv(&self, output_path: &str, days: i64) -> Result<()> {
        let start = chrono::Utc::now() - chrono::Duration::days(days);
        let readings = self.get_readings_by_date(start, chrono::Utc::now()).await?;

        let mut writer = csv::Writer::from_path(output_path).map_err(|e| SraError::Io(e.into()))?;

        writer.write_record([
            "id",
            "timestamp",
            "salinity",
            "n",
            "p",
            "k",
            "soil_type",
            "temperature",
            "humidity",
            "moisture",
            "water_needed",
            "cs",
            "error",
            "variance",
        ])?;

        let count = readings.len();
        for reading in &readings {
            writer.write_record(&[
                reading.id.to_string(),
                reading.timestamp.to_rfc3339(),
                reading.salinity.to_string(),
                reading.n.to_string(),
                reading.p.to_string(),
                reading.k.to_string(),
                reading.soil_type.clone(),
                reading.temperature.to_string(),
                reading.humidity.to_string(),
                reading.moisture.to_string(),
                reading.water_needed.to_string(),
                reading.cs.to_string(),
                reading.error.to_string(),
                reading.variance.to_string(),
            ])?;
        }

        writer.flush()?;
        log::info!("Exported {} readings to {}", count, output_path);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Note: These tests require a running PostgreSQL instance
    // Run with: DATABASE_URL=postgres://user:pass@localhost/sra_test cargo test

    #[tokio::test]
    #[ignore] // Ignore by default, run explicitly when DB available
    async fn test_database_connection() {
        let database_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://postgres:password@localhost/sra_test".to_string());

        let db = Database::new(&database_url).await;
        assert!(db.is_ok());
    }
}
