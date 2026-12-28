use std::sync::Arc;

use anyhow::Result;
use chrono::{Duration, Local};
use serde::{Deserialize, Serialize};

use crate::ai::context_builder::build_user_context_prompt;
use crate::ai::error::AIError;
use crate::ai::habit_analyzer::compute_habit_profile;
use crate::ai::key_manager::{ApiKeyManager, GroqByokConfig, KeyHealthMetadata, RotationStrategy};
use crate::ai::key_storage::{KeySlot, KeyStorage, NativeKeystoreStorage};
use crate::ai::response_parser::{
    parse_and_validate_food_response, parse_and_validate_meal_plan,
};
use crate::ai::{FailoverCompletion, GroqProvider};
use crate::core::activity::{
    estimate_walking_calories_kcal, summarize_daily_activity, summarize_daily_hydration,
};
use crate::core::budget::{recommend_budget_meals, BudgetPlannerRequest};
use crate::core::food::{parse_offline_food_input, scale_food_to_meal_item};
use crate::core::nutrition::{aggregate_daily_nutrition, calculate_nutrition_goals};
use crate::core::weight::analyze_weight_history;
use crate::database::repositories::{
    activity_repo::ActivityRepository, ai_repo::AiRepository, export_repo::export_user_data_json,
    food_repo::FoodRepository, notification_repo::NotificationRepository,
    user_repo::UserRepository, weight_repo::WeightRepository,
};
use crate::database::Database;
use crate::models::{
    ActivityLog, ActivitySource, AiChatRole, AiConversationMessage, AiFoodItemEstimate,
    BudgetMealOption, DailyActivitySummary, DailyHydrationSummary, DailyNutritionSummary, FoodItem,
    FoodSource, HabitProfile, MealFoodItem, MealType, MealWithItems, NotificationCategory,
    NotificationSetting, NutritionGoals, PendingFoodEstimate, UserProfile, WeightLog,
    WeightSummary,
};
use crate::native::{HealthConnectStatus, NativeBridge};
use crate::notifications::{build_schedule_plan, snooze_until_iso};
use crate::utils::{now_iso, round1, today_str};

pub const DEFAULT_USER_ID: &str = "default-user";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DayStatPoint {
    pub date: String,
    pub label: String,
    pub calories: f64,
    pub protein_g: f64,
    pub distance_km: f64,
    pub steps: u32,
    pub water_ml: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeriodAnalyticsReport {
    pub period_label: String,
    pub days_count: usize,
    pub logged_days: usize,
    pub avg_calories: f64,
    pub avg_protein_g: f64,
    pub avg_carbs_g: f64,
    pub avg_fat_g: f64,
    pub avg_fiber_g: f64,
    pub avg_distance_km: f64,
    pub total_distance_km: f64,
    pub avg_steps: u32,
    pub avg_water_ml: u32,
    pub walking_consistency_pct: f64,
    pub calorie_consistency_pct: f64,
    pub daily_points: Vec<DayStatPoint>,
    pub summary_message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DashboardSnapshot {
    pub user: UserProfile,
    pub goals: NutritionGoals,
    pub nutrition: DailyNutritionSummary,
    pub activity: DailyActivitySummary,
    pub hydration: DailyHydrationSummary,
    pub today_meals: Vec<MealWithItems>,
    pub weight_summary: WeightSummary,
    pub habit_profile: HabitProfile,
    pub daily_insight: String,
    pub health_connect_status: HealthConnectStatus,
}

#[derive(Clone)]
pub struct AppService {
    pub db: Database,
    pub bridge: Arc<dyn NativeBridge>,
    pub key_manager: Arc<ApiKeyManager>,
    pub groq_provider: Arc<GroqProvider>,
}

impl AppService {
    pub fn initialize(bridge: Arc<dyn NativeBridge>) -> Result<Self> {
        let db_path = if let Ok(custom) = std::env::var("CALORIE_CUP_DB_PATH") {
            if !custom.trim().is_empty() {
                std::path::PathBuf::from(custom)
            } else {
                bridge.app_data_dir().join("calorie_cup.db")
            }
        } else {
            bridge.app_data_dir().join("calorie_cup.db")
        };

        let db = Database::open(db_path)?;
        let storage: Arc<dyn KeyStorage> = Arc::new(NativeKeystoreStorage::new(bridge.clone()));
        let key_manager = Arc::new(ApiKeyManager::new(storage, Some(db.clone()))?);

        // Optional local dev .env bootstrap into encrypted vault if slots are empty
        bootstrap_env_groq_keys(&key_manager);

        let groq_provider = Arc::new(GroqProvider::new(key_manager.clone()));
        let service = Self {
            db,
            bridge,
            key_manager,
            groq_provider,
        };
        service.ensure_defaults()?;
        Ok(service)
    }

    pub fn new_with_db(db: Database, bridge: Arc<dyn NativeBridge>) -> Result<Self> {
        let storage: Arc<dyn KeyStorage> = Arc::new(NativeKeystoreStorage::new(bridge.clone()));
        let key_manager = Arc::new(ApiKeyManager::new(storage, Some(db.clone()))?);
        let groq_provider = Arc::new(GroqProvider::new(key_manager.clone()));
        let service = Self {
            db,
            bridge,
            key_manager,
            groq_provider,
        };
        service.ensure_defaults()?;
        Ok(service)
    }

    pub fn ensure_defaults(&self) -> Result<()> {
        let user_repo = UserRepository::new(&self.db);
        if user_repo.get_user(DEFAULT_USER_ID)?.is_none() {
            let mut user = UserProfile::default();
            user.id = DEFAULT_USER_ID.to_string();
            user_repo.upsert_user(&user)?;
            let goals = calculate_nutrition_goals(&user);
            user_repo.upsert_nutrition_goals(&goals)?;
        } else if user_repo.get_nutrition_goals(DEFAULT_USER_ID)?.is_none() {
            let user = user_repo
                .get_user(DEFAULT_USER_ID)?
                .unwrap_or_else(UserProfile::default);
            let goals = calculate_nutrition_goals(&user);
            user_repo.upsert_nutrition_goals(&goals)?;
        }
        NotificationRepository::new(&self.db).ensure_default_settings(DEFAULT_USER_ID)?;
        Ok(())
    }

    pub fn get_byok_config(&self) -> Result<GroqByokConfig> {
        self.key_manager.config_snapshot().map_err(Into::into)
    }

    pub fn add_or_update_groq_key(
        &self,
        slot: KeySlot,
        raw_key: &str,
    ) -> Result<KeyHealthMetadata, AIError> {
        self.key_manager.add_or_update_key(slot, raw_key)
    }

    pub fn remove_groq_key(&self, slot: KeySlot) -> Result<(), AIError> {
        self.key_manager.remove_key(slot)
    }

    pub fn set_groq_key_enabled(&self, slot: KeySlot, enabled: bool) -> Result<(), AIError> {
        self.key_manager.set_key_enabled(slot, enabled)
    }

    pub fn update_byok_preferences(
        &self,
        model: String,
        auto_failover: bool,
        rotation_strategy: RotationStrategy,
        timeout_secs: u64,
    ) -> Result<(), AIError> {
        self.key_manager
            .update_preferences(model, auto_failover, rotation_strategy, timeout_secs)
    }

    pub async fn test_groq_connection(
        &self,
        slot: Option<KeySlot>,
    ) -> Result<FailoverCompletion, AIError> {
        self.groq_provider.test_connection(slot).await
    }

    pub fn get_user_and_goals(&self) -> Result<(UserProfile, NutritionGoals)> {
        let user_repo = UserRepository::new(&self.db);
        let user = user_repo
            .get_user(DEFAULT_USER_ID)?
            .unwrap_or_else(UserProfile::default);
        let goals = user_repo
            .get_nutrition_goals(DEFAULT_USER_ID)?
            .unwrap_or_else(|| calculate_nutrition_goals(&user));
        Ok((user, goals))
    }

    pub fn save_onboarding_profile(
        &self,
        mut user: UserProfile,
        custom_calorie_override: Option<f64>,
    ) -> Result<(UserProfile, NutritionGoals)> {
        user.id = DEFAULT_USER_ID.to_string();
        user.onboarding_completed = true;
        if user.starting_weight_kg <= 0.0 {
            user.starting_weight_kg = user.current_weight_kg;
        }
        let user_repo = UserRepository::new(&self.db);
        user_repo.upsert_user(&user)?;

        let mut goals = calculate_nutrition_goals(&user);
        if let Some(custom_kcal) = custom_calorie_override {
            goals = crate::core::nutrition::apply_custom_calorie_target(
                goals,
                custom_kcal,
                user.biological_sex,
            );
        }
        user_repo.upsert_nutrition_goals(&goals)?;

        let weight_repo = WeightRepository::new(&self.db);
        if weight_repo.list_weight_logs(DEFAULT_USER_ID, 1)?.is_empty() {
            weight_repo.insert_weight_log(
                DEFAULT_USER_ID,
                user.current_weight_kg,
                &today_str(),
                Some("Initial onboarding weight"),
            )?;
        }

        let _ = self.reschedule_notifications();
        Ok((user, goals))
    }

    pub fn load_dashboard_snapshot(&self) -> Result<DashboardSnapshot> {
        let (user, goals) = self.get_user_and_goals()?;
        let today = today_str();
        let food_repo = FoodRepository::new(&self.db);
        let activity_repo = ActivityRepository::new(&self.db);
        let weight_repo = WeightRepository::new(&self.db);
        let ai_repo = AiRepository::new(&self.db);

        let today_meals = food_repo.get_meals_for_date(DEFAULT_USER_ID, &today)?;
        let today_acts = activity_repo.list_activity_logs_between(DEFAULT_USER_ID, &today, &today)?;
        let activity =
            summarize_daily_activity(&today, user.daily_walking_goal_km, &today_acts);
        let water_logs = activity_repo.list_water_logs_between(DEFAULT_USER_ID, &today, &today)?;
        let hydration = summarize_daily_hydration(&today, user.daily_water_goal_ml, &water_logs);
        let nutrition = aggregate_daily_nutrition(
            &today,
            goals.calorie_target,
            activity.active_calories_kcal,
            &today_meals,
        );

        let weight_logs = weight_repo.list_weight_logs(DEFAULT_USER_ID, 120)?;
        let weight_summary = analyze_weight_history(&user, &weight_logs);

        let thirty_ago = (Local::now().date_naive() - Duration::days(30))
            .format("%Y-%m-%d")
            .to_string();
        let recent_meals = food_repo.get_meals_between(DEFAULT_USER_ID, &thirty_ago, &today)?;
        let recent_acts =
            activity_repo.list_activity_logs_between(DEFAULT_USER_ID, &thirty_ago, &today)?;
        let habit_profile = compute_habit_profile(&user, &goals, &recent_meals, &recent_acts);
        let _ = ai_repo.upsert_habit_profile(&habit_profile);

        let daily_insight = build_daily_insight(&user, &goals, &nutrition, &activity, &hydration);
        let health_connect_status = self.bridge.health_connect_status();

        Ok(DashboardSnapshot {
            user,
            goals,
            nutrition,
            activity,
            hydration,
            today_meals,
            weight_summary,
            habit_profile,
            daily_insight,
            health_connect_status,
        })
    }

    pub fn search_foods(&self, query: &str) -> Result<Vec<FoodItem>> {
        FoodRepository::new(&self.db).search_foods(query, 80)
    }

    pub fn add_custom_food(&self, mut item: FoodItem) -> Result<FoodItem> {
        if item.id.trim().is_empty() {
            item.id = format!("custom-{}", uuid::Uuid::new_v4());
        }
        item.source = FoodSource::Custom;
        item.created_at = now_iso();
        FoodRepository::new(&self.db).upsert_food_item(&item)?;
        Ok(item)
    }

    pub fn update_food_price(&self, food_id: &str, price_inr: f64) -> Result<()> {
        FoodRepository::new(&self.db).update_food_price(food_id, price_inr)
    }

    pub fn log_catalog_food(
        &self,
        food: &FoodItem,
        quantity: f64,
        meal_type: MealType,
    ) -> Result<MealWithItems> {
        let item = scale_food_to_meal_item(food, quantity, None);
        let saved = FoodRepository::new(&self.db).log_meal_transaction(
            DEFAULT_USER_ID,
            &today_str(),
            meal_type,
            None,
            &[item],
        )?;
        let _ = self.cancel_redundant_meal_notification(meal_type);
        let _ = self.reschedule_notifications();
        Ok(saved)
    }

    pub fn log_meal_items(
        &self,
        meal_type: MealType,
        raw_input: Option<&str>,
        items: &[MealFoodItem],
    ) -> Result<MealWithItems> {
        let saved = FoodRepository::new(&self.db).log_meal_transaction(
            DEFAULT_USER_ID,
            &today_str(),
            meal_type,
            raw_input,
            items,
        )?;
        let _ = self.cancel_redundant_meal_notification(meal_type);
        let _ = self.reschedule_notifications();
        Ok(saved)
    }

    pub fn delete_meal(&self, meal_id: &str) -> Result<()> {
        FoodRepository::new(&self.db).delete_meal_log(meal_id)?;
        let _ = self.reschedule_notifications();
        Ok(())
    }

    pub async fn analyze_natural_food(
        &self,
        input: &str,
    ) -> Result<(PendingFoodEstimate, bool)> {
        let food_repo = FoodRepository::new(&self.db);
        if self.key_manager.has_any_configured_key().unwrap_or(false) {
            let context = build_user_context_prompt(&self.db, DEFAULT_USER_ID)?;
            match self
                .groq_provider
                .analyze_food_with_context(input, &context)
                .await
            {
                Ok(completion) => {
                    if let Ok(validated) = parse_and_validate_food_response(&completion.text) {
                        let pending = food_repo.save_pending_estimate(
                            DEFAULT_USER_ID,
                            input,
                            &format!("groq ({})", completion.slot_used.label()),
                            &validated,
                        )?;
                        return Ok((pending, true));
                    }
                }
                Err(e) => {
                    log::warn!("Groq food analysis fallback to local DB: {}", e.safe_user_message());
                }
            }
        }

        let catalog = food_repo.list_all_foods()?;
        let offline_resp = parse_offline_food_input(input, &catalog);
        let pending = food_repo.save_pending_estimate(
            DEFAULT_USER_ID,
            input,
            "offline_catalog",
            &offline_resp,
        )?;
        Ok((pending, false))
    }

    pub fn confirm_pending_food_estimate(
        &self,
        estimate_id: &str,
        meal_type: MealType,
        items: &[AiFoodItemEstimate],
        raw_input: &str,
    ) -> Result<MealWithItems> {
        let meal_items: Vec<MealFoodItem> = items
            .iter()
            .map(|i| MealFoodItem {
                id: uuid::Uuid::new_v4().to_string(),
                meal_log_id: String::new(),
                food_item_id: None,
                name: i.name.clone(),
                quantity: i.quantity,
                unit: i.unit.clone(),
                calories: i.calories,
                protein_g: i.protein,
                carbs_g: i.carbohydrates,
                fat_g: i.fat,
                fiber_g: i.fiber,
                cost_inr: i.estimated_cost_inr.unwrap_or(0.0),
            })
            .collect();

        let food_repo = FoodRepository::new(&self.db);
        let saved = food_repo.log_meal_transaction(
            DEFAULT_USER_ID,
            &today_str(),
            meal_type,
            Some(raw_input),
            &meal_items,
        )?;
        food_repo.mark_estimate_confirmed(estimate_id)?;
        let _ = self.cancel_redundant_meal_notification(meal_type);
        let _ = self.reschedule_notifications();
        Ok(saved)
    }

    pub fn log_weight(&self, weight_kg: f64, note: Option<&str>) -> Result<WeightLog> {
        let w = weight_kg.clamp(25.0, 300.0);
        WeightRepository::new(&self.db).insert_weight_log(
            DEFAULT_USER_ID,
            round1(w),
            &today_str(),
            note,
        )
    }

    pub fn log_manual_activity(
        &self,
        steps: u32,
        distance_km: f64,
        exercise_minutes: u32,
    ) -> Result<ActivityLog> {
        let (user, _) = self.get_user_and_goals()?;
        let dist = if distance_km > 0.0 {
            distance_km
        } else {
            crate::core::activity::estimate_distance_km_from_steps(steps)
        };
        let active_kcal = estimate_walking_calories_kcal(dist, user.current_weight_kg);
        let saved = ActivityRepository::new(&self.db).upsert_activity_log(
            DEFAULT_USER_ID,
            &today_str(),
            steps,
            dist,
            exercise_minutes,
            active_kcal,
            ActivitySource::Manual,
            None,
        )?;
        let _ = self.reschedule_notifications();
        Ok(saved)
    }

    pub fn sync_health_connect_today(&self) -> Result<Option<ActivityLog>> {
        let today = today_str();
        if let Some(payload) = self.bridge.read_health_connect_activity(&today)? {
            let saved = ActivityRepository::new(&self.db).upsert_activity_log(
                DEFAULT_USER_ID,
                &today,
                payload.steps,
                payload.distance_km,
                payload.exercise_minutes,
                payload.active_calories_kcal,
                ActivitySource::HealthConnect,
                Some("health_connect_today"),
            )?;
            let _ = self.reschedule_notifications();
            return Ok(Some(saved));
        }
        Ok(None)
    }

    pub fn log_water(&self, amount_ml: u32) -> Result<()> {
        ActivityRepository::new(&self.db).insert_water_log(
            DEFAULT_USER_ID,
            &today_str(),
            amount_ml.clamp(50, 3000),
        )?;
        Ok(())
    }

    pub async fn ask_ai_coach(&self, question: &str) -> Result<AiConversationMessage> {
        let ai_repo = AiRepository::new(&self.db);
        ai_repo.append_message(DEFAULT_USER_ID, AiChatRole::User, question, None, None)?;

        let context = build_user_context_prompt(&self.db, DEFAULT_USER_ID)?;
        let completion = self
            .groq_provider
            .chat_with_context(&context, question)
            .await
            .map_err(|e| anyhow::anyhow!("{}", e.safe_user_message()))?;

        ai_repo.append_message(
            DEFAULT_USER_ID,
            AiChatRole::Assistant,
            &completion.text,
            Some(&format!("groq ({})", completion.slot_used.label())),
            Some(completion.total_tokens),
        )
    }

    pub async fn generate_budget_recommendations(
        &self,
        remaining_budget_inr: f64,
        cooking_availability: crate::models::CookingAvailability,
        available_ingredients: &[String],
        use_ai: bool,
    ) -> Result<(Vec<BudgetMealOption>, bool)> {
        let snap = self.load_dashboard_snapshot()?;
        let rem_protein = (snap.goals.protein_target_g - snap.nutrition.consumed.protein_g).max(0.0);
        let rem_kcal = snap.nutrition.remaining_calories.max(250.0);

        if use_ai && self.key_manager.has_any_configured_key().unwrap_or(false) {
            let base_ctx = build_user_context_prompt(&self.db, DEFAULT_USER_ID)?;
            let prompt = format!(
                "{}\n\nBUDGET REQUEST:\nRemaining budget: ₹{:.0}\nCooking availability: {:?}\nAvailable ingredients: [{}]\nSuggest 4 affordable Indian meal options fitting this exact budget and cooking constraint.",
                base_ctx,
                remaining_budget_inr,
                cooking_availability,
                available_ingredients.join(", ")
            );
            if let Ok(completion) = self.groq_provider.generate_meal_plan_detailed(&prompt).await {
                if let Ok(options) = parse_and_validate_meal_plan(&completion.text) {
                    return Ok((options, true));
                }
            }
        }

        let catalog = FoodRepository::new(&self.db).list_all_foods()?;
        let options = recommend_budget_meals(
            &catalog,
            &BudgetPlannerRequest {
                remaining_budget_inr,
                remaining_calories: rem_kcal,
                remaining_protein_g: rem_protein,
                cooking_availability,
                dietary_restrictions: &snap.user.dietary_restrictions,
                available_ingredients,
            },
        );
        Ok((options, false))
    }

    pub fn log_budget_option(&self, opt: &BudgetMealOption, meal_type: MealType) -> Result<MealWithItems> {
        let items: Vec<MealFoodItem> = opt
            .items
            .iter()
            .map(|i| MealFoodItem {
                id: uuid::Uuid::new_v4().to_string(),
                meal_log_id: String::new(),
                food_item_id: i.food_item_id.clone(),
                name: i.name.clone(),
                quantity: i.quantity,
                unit: i.unit.clone(),
                calories: i.calories,
                protein_g: i.protein_g,
                carbs_g: i.carbs_g,
                fat_g: i.fat_g,
                fiber_g: i.fiber_g,
                cost_inr: i.cost_inr,
            })
            .collect();
        self.log_meal_items(meal_type, Some(&opt.title), &items)
    }

    pub fn compute_period_analytics(&self, days: usize, label: &str) -> Result<PeriodAnalyticsReport> {
        let (user, goals) = self.get_user_and_goals()?;
        let today = Local::now().date_naive();
        let start = today - Duration::days((days.max(1) - 1) as i64);
        let start_str = start.format("%Y-%m-%d").to_string();
        let end_str = today.format("%Y-%m-%d").to_string();

        let food_repo = FoodRepository::new(&self.db);
        let activity_repo = ActivityRepository::new(&self.db);

        let meals = food_repo.get_meals_between(DEFAULT_USER_ID, &start_str, &end_str)?;
        let acts = activity_repo.list_activity_logs_between(DEFAULT_USER_ID, &start_str, &end_str)?;
        let waters = activity_repo.list_water_logs_between(DEFAULT_USER_ID, &start_str, &end_str)?;

        let mut points = Vec::with_capacity(days);
        let mut logged_days = 0usize;
        let mut cal_ok_days = 0usize;
        let mut walk_ok_days = 0usize;

        let mut sum_cal = 0.0;
        let mut sum_pro = 0.0;
        let mut sum_carb = 0.0;
        let mut sum_fat = 0.0;
        let mut sum_fib = 0.0;
        let mut sum_dist = 0.0;
        let mut sum_steps: u64 = 0;
        let mut sum_water: u64 = 0;

        for offset in 0..days {
            let d = start + Duration::days(offset as i64);
            let d_str = d.format("%Y-%m-%d").to_string();
            let day_meals: Vec<MealWithItems> =
                meals.iter().filter(|m| m.meal.date == d_str).cloned().collect();
            let day_act = summarize_daily_activity(&d_str, user.daily_walking_goal_km, &acts);
            let day_water = summarize_daily_hydration(&d_str, user.daily_water_goal_ml, &waters);

            let cals: f64 = day_meals.iter().map(|m| m.meal.total_calories).sum();
            let pro: f64 = day_meals.iter().map(|m| m.meal.total_protein_g).sum();
            let carb: f64 = day_meals.iter().map(|m| m.meal.total_carbs_g).sum();
            let fat: f64 = day_meals.iter().map(|m| m.meal.total_fat_g).sum();
            let fib: f64 = day_meals.iter().map(|m| m.meal.total_fiber_g).sum();

            if !day_meals.is_empty() {
                logged_days += 1;
                sum_cal += cals;
                sum_pro += pro;
                sum_carb += carb;
                sum_fat += fat;
                sum_fib += fib;
                if cals <= goals.calorie_target + 150.0 && cals >= goals.calorie_target * 0.6 {
                    cal_ok_days += 1;
                }
            }
            if day_act.distance_km >= user.daily_walking_goal_km * 0.75 {
                walk_ok_days += 1;
            }
            sum_dist += day_act.distance_km;
            sum_steps += day_act.steps as u64;
            sum_water += day_water.consumed_ml as u64;

            points.push(DayStatPoint {
                date: d_str,
                label: d.format("%d %b").to_string(),
                calories: cals.round(),
                protein_g: round1(pro),
                distance_km: day_act.distance_km,
                steps: day_act.steps,
                water_ml: day_water.consumed_ml,
            });
        }

        let denom = logged_days.max(1) as f64;
        let days_f = days.max(1) as f64;
        let avg_cal = (sum_cal / denom).round();
        let avg_pro = round1(sum_pro / denom);
        let walk_pct = round1((walk_ok_days as f64 / days_f) * 100.0);
        let cal_pct = if logged_days == 0 {
            0.0
        } else {
            round1((cal_ok_days as f64 / logged_days as f64) * 100.0)
        };

        let summary_message = if logged_days == 0 {
            "Start logging meals and walks to unlock your trend insights.".to_string()
        } else {
            format!(
                "Averaging {:.0} kcal & {:.1}g protein on {} logged days. Total walking: {:.1} km ({:.0}% goal consistency).",
                avg_cal, avg_pro, logged_days, sum_dist, walk_pct
            )
        };

        Ok(PeriodAnalyticsReport {
            period_label: label.to_string(),
            days_count: days,
            logged_days,
            avg_calories: avg_cal,
            avg_protein_g: avg_pro,
            avg_carbs_g: round1(sum_carb / denom),
            avg_fat_g: round1(sum_fat / denom),
            avg_fiber_g: round1(sum_fib / denom),
            avg_distance_km: round1(sum_dist / days_f),
            total_distance_km: round1(sum_dist),
            avg_steps: (sum_steps as f64 / days_f).round() as u32,
            avg_water_ml: (sum_water as f64 / days_f).round() as u32,
            walking_consistency_pct: walk_pct,
            calorie_consistency_pct: cal_pct,
            daily_points: points,
            summary_message,
        })
    }

    pub fn reschedule_notifications(&self) -> Result<Vec<crate::models::ScheduledReminder>> {
        let (user, _) = self.get_user_and_goals()?;
        let notif_repo = NotificationRepository::new(&self.db);
        let settings = notif_repo.ensure_default_settings(DEFAULT_USER_ID)?;
        let food_repo = FoodRepository::new(&self.db);
        let activity_repo = ActivityRepository::new(&self.db);

        let today = today_str();
        let fourteen_ago = (Local::now().date_naive() - Duration::days(14))
            .format("%Y-%m-%d")
            .to_string();
        let recent_meals: Vec<_> = food_repo
            .get_meals_between(DEFAULT_USER_ID, &fourteen_ago, &today)?
            .into_iter()
            .map(|m| m.meal)
            .collect();
        let today_meals: Vec<_> = recent_meals
            .iter()
            .filter(|m| m.date == today)
            .cloned()
            .collect();
        let acts = activity_repo.list_activity_logs_between(DEFAULT_USER_ID, &today, &today)?;
        let act_summary = summarize_daily_activity(&today, user.daily_walking_goal_km, &acts);

        let plan = build_schedule_plan(
            &settings,
            &recent_meals,
            &today_meals,
            act_summary.distance_km,
            user.daily_walking_goal_km,
        );
        self.bridge.sync_notification_schedule(&plan)?;
        Ok(plan)
    }

    pub fn snooze_notification(&self, category: NotificationCategory) -> Result<()> {
        let notif_repo = NotificationRepository::new(&self.db);
        let mut settings = notif_repo.ensure_default_settings(DEFAULT_USER_ID)?;
        if let Some(setting) = settings.iter_mut().find(|s| s.category == category) {
            setting.snoozed_until = Some(snooze_until_iso(setting.snooze_minutes));
            notif_repo.upsert_setting(setting)?;
        }
        let _ = self.bridge.cancel_notification(category.notification_id());
        let _ = self.reschedule_notifications();
        Ok(())
    }

    pub fn save_notification_setting(&self, setting: &NotificationSetting) -> Result<()> {
        NotificationRepository::new(&self.db).upsert_setting(setting)?;
        let _ = self.reschedule_notifications();
        Ok(())
    }

    fn cancel_redundant_meal_notification(&self, meal_type: MealType) -> Result<()> {
        let cat = match meal_type {
            MealType::Breakfast => NotificationCategory::Morning,
            MealType::Lunch => NotificationCategory::Lunch,
            MealType::EveningSnack => NotificationCategory::EveningSnack,
            MealType::Dinner => NotificationCategory::Dinner,
        };
        self.bridge.cancel_notification(cat.notification_id())
    }

    pub fn export_backup(&self) -> Result<(String, String)> {
        let json = export_user_data_json(&self.db, DEFAULT_USER_ID)?;
        let backup_dir = self.bridge.app_data_dir().join("backups");
        let stamp = Local::now().format("%Y%m%d_%H%M%S");
        let db_backup_path = backup_dir.join(format!("calorie_cup_{}.db", stamp));
        let json_backup_path = backup_dir.join(format!("calorie_cup_{}.json", stamp));
        std::fs::create_dir_all(&backup_dir)?;
        self.db.backup_to_file(&db_backup_path)?;
        std::fs::write(&json_backup_path, &json)?;
        Ok((
            json_backup_path.display().to_string(),
            db_backup_path.display().to_string(),
        ))
    }
}

fn bootstrap_env_groq_keys(key_manager: &ApiKeyManager) {
    let vars = [
        (KeySlot::Key1, "GROQ_API_KEY_1"),
        (KeySlot::Key1, "GROQ_API_KEY"),
        (KeySlot::Key2, "GROQ_API_KEY_2"),
        (KeySlot::Key3, "GROQ_API_KEY_3"),
    ];
    for (slot, env_name) in vars {
        if let Ok(val) = std::env::var(env_name) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && key_manager.get_key_secret(slot).ok().flatten().is_none() {
                let _ = key_manager.add_or_update_key(slot, trimmed);
            }
        }
    }
}

pub fn build_daily_insight(
    user: &UserProfile,
    goals: &NutritionGoals,
    nutrition: &DailyNutritionSummary,
    activity: &DailyActivitySummary,
    hydration: &DailyHydrationSummary,
) -> String {
    let protein_pct = if goals.protein_target_g > 0.0 {
        nutrition.consumed.protein_g / goals.protein_target_g
    } else {
        1.0
    };

    if activity.distance_km >= 3.0 && protein_pct < 0.65 {
        return format!(
            "You walked {:.1} km today. Your protein intake ({:.0}/{:.0}g) could be improved — consider adding boiled eggs, dal, or curd to your next meal.",
            activity.distance_km, nutrition.consumed.protein_g, goals.protein_target_g
        );
    }

    if nutrition.meals.breakfast_kcal == 0.0 && nutrition.consumed.calories > 0.0 {
        return format!(
            "You skipped breakfast today and still have {:.0} kcal remaining. Focus on protein and fiber in your remaining meals rather than rushing.",
            nutrition.remaining_calories.max(0.0)
        );
    }

    if hydration.completion_pct < 45.0 {
        return format!(
            "Hydration is at {} / {} ml. A glass of water or spiced buttermilk helps energy and appetite control.",
            hydration.consumed_ml, hydration.goal_ml
        );
    }

    if activity.distance_km < user.daily_walking_goal_km * 0.5 {
        return format!(
            "A 20–30 minute walk adds ~2 km toward your {:.1} km goal without stressing recovery.",
            user.daily_walking_goal_km
        );
    }

    format!(
        "On track with {:.0} kcal remaining and {:.1} km walked. Keep protein steady at {:.0}g.",
        nutrition.remaining_calories.max(0.0),
        activity.distance_km,
        goals.protein_target_g
    )
}
