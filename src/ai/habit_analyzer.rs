use std::collections::{BTreeMap, HashMap};

use chrono::{Local, Timelike};

use crate::models::{ActivityLog, HabitProfile, MealType, MealWithItems, NutritionGoals, UserProfile};
use crate::utils::{now_iso, round1};

pub fn compute_habit_profile(
    profile: &UserProfile,
    goals: &NutritionGoals,
    meals: &[MealWithItems],
    activities: &[ActivityLog],
) -> HabitProfile {
    let mut meals_by_day: BTreeMap<String, Vec<&MealWithItems>> = BTreeMap::new();
    let mut food_counts: HashMap<String, usize> = HashMap::new();

    let mut bf_mins: Vec<u32> = Vec::new();
    let mut lunch_mins: Vec<u32> = Vec::new();
    let mut dinner_mins: Vec<u32> = Vec::new();

    for m in meals {
        meals_by_day
            .entry(m.meal.date.clone())
            .or_default()
            .push(m);
        for item in &m.items {
            *food_counts.entry(item.name.clone()).or_insert(0) += 1;
        }
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&m.meal.logged_at) {
            let local = dt.with_timezone(&Local);
            let mins = local.hour() * 60 + local.minute();
            match m.meal.meal_type {
                MealType::Breakfast => bf_mins.push(mins),
                MealType::Lunch => lunch_mins.push(mins),
                MealType::Dinner => dinner_mins.push(mins),
                MealType::EveningSnack => {}
            }
        }
    }

    let total_days = meals_by_day.len().max(1);
    let days_with_breakfast = meals_by_day
        .values()
        .filter(|day| day.iter().any(|m| m.meal.meal_type == MealType::Breakfast))
        .count();
    let skips_breakfast_rate = if meals_by_day.is_empty() {
        0.0
    } else {
        round1(((total_days - days_with_breakfast) as f64 / total_days as f64) * 100.0)
    };

    let days_meeting_protein = meals_by_day
        .values()
        .filter(|day| {
            let p: f64 = day.iter().map(|m| m.meal.total_protein_g).sum();
            p >= goals.protein_target_g * 0.8
        })
        .count();
    let protein_consistency_pct = if meals_by_day.is_empty() {
        0.0
    } else {
        round1((days_meeting_protein as f64 / total_days as f64) * 100.0)
    };

    let walking_days = activities
        .iter()
        .filter(|a| a.distance_km >= profile.daily_walking_goal_km * 0.75)
        .count();
    let walking_consistency_pct = if activities.is_empty() {
        0.0
    } else {
        round1((walking_days as f64 / activities.len() as f64) * 100.0)
    };

    let mut ranked_foods: Vec<(String, usize)> = food_counts.into_iter().collect();
    ranked_foods.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let top_foods: Vec<String> = ranked_foods.into_iter().take(5).map(|(n, _)| n).collect();

    let summary_text = if meals.is_empty() {
        "Log a few meals and walks to build your personal eating habit profile.".to_string()
    } else {
        format!(
            "Breakfast skipped {:.0}% of logged days. Protein goal consistency is {:.0}%, walking consistency is {:.0}%.",
            skips_breakfast_rate, protein_consistency_pct, walking_consistency_pct
        )
    };

    HabitProfile {
        id: format!("habit-{}", profile.id),
        user_id: profile.id.clone(),
        skips_breakfast_rate,
        avg_breakfast_time: avg_hhmm(&bf_mins),
        avg_lunch_time: avg_hhmm(&lunch_mins),
        avg_dinner_time: avg_hhmm(&dinner_mins),
        top_foods,
        protein_consistency_pct,
        walking_consistency_pct,
        summary_text,
        updated_at: now_iso(),
    }
}

fn avg_hhmm(samples: &[u32]) -> Option<String> {
    if samples.is_empty() {
        return None;
    }
    let avg = samples.iter().sum::<u32>() / samples.len() as u32;
    Some(format!("{:02}:{:02}", avg / 60, avg % 60))
}
