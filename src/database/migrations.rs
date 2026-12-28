use anyhow::{Context, Result};
use rusqlite::Connection;

use crate::core::food::seed_foods;
use crate::database::schema::MIGRATION_V1_SQL;
use crate::utils::now_iso;

pub fn run_migrations(conn: &mut Connection) -> Result<()> {
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS schema_migrations (
             version INTEGER PRIMARY KEY,
             applied_at TEXT NOT NULL
         );",
    )
    .context("failed to initialize schema_migrations table")?;

    let current_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    if current_version < 1 {
        let tx = conn.transaction().context("failed to start v1 migration tx")?;
        tx.execute_batch(MIGRATION_V1_SQL)
            .context("failed to execute v1 schema")?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (1, ?1)",
            [now_iso()],
        )?;
        tx.commit().context("failed to commit v1 migration")?;
    }

    seed_default_foods(conn)?;
    Ok(())
}

pub fn seed_default_foods(conn: &mut Connection) -> Result<()> {
    let existing_seed_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM food_items WHERE source = 'seed'",
        [],
        |r| r.get(0),
    )?;
    if existing_seed_count > 0 {
        return Ok(());
    }

    let foods = seed_foods();
    let tx = conn.transaction().context("failed to start seed foods tx")?;
    {
        let mut stmt = tx.prepare(
            "INSERT OR IGNORE INTO food_items (
                id, name, aliases_json, category, serving_unit, serving_grams,
                calories, protein_g, carbs_g, fat_g, fiber_g, estimated_price_inr,
                is_indian_staple, requires_cooking, is_vegetarian, source, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        )?;
        for f in &foods {
            let aliases = serde_json::to_string(&f.aliases)?;
            stmt.execute(rusqlite::params![
                f.id,
                f.name,
                aliases,
                f.category,
                f.serving_unit,
                f.serving_grams,
                f.calories,
                f.protein_g,
                f.carbs_g,
                f.fat_g,
                f.fiber_g,
                f.estimated_price_inr,
                i32::from(f.is_indian_staple),
                i32::from(f.requires_cooking),
                i32::from(f.is_vegetarian),
                f.source.as_str(),
                f.created_at,
            ])?;
        }
    }
    tx.commit().context("failed to commit seed foods")?;
    Ok(())
}
