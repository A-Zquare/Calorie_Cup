use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeightLog {
    pub id: String,
    pub user_id: String,
    pub weight_kg: f64,
    pub recorded_date: String,
    pub recorded_at: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeeklyWeightAverage {
    pub week_start: String,
    pub week_end: String,
    pub average_weight_kg: f64,
    pub min_weight_kg: f64,
    pub max_weight_kg: f64,
    pub entry_count: usize,
    pub delta_from_prev_week_kg: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonthlyWeightTrend {
    pub month: String,
    pub average_weight_kg: f64,
    pub start_weight_kg: f64,
    pub end_weight_kg: f64,
    pub delta_kg: f64,
    pub entry_count: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WeightSummary {
    pub starting_weight_kg: f64,
    pub current_weight_kg: f64,
    pub target_weight_kg: f64,
    pub total_change_kg: f64,
    pub remaining_to_target_kg: f64,
    pub current_weekly_avg_kg: Option<f64>,
    pub previous_weekly_avg_kg: Option<f64>,
    pub weekly_trend_kg: Option<f64>,
    pub weekly_averages: Vec<WeeklyWeightAverage>,
    pub monthly_trends: Vec<MonthlyWeightTrend>,
    pub plateau_detected: bool,
    pub coach_note: String,
}
