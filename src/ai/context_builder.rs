use anyhow::Result;
use chrono::{Duration, Local};

use crate::core::activity::{summarize_daily_activity, summarize_daily_hydration};
use crate::core::nutrition::{aggregate_daily_nutrition, calculate_nutrition_goals};
use crate::core::weight::analyze_weight_history;
use crate::database::repositories::{
    activity_repo::ActivityRepository, food_repo::FoodRepository, user_repo::UserRepository,
    weight_repo::WeightRepository,
};
use crate::database::Database;
use crate::models::UserProfile;
use crate::utils::today_str;

pub fn build_user_context_prompt(db: &Database, user_id: &str) -> Result<String> {
    let user_repo = UserRepository::new(db);
    let food_repo = FoodRepository::new(db);
    let weight_repo = WeightRepository::new(db);
    let activity_repo = ActivityRepository::new(db);

    let profile = user_repo
        .get_user(user_id)?
        .unwrap_or_else(UserProfile::default);
    let goals = user_repo
        .get_nutrition_goals(user_id)?
        .unwrap_or_else(|| calculate_nutrition_goals(&profile));

    let today = today_str();
    let seven_days_ago = (Local::now().date_naive() - Duration::days(7))
        .format("%Y-%m-%d")
        .to_string();

    let today_meals = food_repo.get_meals_for_date(user_id, &today)?;
    let recent_meals = food_repo.get_meals_between(user_id, &seven_days_ago, &today)?;
    let today_activities = activity_repo.list_activity_logs_between(user_id, &today, &today)?;
    let activity_summary =
        summarize_daily_activity(&today, profile.daily_walking_goal_km, &today_activities);
    let water_logs = activity_repo.list_water_logs_between(user_id, &today, &today)?;
    let hydration = summarize_daily_hydration(&today, profile.daily_water_goal_ml, &water_logs);

    let nutrition_summary = aggregate_daily_nutrition(
        &today,
        goals.calorie_target,
        activity_summary.active_calories_kcal,
        &today_meals,
    );
    let weight_logs = weight_repo.list_weight_logs(user_id, 60)?;
    let weight_summary = analyze_weight_history(&profile, &weight_logs);

    let remaining_budget = (profile.daily_food_budget_inr - nutrition_summary.total_cost_inr).max(0.0);
    let remaining_protein = (goals.protein_target_g - nutrition_summary.consumed.protein_g).max(0.0);

    let today_meal_lines: Vec<String> = today_meals
        .iter()
        .map(|m| {
            let names: Vec<String> = m
                .items
                .iter()
                .map(|i| format!("{} ({:.1} {})", i.name, i.quantity, i.unit))
                .collect();
            format!(
                "- {}: {} [{:.0} kcal, {:.1}g protein, ₹{:.0}]",
                m.meal.meal_type.label(),
                names.join(", "),
                m.meal.total_calories,
                m.meal.total_protein_g,
                m.meal.total_cost_inr
            )
        })
        .collect();

    let recent_meal_names: Vec<String> = recent_meals
        .iter()
        .take(10)
        .flat_map(|m| m.items.iter().map(|i| i.name.clone()))
        .collect();

    Ok(format!(
        "User: {} (Age {}, {:?}, {:.0}cm, current {:.1}kg -> target {:.1}kg)\n\
         Daily Targets: {:.0} kcal (TDEE {:.0}, BMR {:.0}), Protein {:.0}g, Carbs {:.0}g, Fat {:.0}g, Fiber {:.0}g\n\
         Today ({}): Consumed {:.0} kcal, Remaining {:.0} kcal | Protein {:.1}g (Remaining {:.1}g), Carbs {:.1}g, Fat {:.1}g, Fiber {:.1}g\n\
         Today Activity: {} steps, {:.2} km walked (goal {:.1} km), {} min exercise, {:.0} kcal active\n\
         Today Hydration: {} / {} ml\n\
         Budget & Cooking: Daily budget ₹{:.0}, Spent today ₹{:.0}, Remaining ₹{:.0}, Cooking: {:?}\n\
         Preferences: common foods [{}], preferences [{}], restrictions [{}]\n\
         Weight Trend: Weekly avg {:?} kg, Weekly delta {:?} kg, Coach note: {}\n\
         Today's Meals:\n{}\n\
         Recent foods (7d): {}",
        if profile.name.is_empty() { "User" } else { &profile.name },
        profile.age,
        profile.biological_sex,
        profile.height_cm,
        weight_summary.current_weight_kg,
        profile.target_weight_kg,
        goals.calorie_target,
        goals.tdee,
        goals.bmr,
        goals.protein_target_g,
        goals.carbs_target_g,
        goals.fat_target_g,
        goals.fiber_target_g,
        today,
        nutrition_summary.consumed.calories,
        nutrition_summary.remaining_calories,
        nutrition_summary.consumed.protein_g,
        remaining_protein,
        nutrition_summary.consumed.carbs_g,
        nutrition_summary.consumed.fat_g,
        nutrition_summary.consumed.fiber_g,
        activity_summary.steps,
        activity_summary.distance_km,
        profile.daily_walking_goal_km,
        activity_summary.exercise_minutes,
        activity_summary.active_calories_kcal,
        hydration.consumed_ml,
        hydration.goal_ml,
        profile.daily_food_budget_inr,
        nutrition_summary.total_cost_inr,
        remaining_budget,
        profile.cooking_availability,
        profile.common_foods.join(", "),
        profile.food_preferences.join(", "),
        profile.dietary_restrictions.join(", "),
        weight_summary.current_weekly_avg_kg,
        weight_summary.weekly_trend_kg,
        weight_summary.coach_note,
        if today_meal_lines.is_empty() {
            "  (no meals logged yet today)".to_string()
        } else {
            today_meal_lines.join("\n")
        },
        recent_meal_names.join(", "),
    ))
}
