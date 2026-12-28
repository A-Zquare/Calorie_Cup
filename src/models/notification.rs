use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationCategory {
    Morning,
    Lunch,
    EveningSnack,
    Walking,
    Water,
    Dinner,
    DailySummary,
}

impl NotificationCategory {
    pub fn all() -> [Self; 7] {
        [
            Self::Morning,
            Self::Lunch,
            Self::EveningSnack,
            Self::Walking,
            Self::Water,
            Self::Dinner,
            Self::DailySummary,
        ]
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Morning => "morning",
            Self::Lunch => "lunch",
            Self::EveningSnack => "evening_snack",
            Self::Walking => "walking",
            Self::Water => "water",
            Self::Dinner => "dinner",
            Self::DailySummary => "daily_summary",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "morning" => Self::Morning,
            "lunch" => Self::Lunch,
            "evening_snack" | "evening" => Self::EveningSnack,
            "walking" => Self::Walking,
            "water" => Self::Water,
            "dinner" => Self::Dinner,
            "daily_summary" | "summary" => Self::DailySummary,
            _ => Self::Morning,
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            Self::Morning => "Morning Check-in",
            Self::Lunch => "Lunch Reminder",
            Self::EveningSnack => "Evening Snack Check",
            Self::Walking => "Daily Walk",
            Self::Water => "Hydration Reminder",
            Self::Dinner => "Dinner Log",
            Self::DailySummary => "Daily Summary",
        }
    }

    pub fn default_message(&self) -> &'static str {
        match self {
            Self::Morning => "Good morning! Have you had breakfast?",
            Self::Lunch => "Have you had lunch? Update your food diary.",
            Self::EveningSnack => "Any evening snacks to log?",
            Self::Walking => "Time for your daily walk!",
            Self::Water => "Remember to stay hydrated.",
            Self::Dinner => "What did you have for dinner?",
            Self::DailySummary => "Your daily nutrition report is ready.",
        }
    }

    pub fn default_time_hhmm(&self) -> &'static str {
        match self {
            Self::Morning => "09:00",
            Self::Lunch => "13:30",
            Self::EveningSnack => "17:30",
            Self::Walking => "18:15",
            Self::Water => "11:00",
            Self::Dinner => "21:00",
            Self::DailySummary => "21:45",
        }
    }

    pub fn notification_id(&self) -> i32 {
        match self {
            Self::Morning => 1001,
            Self::Lunch => 1002,
            Self::EveningSnack => 1003,
            Self::Walking => 1004,
            Self::Water => 1005,
            Self::Dinner => 1006,
            Self::DailySummary => 1007,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotificationSetting {
    pub id: String,
    pub user_id: String,
    pub category: NotificationCategory,
    pub enabled: bool,
    pub time_hhmm: String,
    pub adaptive_enabled: bool,
    pub quiet_hours_start: String,
    pub quiet_hours_end: String,
    pub snooze_minutes: u16,
    pub snoozed_until: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduledReminder {
    pub notification_id: i32,
    pub category: NotificationCategory,
    pub title: String,
    pub body: String,
    pub trigger_at_epoch_ms: i64,
    pub time_hhmm: String,
}
