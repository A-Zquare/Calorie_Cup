use anyhow::{Context, Result};
use rusqlite::{params, OptionalExtension};

use crate::database::Database;
use crate::models::{
    AiFoodEstimateResponse, FoodItem, FoodSource, MealFoodItem, MealLog, MealType, MealWithItems,
    PendingFoodEstimate,
};
use crate::utils::now_iso;

pub struct FoodRepository<'a> {
    db: &'a Database,
}

impl<'a> FoodRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn upsert_food_item(&self, item: &FoodItem) -> Result<()> {
        let conn = self.db.conn()?;
        let aliases = serde_json::to_string(&item.aliases)?;
        let created = if item.created_at.is_empty() {
            now_iso()
        } else {
            item.created_at.clone()
        };
        conn.execute(
            "INSERT INTO food_items (
                id, name, aliases_json, category, serving_unit, serving_grams,
                calories, protein_g, carbs_g, fat_g, fiber_g, estimated_price_inr,
                is_indian_staple, requires_cooking, is_vegetarian, source, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                aliases_json = excluded.aliases_json,
                category = excluded.category,
                serving_unit = excluded.serving_unit,
                serving_grams = excluded.serving_grams,
                calories = excluded.calories,
                protein_g = excluded.protein_g,
                carbs_g = excluded.carbs_g,
                fat_g = excluded.fat_g,
                fiber_g = excluded.fiber_g,
                estimated_price_inr = excluded.estimated_price_inr,
                is_indian_staple = excluded.is_indian_staple,
                requires_cooking = excluded.requires_cooking,
                is_vegetarian = excluded.is_vegetarian",
            params![
                item.id,
                item.name,
                aliases,
                item.category,
                item.serving_unit,
                item.serving_grams,
                item.calories,
                item.protein_g,
                item.carbs_g,
                item.fat_g,
                item.fiber_g,
                item.estimated_price_inr,
                i32::from(item.is_indian_staple),
                i32::from(item.requires_cooking),
                i32::from(item.is_vegetarian),
                item.source.as_str(),
                created,
            ],
        )
        .context("failed to upsert food item")?;
        Ok(())
    }

    pub fn update_food_price(&self, food_id: &str, price_inr: f64) -> Result<()> {
        let conn = self.db.conn()?;
        conn.execute(
            "UPDATE food_items SET estimated_price_inr = ?1 WHERE id = ?2",
            params![price_inr.max(0.0), food_id],
        )?;
        Ok(())
    }

    pub fn search_foods(&self, query: &str, limit: usize) -> Result<Vec<FoodItem>> {
        let conn = self.db.conn()?;
        let trimmed = query.trim();
        let mut results = Vec::new();
        let lim = limit.max(1) as i64;
        if trimmed.is_empty() {
            let mut stmt = conn.prepare(
                "SELECT id, name, aliases_json, category, serving_unit, serving_grams,
                        calories, protein_g, carbs_g, fat_g, fiber_g, estimated_price_inr,
                        is_indian_staple, requires_cooking, is_vegetarian, source, created_at
                 FROM food_items
                 ORDER BY is_indian_staple DESC, name ASC
                 LIMIT ?1",
            )?;
            let rows = stmt.query_map([lim], Self::map_food_row)?;
            for r in rows {
                results.push(r?);
            }
        } else {
            let pattern = format!("%{}%", trimmed.to_lowercase());
            let mut stmt = conn.prepare(
                "SELECT id, name, aliases_json, category, serving_unit, serving_grams,
                        calories, protein_g, carbs_g, fat_g, fiber_g, estimated_price_inr,
                        is_indian_staple, requires_cooking, is_vegetarian, source, created_at
                 FROM food_items
                 WHERE LOWER(name) LIKE ?1 OR LOWER(aliases_json) LIKE ?1 OR LOWER(category) LIKE ?1
                 ORDER BY CASE WHEN LOWER(name) = ?2 THEN 0 WHEN LOWER(name) LIKE ?3 THEN 1 ELSE 2 END, name ASC
                 LIMIT ?4",
            )?;
            let starts = format!("{}%", trimmed.to_lowercase());
            let rows = stmt.query_map(
                params![pattern, trimmed.to_lowercase(), starts, lim],
                Self::map_food_row,
            )?;
            for r in rows {
                results.push(r?);
            }
        }
        Ok(results)
    }

    pub fn list_all_foods(&self) -> Result<Vec<FoodItem>> {
        self.search_foods("", 500)
    }

    fn map_food_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<FoodItem> {
        let aliases_json: String = row.get(2)?;
        let src: String = row.get(15)?;
        Ok(FoodItem {
            id: row.get(0)?,
            name: row.get(1)?,
            aliases: serde_json::from_str(&aliases_json).unwrap_or_default(),
            category: row.get(3)?,
            serving_unit: row.get(4)?,
            serving_grams: row.get(5)?,
            calories: row.get(6)?,
            protein_g: row.get(7)?,
            carbs_g: row.get(8)?,
            fat_g: row.get(9)?,
            fiber_g: row.get(10)?,
            estimated_price_inr: row.get(11)?,
            is_indian_staple: row.get::<_, i32>(12)? != 0,
            requires_cooking: row.get::<_, i32>(13)? != 0,
            is_vegetarian: row.get::<_, i32>(14)? != 0,
            source: FoodSource::from_str_lossy(&src),
            created_at: row.get(16)?,
        })
    }

    pub fn log_meal_transaction(
        &self,
        user_id: &str,
        date: &str,
        meal_type: MealType,
        raw_input: Option<&str>,
        items: &[MealFoodItem],
    ) -> Result<MealWithItems> {
        let mut conn = self.db.conn()?;
        let tx = conn.transaction().context("failed to start meal tx")?;

        let meal_id = uuid::Uuid::new_v4().to_string();
        let logged_at = now_iso();

        let mut total_calories = 0.0;
        let mut total_protein = 0.0;
        let mut total_carbs = 0.0;
        let mut total_fat = 0.0;
        let mut total_fiber = 0.0;
        let mut total_cost = 0.0;

        for item in items {
            total_calories += item.calories;
            total_protein += item.protein_g;
            total_carbs += item.carbs_g;
            total_fat += item.fat_g;
            total_fiber += item.fiber_g;
            total_cost += item.cost_inr;
        }

        let meal = MealLog {
            id: meal_id.clone(),
            user_id: user_id.to_string(),
            date: date.to_string(),
            meal_type,
            raw_input: raw_input.map(|s| s.to_string()),
            total_calories,
            total_protein_g: total_protein,
            total_carbs_g: total_carbs,
            total_fat_g: total_fat,
            total_fiber_g: total_fiber,
            total_cost_inr: total_cost,
            logged_at: logged_at.clone(),
        };

        tx.execute(
            "INSERT INTO meal_logs (
                id, user_id, date, meal_type, raw_input,
                total_calories, total_protein_g, total_carbs_g, total_fat_g,
                total_fiber_g, total_cost_inr, logged_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                meal.id,
                meal.user_id,
                meal.date,
                meal.meal_type.as_str(),
                meal.raw_input,
                meal.total_calories,
                meal.total_protein_g,
                meal.total_carbs_g,
                meal.total_fat_g,
                meal.total_fiber_g,
                meal.total_cost_inr,
                meal.logged_at,
            ],
        )?;

        let mut saved_items = Vec::with_capacity(items.len());
        {
            let mut stmt = tx.prepare(
                "INSERT INTO meal_food_items (
                    id, meal_log_id, food_item_id, name, quantity, unit,
                    calories, protein_g, carbs_g, fat_g, fiber_g, cost_inr
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            )?;
            for item in items {
                let item_id = if item.id.is_empty() {
                    uuid::Uuid::new_v4().to_string()
                } else {
                    item.id.clone()
                };
                stmt.execute(params![
                    item_id,
                    meal_id,
                    item.food_item_id,
                    item.name,
                    item.quantity,
                    item.unit,
                    item.calories,
                    item.protein_g,
                    item.carbs_g,
                    item.fat_g,
                    item.fiber_g,
                    item.cost_inr,
                ])?;
                let mut cloned = item.clone();
                cloned.id = item_id;
                cloned.meal_log_id = meal_id.clone();
                saved_items.push(cloned);
            }
        }

        tx.commit().context("failed to commit meal transaction")?;
        Ok(MealWithItems {
            meal,
            items: saved_items,
        })
    }

    pub fn delete_meal_log(&self, meal_id: &str) -> Result<()> {
        let conn = self.db.conn()?;
        conn.execute("DELETE FROM meal_logs WHERE id = ?1", [meal_id])?;
        Ok(())
    }

    pub fn get_meals_for_date(&self, user_id: &str, date: &str) -> Result<Vec<MealWithItems>> {
        self.get_meals_between(user_id, date, date)
    }

    pub fn get_meals_between(
        &self,
        user_id: &str,
        start_date: &str,
        end_date: &str,
    ) -> Result<Vec<MealWithItems>> {
        let conn = self.db.conn()?;
        let mut meal_stmt = conn.prepare(
            "SELECT id, user_id, date, meal_type, raw_input,
                    total_calories, total_protein_g, total_carbs_g, total_fat_g,
                    total_fiber_g, total_cost_inr, logged_at
             FROM meal_logs
             WHERE user_id = ?1 AND date >= ?2 AND date <= ?3
             ORDER BY date DESC, logged_at DESC",
        )?;

        let meals: Vec<MealLog> = meal_stmt
            .query_map(params![user_id, start_date, end_date], |row| {
                let mt: String = row.get(3)?;
                Ok(MealLog {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    date: row.get(2)?,
                    meal_type: MealType::from_str_lossy(&mt),
                    raw_input: row.get(4)?,
                    total_calories: row.get(5)?,
                    total_protein_g: row.get(6)?,
                    total_carbs_g: row.get(7)?,
                    total_fat_g: row.get(8)?,
                    total_fiber_g: row.get(9)?,
                    total_cost_inr: row.get(10)?,
                    logged_at: row.get(11)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut item_stmt = conn.prepare(
            "SELECT id, meal_log_id, food_item_id, name, quantity, unit,
                    calories, protein_g, carbs_g, fat_g, fiber_g, cost_inr
             FROM meal_food_items WHERE meal_log_id = ?1",
        )?;

        let mut out = Vec::with_capacity(meals.len());
        for meal in meals {
            let items = item_stmt
                .query_map([&meal.id], |row| {
                    Ok(MealFoodItem {
                        id: row.get(0)?,
                        meal_log_id: row.get(1)?,
                        food_item_id: row.get(2)?,
                        name: row.get(3)?,
                        quantity: row.get(4)?,
                        unit: row.get(5)?,
                        calories: row.get(6)?,
                        protein_g: row.get(7)?,
                        carbs_g: row.get(8)?,
                        fat_g: row.get(9)?,
                        fiber_g: row.get(10)?,
                        cost_inr: row.get(11)?,
                    })
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            out.push(MealWithItems { meal, items });
        }

        Ok(out)
    }

    pub fn save_pending_estimate(
        &self,
        user_id: &str,
        raw_input: &str,
        provider: &str,
        response: &AiFoodEstimateResponse,
    ) -> Result<PendingFoodEstimate> {
        let conn = self.db.conn()?;
        let id = uuid::Uuid::new_v4().to_string();
        let created_at = now_iso();
        let response_json = serde_json::to_string(response)?;
        conn.execute(
            "INSERT INTO ai_food_estimates (id, user_id, raw_input, provider, response_json, confirmed, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
            params![id, user_id, raw_input, provider, response_json, created_at],
        )?;
        Ok(PendingFoodEstimate {
            id,
            user_id: user_id.to_string(),
            raw_input: raw_input.to_string(),
            provider: provider.to_string(),
            response: response.clone(),
            confirmed: false,
            created_at,
        })
    }

    pub fn mark_estimate_confirmed(&self, estimate_id: &str) -> Result<()> {
        let conn = self.db.conn()?;
        conn.execute(
            "UPDATE ai_food_estimates SET confirmed = 1 WHERE id = ?1",
            [estimate_id],
        )?;
        Ok(())
    }

    pub fn get_estimate(&self, estimate_id: &str) -> Result<Option<PendingFoodEstimate>> {
        let conn = self.db.conn()?;
        conn.query_row(
            "SELECT id, user_id, raw_input, provider, response_json, confirmed, created_at
             FROM ai_food_estimates WHERE id = ?1",
            [estimate_id],
            |row| {
                let json: String = row.get(4)?;
                let parsed: AiFoodEstimateResponse = serde_json::from_str(&json).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        4,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?;
                Ok(PendingFoodEstimate {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    raw_input: row.get(2)?,
                    provider: row.get(3)?,
                    response: parsed,
                    confirmed: row.get::<_, i32>(5)? != 0,
                    created_at: row.get(6)?,
                })
            },
        )
        .optional()
        .context("failed to read ai_food_estimate")
    }
}
