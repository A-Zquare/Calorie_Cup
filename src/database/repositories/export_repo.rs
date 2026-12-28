use anyhow::Result;
use serde::Serialize;

use crate::database::repositories::{
    activity_repo::ActivityRepository, ai_repo::AiRepository, food_repo::FoodRepository,
    notification_repo::NotificationRepository, user_repo::UserRepository,
    weight_repo::WeightRepository,
};
use crate::database::Database;
use crate::models::{
    ActivityLog, AiConversationMessage, FoodItem, HabitProfile, MealWithItems,
    NotificationSetting, NutritionGoals, UserProfile, WaterLog, WeightLog,
};
use crate::utils::now_iso;

#[derive(Debug, Serialize)]
pub struct ExportBundle {
    pub exported_at: String,
    pub schema_version: u32,
    pub user: Option<UserProfile>,
    pub nutrition_goals: Option<NutritionGoals>,
    pub weight_logs: Vec<WeightLog>,
    pub meals: Vec<MealWithItems>,
    pub activity_logs: Vec<ActivityLog>,
    pub water_logs: Vec<WaterLog>,
    pub notification_settings: Vec<NotificationSetting>,
    pub habit_profile: Option<HabitProfile>,
    pub custom_foods: Vec<FoodItem>,
    pub conversations: Vec<AiConversationMessage>,
}

pub fn export_user_data_json(db: &Database, user_id: &str) -> Result<String> {
    let user_repo = UserRepository::new(db);
    let weight_repo = WeightRepository::new(db);
    let food_repo = FoodRepository::new(db);
    let activity_repo = ActivityRepository::new(db);
    let notif_repo = NotificationRepository::new(db);
    let ai_repo = AiRepository::new(db);

    let custom_foods = food_repo
        .list_all_foods()?
        .into_iter()
        .filter(|f| f.source != crate::models::FoodSource::Seed)
        .collect();

    let bundle = ExportBundle {
        exported_at: now_iso(),
        schema_version: 1,
        user: user_repo.get_user(user_id)?,
        nutrition_goals: user_repo.get_nutrition_goals(user_id)?,
        weight_logs: weight_repo.list_weight_logs(user_id, 5000)?,
        meals: food_repo.get_meals_between(user_id, "1970-01-01", "2999-12-31")?,
        activity_logs: activity_repo.list_activity_logs_between(user_id, "1970-01-01", "2999-12-31")?,
        water_logs: activity_repo.list_water_logs_between(user_id, "1970-01-01", "2999-12-31")?,
        notification_settings: notif_repo.list_settings(user_id)?,
        habit_profile: ai_repo.get_habit_profile(user_id)?,
        custom_foods,
        conversations: ai_repo.list_messages(user_id, 500)?,
    };

    Ok(serde_json::to_string_pretty(&bundle)?)
}
