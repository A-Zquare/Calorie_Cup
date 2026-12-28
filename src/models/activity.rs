use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivitySource {
    HealthConnect,
    Manual,
}

impl ActivitySource {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::HealthConnect => "health_connect",
            Self::Manual => "manual",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "health_connect" => Self::HealthConnect,
            _ => Self::Manual,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActivityLog {
    pub id: String,
    pub user_id: String,
    pub date: String,
    pub steps: u32,
    pub distance_km: f64,
    pub exercise_minutes: u32,
    pub active_calories_kcal: f64,
    pub source: ActivitySource,
    pub external_id: Option<String>,
    pub synced_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaterLog {
    pub id: String,
    pub user_id: String,
    pub date: String,
    pub amount_ml: u32,
    pub logged_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DailyActivitySummary {
    pub date: String,
    pub steps: u32,
    pub distance_km: f64,
    pub exercise_minutes: u32,
    pub active_calories_kcal: f64,
    pub walking_goal_km: f64,
    pub goal_completion_pct: f64,
    pub health_connect_synced: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DailyHydrationSummary {
    pub date: String,
    pub consumed_ml: u32,
    pub goal_ml: u32,
    pub completion_pct: f64,
    pub entries: Vec<WaterLog>,
}
