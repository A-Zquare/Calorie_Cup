use crate::models::{
    ActivityLog, ActivitySource, DailyActivitySummary, DailyHydrationSummary, WaterLog,
};
use crate::utils::round2;

/// Estimates walking distance (km) from step count using average stride length (~0.75 m).
pub fn estimate_distance_km_from_steps(steps: u32) -> f64 {
    round2((steps as f64) * 0.00075)
}

/// Estimates walking energy expenditure above rest (~0.72 kcal * kg * km).
pub fn estimate_walking_calories_kcal(distance_km: f64, weight_kg: f64) -> f64 {
    (distance_km.max(0.0) * weight_kg.clamp(35.0, 200.0) * 0.72).round()
}

/// Combines activity logs for a single date while preventing double-counting between
/// Health Connect and manual fallback entries.
pub fn summarize_daily_activity(
    date: &str,
    walking_goal_km: f64,
    logs: &[ActivityLog],
) -> DailyActivitySummary {
    let day_logs: Vec<&ActivityLog> = logs.iter().filter(|l| l.date == date).collect();
    let hc = day_logs
        .iter()
        .find(|l| l.source == ActivitySource::HealthConnect);
    let manual = day_logs.iter().find(|l| l.source == ActivitySource::Manual);

    // Prefer Health Connect when synced; take max if manual has additional distance/steps,
    // never summing both to avoid double counting.
    let (steps, distance_km, exercise_minutes, active_calories_kcal, hc_synced) = match (hc, manual)
    {
        (Some(h), Some(m)) => (
            h.steps.max(m.steps),
            h.distance_km.max(m.distance_km),
            h.exercise_minutes.max(m.exercise_minutes),
            h.active_calories_kcal.max(m.active_calories_kcal),
            true,
        ),
        (Some(h), None) => (
            h.steps,
            h.distance_km,
            h.exercise_minutes,
            h.active_calories_kcal,
            true,
        ),
        (None, Some(m)) => (
            m.steps,
            m.distance_km,
            m.exercise_minutes,
            m.active_calories_kcal,
            false,
        ),
        (None, None) => (0, 0.0, 0, 0.0, false),
    };

    let goal = walking_goal_km.max(0.5);
    let completion = ((distance_km / goal) * 100.0).clamp(0.0, 150.0);

    DailyActivitySummary {
        date: date.to_string(),
        steps,
        distance_km: round2(distance_km),
        exercise_minutes,
        active_calories_kcal: active_calories_kcal.round(),
        walking_goal_km: goal,
        goal_completion_pct: round2(completion),
        health_connect_synced: hc_synced,
    }
}

pub fn summarize_daily_hydration(
    date: &str,
    goal_ml: u32,
    logs: &[WaterLog],
) -> DailyHydrationSummary {
    let entries: Vec<WaterLog> = logs.iter().filter(|l| l.date == date).cloned().collect();
    let consumed_ml: u32 = entries.iter().map(|e| e.amount_ml).sum();
    let goal = goal_ml.max(500);
    let pct = ((consumed_ml as f64 / goal as f64) * 100.0).clamp(0.0, 150.0);

    DailyHydrationSummary {
        date: date.to_string(),
        consumed_ml,
        goal_ml: goal,
        completion_pct: round2(pct),
        entries,
    }
}
