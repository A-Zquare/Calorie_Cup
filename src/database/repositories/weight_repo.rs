use anyhow::{Context, Result};
use rusqlite::params;

use crate::database::Database;
use crate::models::WeightLog;
use crate::utils::now_iso;

pub struct WeightRepository<'a> {
    db: &'a Database,
}

impl<'a> WeightRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn insert_weight_log(
        &self,
        user_id: &str,
        weight_kg: f64,
        recorded_date: &str,
        note: Option<&str>,
    ) -> Result<WeightLog> {
        let mut conn = self.db.conn()?;
        let tx = conn.transaction().context("failed to start weight tx")?;
        let id = uuid::Uuid::new_v4().to_string();
        let recorded_at = now_iso();

        tx.execute(
            "INSERT INTO weight_logs (id, user_id, weight_kg, recorded_date, recorded_at, note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, user_id, weight_kg, recorded_date, recorded_at, note],
        )?;

        tx.execute(
            "UPDATE users SET current_weight_kg = ?1, updated_at = ?2 WHERE id = ?3",
            params![weight_kg, recorded_at, user_id],
        )?;

        tx.commit().context("failed to commit weight log")?;

        Ok(WeightLog {
            id,
            user_id: user_id.to_string(),
            weight_kg,
            recorded_date: recorded_date.to_string(),
            recorded_at,
            note: note.map(|s| s.to_string()),
        })
    }

    pub fn list_weight_logs(&self, user_id: &str, limit: usize) -> Result<Vec<WeightLog>> {
        let conn = self.db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, user_id, weight_kg, recorded_date, recorded_at, note
             FROM weight_logs
             WHERE user_id = ?1
             ORDER BY recorded_date ASC, recorded_at ASC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![user_id, limit.max(1) as i64], |row| {
            Ok(WeightLog {
                id: row.get(0)?,
                user_id: row.get(1)?,
                weight_kg: row.get(2)?,
                recorded_date: row.get(3)?,
                recorded_at: row.get(4)?,
                note: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn delete_weight_log(&self, id: &str) -> Result<()> {
        let conn = self.db.conn()?;
        conn.execute("DELETE FROM weight_logs WHERE id = ?1", [id])?;
        Ok(())
    }
}
