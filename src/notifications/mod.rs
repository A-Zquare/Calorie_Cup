use chrono::{Datelike, Duration, Local, NaiveDateTime, NaiveTime, Timelike};

use crate::models::{
    MealLog, MealType, NotificationCategory, NotificationSetting, ScheduledReminder,
};
use crate::utils::{parse_hhmm, today_str};

pub fn is_in_quiet_hours(time: NaiveTime, quiet_start: NaiveTime, quiet_end: NaiveTime) -> bool {
    if quiet_start == quiet_end {
        return false;
    }
    if quiet_start < quiet_end {
        time >= quiet_start && time < quiet_end
    } else {
        // Overnight window, e.g., 22:30 -> 06:30
        time >= quiet_start || time < quiet_end
    }
}

/// Computes adaptive reminder time (HH:MM) from historical meal logs when enabled.
pub fn compute_adaptive_time(
    setting: &NotificationSetting,
    recent_meals: &[MealLog],
) -> String {
    if !setting.adaptive_enabled {
        return setting.time_hhmm.clone();
    }

    let target_meal_type = match setting.category {
        NotificationCategory::Morning => Some(MealType::Breakfast),
        NotificationCategory::Lunch => Some(MealType::Lunch),
        NotificationCategory::EveningSnack => Some(MealType::EveningSnack),
        NotificationCategory::Dinner => Some(MealType::Dinner),
        _ => None,
    };

    let Some(meal_type) = target_meal_type else {
        return setting.time_hhmm.clone();
    };

    let mut minutes_samples: Vec<i64> = Vec::new();
    for meal in recent_meals.iter().filter(|m| m.meal_type == meal_type) {
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&meal.logged_at) {
            let local = dt.with_timezone(&Local);
            minutes_samples.push((local.hour() * 60 + local.minute()) as i64);
        }
    }

    if minutes_samples.len() < 3 {
        return setting.time_hhmm.clone();
    }

    let avg_min = (minutes_samples.iter().sum::<i64>() / minutes_samples.len() as i64) + 15;
    let clamped = avg_min.clamp(6 * 60, 23 * 60);
    format!("{:02}:{:02}", clamped / 60, clamped % 60)
}

/// Checks if a reminder is redundant because the user already logged that meal today.
pub fn is_redundant_for_today(
    category: NotificationCategory,
    today_meals: &[MealLog],
    today_distance_km: f64,
    walking_goal_km: f64,
) -> bool {
    match category {
        NotificationCategory::Morning => today_meals
            .iter()
            .any(|m| m.meal_type == MealType::Breakfast),
        NotificationCategory::Lunch => today_meals.iter().any(|m| m.meal_type == MealType::Lunch),
        NotificationCategory::EveningSnack => today_meals
            .iter()
            .any(|m| m.meal_type == MealType::EveningSnack),
        NotificationCategory::Dinner => today_meals.iter().any(|m| m.meal_type == MealType::Dinner),
        NotificationCategory::Walking => today_distance_km >= walking_goal_km,
        NotificationCategory::Water | NotificationCategory::DailySummary => false,
    }
}

/// Builds the list of active reminders to schedule via Android AlarmManager / native bridge.
pub fn build_schedule_plan(
    settings: &[NotificationSetting],
    recent_meals: &[MealLog],
    today_meals: &[MealLog],
    today_distance_km: f64,
    walking_goal_km: f64,
) -> Vec<ScheduledReminder> {
    let now = Local::now();
    let today = today_str();
    let today_meals_only: Vec<MealLog> = today_meals
        .iter()
        .filter(|m| m.date == today)
        .cloned()
        .collect();

    let mut plan = Vec::new();
    for s in settings {
        if !s.enabled {
            continue;
        }
        if is_redundant_for_today(
            s.category,
            &today_meals_only,
            today_distance_km,
            walking_goal_km,
        ) {
            continue;
        }

        let effective_hhmm = compute_adaptive_time(s, recent_meals);
        let Some(target_time) = parse_hhmm(&effective_hhmm) else {
            continue;
        };
        let q_start = parse_hhmm(&s.quiet_hours_start)
            .unwrap_or_else(|| NaiveTime::from_hms_opt(22, 30, 0).unwrap());
        let q_end = parse_hhmm(&s.quiet_hours_end)
            .unwrap_or_else(|| NaiveTime::from_hms_opt(6, 30, 0).unwrap());

        if is_in_quiet_hours(target_time, q_start, q_end) {
            continue;
        }

        let mut target_dt: NaiveDateTime = now.date_naive().and_time(target_time);
        if target_dt <= now.naive_local() {
            target_dt += Duration::days(1);
        }

        // Respect active snooze if still in the future
        if let Some(snooze_iso) = &s.snoozed_until {
            if let Ok(snooze_dt) = chrono::DateTime::parse_from_rfc3339(snooze_iso) {
                let snooze_local = snooze_dt.with_timezone(&Local).naive_local();
                if snooze_local > now.naive_local() && snooze_local > target_dt {
                    target_dt = snooze_local;
                }
            }
        }

        let epoch_ms = target_dt
            .and_local_timezone(Local)
            .single()
            .map(|dt| dt.timestamp_millis())
            .unwrap_or_else(|| (now + Duration::hours(1)).timestamp_millis());

        plan.push(ScheduledReminder {
            notification_id: s.category.notification_id(),
            category: s.category,
            title: s.category.title().to_string(),
            body: s.category.default_message().to_string(),
            trigger_at_epoch_ms: epoch_ms,
            time_hhmm: format!("{:02}:{:02}", target_dt.hour(), target_dt.minute()),
        });
    }

    plan.sort_by_key(|r| r.trigger_at_epoch_ms);
    plan
}

pub fn snooze_until_iso(minutes: u16) -> String {
    (chrono::Utc::now() + Duration::minutes(minutes.clamp(5, 180) as i64)).to_rfc3339()
}

pub fn is_weekend_day() -> bool {
    let wd = Local::now().weekday();
    matches!(wd, chrono::Weekday::Sat | chrono::Weekday::Sun)
}
