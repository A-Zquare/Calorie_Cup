use anyhow::{Context, Result};
use rusqlite::{params, OptionalExtension};

use crate::database::Database;
use crate::models::{
    ActivityLevel, BiologicalSex, CookingAvailability, MealTimings, NutritionGoals, ThemeMode,
    UserProfile,
};
use crate::utils::now_iso;

pub struct UserRepository<'a> {
    db: &'a Database,
}

impl<'a> UserRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn upsert_user(&self, user: &UserProfile) -> Result<()> {
        let conn = self.db.conn()?;
        let now = now_iso();
        let created = if user.created_at.is_empty() {
            now.clone()
        } else {
            user.created_at.clone()
        };
        let common_foods = serde_json::to_string(&user.common_foods)?;
        let prefs = serde_json::to_string(&user.food_preferences)?;
        let restrictions = serde_json::to_string(&user.dietary_restrictions)?;
        let meal_timings = serde_json::to_string(&user.meal_timings)?;

        conn.execute(
            "INSERT INTO users (
                id, name, age, height_cm, starting_weight_kg, current_weight_kg, target_weight_kg,
                biological_sex, activity_level, avg_walking_km, exercise_freq_per_week,
                strength_freq_per_week, daily_walking_goal_km, daily_water_goal_ml,
                daily_food_budget_inr, cooking_availability, common_foods_json,
                food_preferences_json, dietary_restrictions_json, wake_time, sleep_time,
                meal_timings_json, theme_mode, onboarding_completed, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                age = excluded.age,
                height_cm = excluded.height_cm,
                starting_weight_kg = excluded.starting_weight_kg,
                current_weight_kg = excluded.current_weight_kg,
                target_weight_kg = excluded.target_weight_kg,
                biological_sex = excluded.biological_sex,
                activity_level = excluded.activity_level,
                avg_walking_km = excluded.avg_walking_km,
                exercise_freq_per_week = excluded.exercise_freq_per_week,
                strength_freq_per_week = excluded.strength_freq_per_week,
                daily_walking_goal_km = excluded.daily_walking_goal_km,
                daily_water_goal_ml = excluded.daily_water_goal_ml,
                daily_food_budget_inr = excluded.daily_food_budget_inr,
                cooking_availability = excluded.cooking_availability,
                common_foods_json = excluded.common_foods_json,
                food_preferences_json = excluded.food_preferences_json,
                dietary_restrictions_json = excluded.dietary_restrictions_json,
                wake_time = excluded.wake_time,
                sleep_time = excluded.sleep_time,
                meal_timings_json = excluded.meal_timings_json,
                theme_mode = excluded.theme_mode,
                onboarding_completed = excluded.onboarding_completed,
                updated_at = excluded.updated_at",
            params![
                user.id,
                user.name,
                user.age as i64,
                user.height_cm,
                user.starting_weight_kg,
                user.current_weight_kg,
                user.target_weight_kg,
                user.biological_sex.as_str(),
                user.activity_level.as_str(),
                user.avg_walking_km,
                user.exercise_freq_per_week as i64,
                user.strength_freq_per_week as i64,
                user.daily_walking_goal_km,
                user.daily_water_goal_ml as i64,
                user.daily_food_budget_inr,
                user.cooking_availability.as_str(),
                common_foods,
                prefs,
                restrictions,
                user.wake_time,
                user.sleep_time,
                meal_timings,
                user.theme_mode.as_str(),
                i32::from(user.onboarding_completed),
                created,
                now,
            ],
        )
        .context("failed to upsert user profile")?;

        Ok(())
    }

    pub fn get_user(&self, user_id: &str) -> Result<Option<UserProfile>> {
        let conn = self.db.conn()?;
        conn.query_row(
            "SELECT id, name, age, height_cm, starting_weight_kg, current_weight_kg, target_weight_kg,
                    biological_sex, activity_level, avg_walking_km, exercise_freq_per_week,
                    strength_freq_per_week, daily_walking_goal_km, daily_water_goal_ml,
                    daily_food_budget_inr, cooking_availability, common_foods_json,
                    food_preferences_json, dietary_restrictions_json, wake_time, sleep_time,
                    meal_timings_json, theme_mode, onboarding_completed, created_at, updated_at
             FROM users WHERE id = ?1",
            [user_id],
            |row| {
                let common_json: String = row.get(16)?;
                let prefs_json: String = row.get(17)?;
                let rest_json: String = row.get(18)?;
                let timings_json: String = row.get(21)?;
                let bio_sex: String = row.get(7)?;
                let act_level: String = row.get(8)?;
                let cook: String = row.get(15)?;
                let theme: String = row.get(22)?;

                Ok(UserProfile {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    age: row.get::<_, i64>(2)?.clamp(10, 120) as u16,
                    height_cm: row.get(3)?,
                    starting_weight_kg: row.get(4)?,
                    current_weight_kg: row.get(5)?,
                    target_weight_kg: row.get(6)?,
                    biological_sex: BiologicalSex::from_str_lossy(&bio_sex),
                    activity_level: ActivityLevel::from_str_lossy(&act_level),
                    avg_walking_km: row.get(9)?,
                    exercise_freq_per_week: row.get::<_, i64>(10)?.clamp(0, 21) as u8,
                    strength_freq_per_week: row.get::<_, i64>(11)?.clamp(0, 14) as u8,
                    daily_walking_goal_km: row.get(12)?,
                    daily_water_goal_ml: row.get::<_, i64>(13)?.max(500) as u32,
                    daily_food_budget_inr: row.get(14)?,
                    cooking_availability: CookingAvailability::from_str_lossy(&cook),
                    common_foods: serde_json::from_str(&common_json).unwrap_or_default(),
                    food_preferences: serde_json::from_str(&prefs_json).unwrap_or_default(),
                    dietary_restrictions: serde_json::from_str(&rest_json).unwrap_or_default(),
                    wake_time: row.get(19)?,
                    sleep_time: row.get(20)?,
                    meal_timings: serde_json::from_str(&timings_json)
                        .unwrap_or_else(|_| MealTimings::default()),
                    theme_mode: ThemeMode::from_str_lossy(&theme),
                    onboarding_completed: row.get::<_, i32>(23)? != 0,
                    created_at: row.get(24)?,
                    updated_at: row.get(25)?,
                })
            },
        )
        .optional()
        .context("failed to query user profile")
    }

    pub fn upsert_nutrition_goals(&self, goals: &NutritionGoals) -> Result<()> {
        let conn = self.db.conn()?;
        let now = now_iso();
        conn.execute(
            "INSERT INTO nutrition_goals (
                id, user_id, bmr, tdee, calorie_target, protein_target_g, carbs_target_g,
                fat_target_g, fiber_target_g, daily_deficit_kcal, estimated_weekly_loss_kg,
                custom_override, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
            ON CONFLICT(user_id) DO UPDATE SET
                bmr = excluded.bmr,
                tdee = excluded.tdee,
                calorie_target = excluded.calorie_target,
                protein_target_g = excluded.protein_target_g,
                carbs_target_g = excluded.carbs_target_g,
                fat_target_g = excluded.fat_target_g,
                fiber_target_g = excluded.fiber_target_g,
                daily_deficit_kcal = excluded.daily_deficit_kcal,
                estimated_weekly_loss_kg = excluded.estimated_weekly_loss_kg,
                custom_override = excluded.custom_override,
                updated_at = excluded.updated_at",
            params![
                goals.id,
                goals.user_id,
                goals.bmr,
                goals.tdee,
                goals.calorie_target,
                goals.protein_target_g,
                goals.carbs_target_g,
                goals.fat_target_g,
                goals.fiber_target_g,
                goals.daily_deficit_kcal,
                goals.estimated_weekly_loss_kg,
                i32::from(goals.custom_override),
                now,
            ],
        )
        .context("failed to upsert nutrition goals")?;
        Ok(())
    }

    pub fn get_nutrition_goals(&self, user_id: &str) -> Result<Option<NutritionGoals>> {
        let conn = self.db.conn()?;
        conn.query_row(
            "SELECT id, user_id, bmr, tdee, calorie_target, protein_target_g, carbs_target_g,
                    fat_target_g, fiber_target_g, daily_deficit_kcal, estimated_weekly_loss_kg,
                    custom_override, updated_at
             FROM nutrition_goals WHERE user_id = ?1",
            [user_id],
            |row| {
                Ok(NutritionGoals {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    bmr: row.get(2)?,
                    tdee: row.get(3)?,
                    calorie_target: row.get(4)?,
                    protein_target_g: row.get(5)?,
                    carbs_target_g: row.get(6)?,
                    fat_target_g: row.get(7)?,
                    fiber_target_g: row.get(8)?,
                    daily_deficit_kcal: row.get(9)?,
                    estimated_weekly_loss_kg: row.get(10)?,
                    custom_override: row.get::<_, i32>(11)? != 0,
                    updated_at: row.get(12)?,
                })
            },
        )
        .optional()
        .context("failed to query nutrition goals")
    }
}
