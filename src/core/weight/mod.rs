use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};

use crate::models::{
    MonthlyWeightTrend, UserProfile, WeeklyWeightAverage, WeightLog, WeightSummary,
};
use crate::utils::{parse_date, round1, round2};

/// Summarizes weight history using weekly averages and monthly trends so single-day
/// water/sodium fluctuations never trigger reactive calorie adjustments.
pub fn analyze_weight_history(profile: &UserProfile, logs: &[WeightLog]) -> WeightSummary {
    let mut sorted = logs.to_vec();
    sorted.sort_by(|a, b| {
        a.recorded_date
            .cmp(&b.recorded_date)
            .then_with(|| a.recorded_at.cmp(&b.recorded_at))
    });

    let starting = sorted
        .first()
        .map(|l| l.weight_kg)
        .unwrap_or(profile.starting_weight_kg);
    let current = sorted
        .last()
        .map(|l| l.weight_kg)
        .unwrap_or(profile.current_weight_kg);
    let total_change = round2(current - starting);
    let remaining = round2(current - profile.target_weight_kg);

    let weekly_averages = compute_weekly_averages(&sorted);
    let monthly_trends = compute_monthly_trends(&sorted);

    let current_weekly_avg = weekly_averages.last().map(|w| w.average_weight_kg);
    let previous_weekly_avg = if weekly_averages.len() >= 2 {
        Some(weekly_averages[weekly_averages.len() - 2].average_weight_kg)
    } else {
        None
    };

    let weekly_trend = match (current_weekly_avg, previous_weekly_avg) {
        (Some(cur), Some(prev)) => Some(round2(cur - prev)),
        _ => None,
    };

    let plateau_detected = if profile.target_weight_kg < current && weekly_averages.len() >= 3 {
        let last = &weekly_averages[weekly_averages.len() - 1];
        let prev = &weekly_averages[weekly_averages.len() - 2];
        let older = &weekly_averages[weekly_averages.len() - 3];
        let d1 = (last.average_weight_kg - prev.average_weight_kg).abs();
        let d2 = (prev.average_weight_kg - older.average_weight_kg).abs();
        d1 < 0.12 && d2 < 0.12
    } else {
        false
    };

    let coach_note = match weekly_trend {
        Some(delta) if delta <= -0.15 => format!(
            "Your weekly average decreased by {:.2} kg. Steady, sustainable progress.",
            delta.abs()
        ),
        Some(delta) if delta.abs() < 0.15 => {
            if plateau_detected {
                "Your 3-week rolling average has plateaued. Review average intake and daily step consistency before adjusting targets."
                    .to_string()
            } else {
                "Your weekly average is steady. Daily scale fluctuations are normal — keep consistent habits."
                    .to_string()
            }
        }
        Some(delta) => format!(
            "Your weekly average nudged up +{:.2} kg (often water retention or sodium). Avoid crash dieting; check weekly intake.",
            delta
        ),
        None => "Log your weight a few times per week to unlock weekly rolling trend averages."
            .to_string(),
    };

    WeightSummary {
        starting_weight_kg: round1(starting),
        current_weight_kg: round1(current),
        target_weight_kg: round1(profile.target_weight_kg),
        total_change_kg: total_change,
        remaining_to_target_kg: remaining,
        current_weekly_avg_kg: current_weekly_avg,
        previous_weekly_avg_kg: previous_weekly_avg,
        weekly_trend_kg: weekly_trend,
        weekly_averages,
        monthly_trends,
        plateau_detected,
        coach_note,
    }
}

pub fn compute_weekly_averages(sorted_logs: &[WeightLog]) -> Vec<WeeklyWeightAverage> {
    let mut by_week: BTreeMap<NaiveDate, Vec<&WeightLog>> = BTreeMap::new();
    for log in sorted_logs {
        if let Some(d) = parse_date(&log.recorded_date) {
            let days_from_mon = d.weekday().num_days_from_monday() as i64;
            let week_start = d - chrono::Duration::days(days_from_mon);
            by_week.entry(week_start).or_default().push(log);
        }
    }

    let mut out: Vec<WeeklyWeightAverage> = Vec::with_capacity(by_week.len());
    let mut prev_avg: Option<f64> = None;

    for (week_start, entries) in by_week {
        let week_end = week_start + chrono::Duration::days(6);
        let sum: f64 = entries.iter().map(|e| e.weight_kg).sum();
        let avg = round2(sum / entries.len() as f64);
        let min = entries
            .iter()
            .map(|e| e.weight_kg)
            .fold(f64::INFINITY, f64::min);
        let max = entries
            .iter()
            .map(|e| e.weight_kg)
            .fold(f64::NEG_INFINITY, f64::max);
        let delta = prev_avg.map(|p| round2(avg - p));
        prev_avg = Some(avg);

        out.push(WeeklyWeightAverage {
            week_start: week_start.format("%Y-%m-%d").to_string(),
            week_end: week_end.format("%Y-%m-%d").to_string(),
            average_weight_kg: avg,
            min_weight_kg: round1(min),
            max_weight_kg: round1(max),
            entry_count: entries.len(),
            delta_from_prev_week_kg: delta,
        });
    }

    out
}

pub fn compute_monthly_trends(sorted_logs: &[WeightLog]) -> Vec<MonthlyWeightTrend> {
    let mut by_month: BTreeMap<String, Vec<&WeightLog>> = BTreeMap::new();
    for log in sorted_logs {
        if log.recorded_date.len() >= 7 {
            let month = log.recorded_date[..7].to_string();
            by_month.entry(month).or_default().push(log);
        }
    }

    let mut out = Vec::with_capacity(by_month.len());
    for (month, entries) in by_month {
        let sum: f64 = entries.iter().map(|e| e.weight_kg).sum();
        let avg = round2(sum / entries.len() as f64);
        let start = entries.first().map(|e| e.weight_kg).unwrap_or(avg);
        let end = entries.last().map(|e| e.weight_kg).unwrap_or(avg);
        out.push(MonthlyWeightTrend {
            month,
            average_weight_kg: avg,
            start_weight_kg: round1(start),
            end_weight_kg: round1(end),
            delta_kg: round2(end - start),
            entry_count: entries.len(),
        });
    }
    out
}
