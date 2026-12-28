use std::sync::Arc;

use calorie_cup::ai::food_analyzer::parse_and_validate_food_response;
use calorie_cup::ai::meal_planner::parse_and_validate_meal_plan;
use calorie_cup::core::activity::{
    estimate_distance_km_from_steps, estimate_walking_calories_kcal, summarize_daily_activity,
    summarize_daily_hydration,
};
use calorie_cup::core::budget::{recommend_budget_meals, BudgetPlannerRequest};
use calorie_cup::core::food::{parse_offline_food_input, scale_food_to_meal_item, seed_foods};
use calorie_cup::core::nutrition::{
    aggregate_daily_nutrition, apply_custom_calorie_target, calculate_bmr,
    calculate_nutrition_goals, calculate_tdee, safe_calorie_floor,
};
use calorie_cup::core::weight::analyze_weight_history;
use calorie_cup::database::repositories::activity_repo::ActivityRepository;
use calorie_cup::database::repositories::export_repo::export_user_data_json;
use calorie_cup::database::repositories::food_repo::FoodRepository;
use calorie_cup::database::repositories::notification_repo::NotificationRepository;
use calorie_cup::database::repositories::user_repo::UserRepository;
use calorie_cup::database::repositories::weight_repo::WeightRepository;
use calorie_cup::database::Database;
use calorie_cup::models::{
    ActivityLog, ActivityLevel, ActivitySource, BiologicalSex, CookingAvailability, MealLog,
    MealType, NotificationCategory, NotificationSetting, UserProfile, WeightLog,
};
use calorie_cup::native::fallback::DesktopNativeBridge;
use calorie_cup::notifications::{
    build_schedule_plan, compute_adaptive_time, is_in_quiet_hours, is_redundant_for_today,
};
use calorie_cup::services::{AppService, DEFAULT_USER_ID};
use chrono::NaiveTime;

#[test]
fn test_bmr_tdee_and_safe_deficit() {
    let bmr_m = calculate_bmr(75.0, 175.0, 28, BiologicalSex::Male);
    // 10*75 + 6.25*175 - 5*28 + 5 = 750 + 1093.75 - 140 + 5 = 1708.75 -> 1708.8
    assert!((bmr_m - 1708.8).abs() < 0.2);

    let bmr_f = calculate_bmr(60.0, 160.0, 25, BiologicalSex::Female);
    // 600 + 1000 - 125 - 161 = 1314.0
    assert!((bmr_f - 1314.0).abs() < 0.2);

    let tdee = calculate_tdee(bmr_m, ActivityLevel::Light, 4.0, 3);
    assert!(tdee > bmr_m * 1.375);

    let mut profile = UserProfile::default();
    profile.biological_sex = BiologicalSex::Female;
    profile.current_weight_kg = 52.0;
    profile.target_weight_kg = 48.0;
    profile.height_cm = 152.0;
    profile.activity_level = ActivityLevel::Sedentary;
    profile.avg_walking_km = 0.0;
    profile.exercise_freq_per_week = 0;

    let goals = calculate_nutrition_goals(&profile);
    assert!(goals.calorie_target >= safe_calorie_floor(BiologicalSex::Female));
    assert!(goals.daily_deficit_kcal <= 750.0);
    assert!(goals.protein_target_g >= 60.0);

    // Custom calorie override must respect safe floor
    let overridden = apply_custom_calorie_target(goals, 750.0, BiologicalSex::Female);
    assert_eq!(overridden.calorie_target, 1200.0);
}

#[test]
fn test_offline_food_parsing_and_meal_aggregation() {
    let catalog = seed_foods();
    assert!(catalog.len() >= 40);

    let dosa_parse = parse_offline_food_input("I ate 3 dosa and tomato chutney.", &catalog);
    assert_eq!(dosa_parse.foods.len(), 2);
    assert_eq!(dosa_parse.foods[0].name, "Plain Dosa");
    assert_eq!(dosa_parse.foods[0].quantity, 3.0);
    assert_eq!(dosa_parse.foods[0].calories, 360.0);
    assert_eq!(dosa_parse.foods[1].name, "Tomato Chutney");
    assert!((dosa_parse.total_calories - 402.0).abs() < 0.1);

    let egg_parse = parse_offline_food_input("Had 2 boiled eggs and rice", &catalog);
    assert_eq!(egg_parse.foods.len(), 2);
    assert_eq!(egg_parse.foods[0].name, "Boiled Egg");
    assert_eq!(egg_parse.foods[0].quantity, 2.0);
    assert_eq!(egg_parse.foods[1].name, "Steamed White Rice");

    let dinner_parse = parse_offline_food_input("Tonight I ate 3 chapathi.", &catalog);
    assert_eq!(dinner_parse.meal_type, "dinner");
    assert_eq!(dinner_parse.foods[0].name, "Chapathi");
    assert_eq!(dinner_parse.foods[0].quantity, 3.0);
}

#[test]
fn test_budget_meal_planner_constraints() {
    let catalog = seed_foods();
    let restrictions: Vec<String> = vec![];
    let ingredients: Vec<String> = vec![];
    let options = recommend_budget_meals(
        &catalog,
        &BudgetPlannerRequest {
            remaining_budget_inr: 50.0,
            remaining_calories: 550.0,
            remaining_protein_g: 25.0,
            cooking_availability: CookingAvailability::None,
            dietary_restrictions: &restrictions,
            available_ingredients: &ingredients,
        },
    );
    assert!(!options.is_empty());
    for opt in &options {
        assert!(opt.total_cost_inr <= 50.0);
        assert!(!opt.requires_cooking);
    }
}

#[test]
fn test_weight_weekly_averages_and_plateau() {
    let mut profile = UserProfile::default();
    profile.starting_weight_kg = 80.0;
    profile.current_weight_kg = 78.8;
    profile.target_weight_kg = 72.0;

    let logs = vec![
        WeightLog {
            id: "1".into(),
            user_id: "u".into(),
            weight_kg: 80.0,
            recorded_date: "2026-11-02".into(),
            recorded_at: "2026-11-02T08:00:00Z".into(),
            note: None,
        },
        WeightLog {
            id: "2".into(),
            user_id: "u".into(),
            weight_kg: 79.6,
            recorded_date: "2026-11-04".into(),
            recorded_at: "2026-11-04T08:00:00Z".into(),
            note: None,
        },
        WeightLog {
            id: "3".into(),
            user_id: "u".into(),
            weight_kg: 79.2,
            recorded_date: "2026-11-09".into(),
            recorded_at: "2026-11-09T08:00:00Z".into(),
            note: None,
        },
        WeightLog {
            id: "4".into(),
            user_id: "u".into(),
            weight_kg: 78.8,
            recorded_date: "2026-11-11".into(),
            recorded_at: "2026-11-11T08:00:00Z".into(),
            note: None,
        },
    ];

    let summary = analyze_weight_history(&profile, &logs);
    assert_eq!(summary.weekly_averages.len(), 2);
    assert!((summary.weekly_averages[0].average_weight_kg - 79.8).abs() < 0.01);
    assert!((summary.weekly_averages[1].average_weight_kg - 79.0).abs() < 0.01);
    assert!((summary.weekly_trend_kg.unwrap() - (-0.8)).abs() < 0.01);
}

#[test]
fn test_activity_prevents_double_counting_and_hydration() {
    let logs = vec![
        ActivityLog {
            id: "a1".into(),
            user_id: "u".into(),
            date: "2026-12-28".into(),
            steps: 6500,
            distance_km: 4.88,
            exercise_minutes: 45,
            active_calories_kcal: 240.0,
            source: ActivitySource::HealthConnect,
            external_id: None,
            synced_at: "2026-12-28T10:00:00Z".into(),
        },
        ActivityLog {
            id: "a2".into(),
            user_id: "u".into(),
            date: "2026-12-28".into(),
            steps: 4000,
            distance_km: 3.0,
            exercise_minutes: 30,
            active_calories_kcal: 150.0,
            source: ActivitySource::Manual,
            external_id: None,
            synced_at: "2026-12-28T10:05:00Z".into(),
        },
    ];

    let summary = summarize_daily_activity("2026-12-28", 5.0, &logs);
    assert_eq!(summary.steps, 6500);
    assert!((summary.distance_km - 4.88).abs() < 0.01);
    assert!(summary.health_connect_synced);
    assert!((estimate_distance_km_from_steps(4000) - 3.0).abs() < 0.01);
    assert!(estimate_walking_calories_kcal(5.0, 75.0) > 200.0);

    let hyd = summarize_daily_hydration("2026-12-28", 2500, &[]);
    assert_eq!(hyd.consumed_ml, 0);
}

#[test]
fn test_sqlite_repositories_persistence_and_transactions() {
    let db = Database::open_in_memory().unwrap();
    let service = AppService::new_with_db(db.clone(), Arc::new(DesktopNativeBridge::new())).unwrap();

    let mut user = UserProfile::default();
    user.name = "Karthik".to_string();
    user.current_weight_kg = 82.0;
    user.target_weight_kg = 74.0;
    let (saved_user, saved_goals) = service.save_onboarding_profile(user, None).unwrap();
    assert!(saved_user.onboarding_completed);
    assert!(saved_goals.calorie_target >= 1500.0);

    let food_repo = FoodRepository::new(&db);
    let dosa = food_repo.search_foods("Plain Dosa", 5).unwrap().remove(0);
    let meal_item = scale_food_to_meal_item(&dosa, 3.0, None);
    let meal = food_repo
        .log_meal_transaction(
            DEFAULT_USER_ID,
            "2026-12-28",
            MealType::Dinner,
            Some("3 dosa"),
            &[meal_item],
        )
        .unwrap();
    assert_eq!(meal.meal.total_calories, 360.0);

    let fetched = food_repo.get_meals_for_date(DEFAULT_USER_ID, "2026-12-28").unwrap();
    assert_eq!(fetched.len(), 1);
    let agg = aggregate_daily_nutrition("2026-12-28", saved_goals.calorie_target, 180.0, &fetched);
    assert_eq!(agg.meals.dinner_kcal, 360.0);

    let weight_repo = WeightRepository::new(&db);
    weight_repo
        .insert_weight_log(DEFAULT_USER_ID, 81.4, "2026-12-28", Some("Morning"))
        .unwrap();
    let updated_user = UserRepository::new(&db).get_user(DEFAULT_USER_ID).unwrap().unwrap();
    assert_eq!(updated_user.current_weight_kg, 81.4);

    let act_repo = ActivityRepository::new(&db);
    act_repo.insert_water_log(DEFAULT_USER_ID, "2026-12-28", 500).unwrap();

    let notif_repo = NotificationRepository::new(&db);
    let settings = notif_repo.ensure_default_settings(DEFAULT_USER_ID).unwrap();
    assert_eq!(settings.len(), 7);

    let exported = export_user_data_json(&db, DEFAULT_USER_ID).unwrap();
    assert!(exported.contains("Karthik"));
    assert!(exported.contains("Plain Dosa"));
}

#[test]
fn test_ai_response_validation_and_rejection() {
    let valid_json = r#"```json
    {
      "meal_type": "dinner",
      "foods": [
        {
          "name": "Dosa",
          "quantity": 3,
          "unit": "pieces",
          "calories": 360,
          "protein": 9,
          "carbohydrates": 60,
          "fat": 9
        }
      ],
      "total_calories": 360,
      "confidence": "medium"
    }
    ```"#;
    let parsed = parse_and_validate_food_response(valid_json).unwrap();
    assert_eq!(parsed.foods.len(), 1);
    assert_eq!(parsed.total_calories, 360.0);

    // Reject implausible / corrupted AI outputs
    let bad_json = r#"{"meal_type":"lunch","foods":[{"name":"Dosa","quantity":-2,"unit":"pc","calories":100,"protein":3,"carbohydrates":20,"fat":3}],"total_calories":100,"confidence":"high"}"#;
    assert!(parse_and_validate_food_response(bad_json).is_err());

    let plan_json = r#"{"options":[{"title":"Eggs & Chapathi","items":[{"name":"Boiled Egg","quantity":2,"unit":"piece","calories":150,"protein_g":12.6,"carbs_g":1.2,"fat_g":10.4,"fiber_g":0,"cost_inr":18}],"total_cost_inr":18,"total_calories":150,"total_protein_g":12.6,"total_carbs_g":1.2,"total_fat_g":10.4,"total_fiber_g":0,"requires_cooking":false,"rationale":"Affordable protein"}]}"#;
    let plan = parse_and_validate_meal_plan(plan_json).unwrap();
    assert_eq!(plan.len(), 1);
    assert_eq!(plan[0].total_calories, 150.0);
}

#[test]
fn test_notification_quiet_hours_and_redundancy() {
    let q_start = NaiveTime::from_hms_opt(22, 30, 0).unwrap();
    let q_end = NaiveTime::from_hms_opt(6, 30, 0).unwrap();
    assert!(is_in_quiet_hours(
        NaiveTime::from_hms_opt(23, 15, 0).unwrap(),
        q_start,
        q_end
    ));
    assert!(!is_in_quiet_hours(
        NaiveTime::from_hms_opt(13, 0, 0).unwrap(),
        q_start,
        q_end
    ));

    let today_meals = vec![MealLog {
        id: "m1".into(),
        user_id: "u".into(),
        date: calorie_cup::utils::today_str(),
        meal_type: MealType::Breakfast,
        raw_input: None,
        total_calories: 300.0,
        total_protein_g: 12.0,
        total_carbs_g: 45.0,
        total_fat_g: 8.0,
        total_fiber_g: 3.0,
        total_cost_inr: 30.0,
        logged_at: "2026-12-28T09:00:00Z".into(),
    }];

    assert!(is_redundant_for_today(
        NotificationCategory::Morning,
        &today_meals,
        1.0,
        5.0
    ));
    assert!(!is_redundant_for_today(
        NotificationCategory::Lunch,
        &today_meals,
        1.0,
        5.0
    ));

    let setting = NotificationSetting {
        id: "s1".into(),
        user_id: "u".into(),
        category: NotificationCategory::Morning,
        enabled: true,
        time_hhmm: "09:00".into(),
        adaptive_enabled: true,
        quiet_hours_start: "22:30".into(),
        quiet_hours_end: "06:30".into(),
        snooze_minutes: 20,
        snoozed_until: None,
    };
    assert_eq!(compute_adaptive_time(&setting, &today_meals), "09:00");

    let plan = build_schedule_plan(&[setting], &today_meals, &today_meals, 0.0, 5.0);
    assert!(plan.is_empty());
}

#[test]
fn test_analytics_reports_habits_and_ai_context() {
    let db = Database::open_in_memory().unwrap();
    let service = AppService::new_with_db(db.clone(), Arc::new(DesktopNativeBridge::new())).unwrap();

    let mut user = UserProfile::default();
    user.name = "Meera".to_string();
    user.daily_food_budget_inr = 120.0;
    service.save_onboarding_profile(user, None).unwrap();

    let dosa = service.search_foods("Plain Dosa").unwrap().remove(0);
    service.log_catalog_food(&dosa, 3.0, MealType::Dinner).unwrap();
    service.log_manual_activity(6500, 4.9, 45).unwrap();
    service.log_water(750).unwrap();

    let weekly = service.compute_period_analytics(7, "Weekly").unwrap();
    assert_eq!(weekly.days_count, 7);
    assert_eq!(weekly.logged_days, 1);
    assert_eq!(weekly.avg_calories, 360.0);
    assert!((weekly.total_distance_km - 4.9).abs() < 0.05);

    let monthly = service.compute_period_analytics(30, "Monthly").unwrap();
    assert_eq!(monthly.days_count, 30);

    let snap = service.load_dashboard_snapshot().unwrap();
    assert_eq!(snap.habit_profile.top_foods[0], "Plain Dosa");
    assert!(snap.daily_insight.contains("walked 4.9 km"));

    let ctx = calorie_cup::ai::context_builder::build_user_context_prompt(&db, DEFAULT_USER_ID).unwrap();
    assert!(ctx.contains("Meera"));
    assert!(ctx.contains("Plain Dosa"));
    assert!(ctx.contains("4.90 km"));
}
