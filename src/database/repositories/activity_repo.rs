use anyhow::Result;
use rusqlite::params;

use crate::database::Database;
use crate::models::{ActivityLog, ActivitySource, WaterLog};
use crate::utils::now_iso;

pub struct ActivityRepository<'a> {
    db: &'a Database,
}

impl<'a> ActivityRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn upsert_activity_log(
        &self,
        user_id: &str,
        date: &str,
        steps: u32,
        distance_km: f64,
        exercise_minutes: u32,
        active_calories_kcal: f64,
        source: ActivitySource,
        external_id: Option<&str>,
    ) -> Result<ActivityLog> {
        let mut conn = self.db.conn()?;
        let tx = conn.transaction()?;
        let synced_at = now_iso();

        // Replace existing log from the same source & date to avoid double-counting.
        tx.execute(
            "DELETE FROM activity_logs WHERE user_id = ?1 AND date = ?2 AND source = ?3",
            params![user_id, date, source.as_str()],
        )?;

        let id = uuid::Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO activity_logs (
                id, user_id, date, steps, distance_km, exercise_minutes,
                active_calories_kcal, source, external_id, synced_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                user_id,
                date,
                steps as i64,
                distance_km,
                exercise_minutes as i64,
                active_calories_kcal,
                source.as_str(),
                external_id,
                synced_at,
            ],
        )?;
        tx.commit()?;

        Ok(ActivityLog {
            id,
            user_id: user_id.to_string(),
            date: date.to_string(),
            steps,
            distance_km,
            exercise_minutes,
            active_calories_kcal,
            source,
            external_id: external_id.map(|s| s.to_string()),
            synced_at,
        })
    }

    pub fn list_activity_logs_between(
        &self,
        user_id: &str,
        start_date: &str,
        end_date: &str,
    ) -> Result<Vec<ActivityLog>> {
        let conn = self.db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, user_id, date, steps, distance_km, exercise_minutes,
                    active_calories_kcal, source, external_id, synced_at
             FROM activity_logs
             WHERE user_id = ?1 AND date >= ?2 AND date <= ?3
             ORDER BY date DESC, synced_at DESC",
        )?;
        let rows = stmt.query_map(params![user_id, start_date, end_date], |row| {
            let src: String = row.get(7)?;
            Ok(ActivityLog {
                id: row.get(0)?,
                user_id: row.get(1)?,
                date: row.get(2)?,
                steps: row.get::<_, i64>(3)?.max(0) as u32,
                distance_km: row.get(4)?,
                exercise_minutes: row.get::<_, i64>(5)?.max(0) as u32,
                active_calories_kcal: row.get(6)?,
                source: ActivitySource::from_str_lossy(&src),
                external_id: row.get(8)?,
                synced_at: row.get(9)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn insert_water_log(
        &self,
        user_id: &str,
        date: &str,
        amount_ml: u32,
    ) -> Result<WaterLog> {
        let conn = self.db.conn()?;
        let id = uuid::Uuid::new_v4().to_string();
        let logged_at = now_iso();
        conn.execute(
            "INSERT INTO water_logs (id, user_id, date, amount_ml, logged_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, user_id, date, amount_ml as i64, logged_at],
        )?;
        Ok(WaterLog {
            id,
            user_id: user_id.to_string(),
            date: date.to_string(),
            amount_ml,
            logged_at,
        })
    }

    pub fn list_water_logs_between(
        &self,
        user_id: &str,
        start_date: &str,
        end_date: &str,
    ) -> Result<Vec<WaterLog>> {
        let conn = self.db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, user_id, date, amount_ml, logged_at
             FROM water_logs
             WHERE user_id = ?1 AND date >= ?2 AND date <= ?3
             ORDER BY date DESC, logged_at DESC",
        )?;
        let rows = stmt.query_map(params![user_id, start_date, end_date], |row| {
            Ok(WaterLog {
                id: row.get(0)?,
                user_id: row.get(1)?,
                date: row.get(2)?,
                amount_ml: row.get::<_, i64>(3)?.max(0) as u32,
                logged_at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn delete_water_log(&self, id: &str) -> Result<()> {
        let conn = self.db.conn()?;
        conn.execute("DELETE FROM water_logs WHERE id = ?1", [id])?;
        Ok(())
    }
}
