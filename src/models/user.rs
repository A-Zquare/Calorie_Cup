use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BiologicalSex {
    Male,
    Female,
    Other,
}

impl BiologicalSex {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Male => "male",
            Self::Female => "female",
            Self::Other => "other",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "male" | "m" => Self::Male,
            "female" | "f" => Self::Female,
            _ => Self::Other,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Male => "Male",
            Self::Female => "Female",
            Self::Other => "Prefer not to say / Other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityLevel {
    Sedentary,
    Light,
    Moderate,
    Active,
    VeryActive,
}

impl ActivityLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Sedentary => "sedentary",
            Self::Light => "light",
            Self::Moderate => "moderate",
            Self::Active => "active",
            Self::VeryActive => "very_active",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "sedentary" => Self::Sedentary,
            "light" | "lightly_active" => Self::Light,
            "moderate" | "moderately_active" => Self::Moderate,
            "active" => Self::Active,
            "very_active" => Self::VeryActive,
            _ => Self::Light,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Sedentary => "Sedentary (desk work, minimal walking)",
            Self::Light => "Lightly Active (light daily walking)",
            Self::Moderate => "Moderately Active (regular walks / workouts)",
            Self::Active => "Active (daily movement / training)",
            Self::VeryActive => "Very Active (physical job or heavy training)",
        }
    }

    pub fn multiplier(&self) -> f64 {
        match self {
            Self::Sedentary => 1.2,
            Self::Light => 1.375,
            Self::Moderate => 1.55,
            Self::Active => 1.725,
            Self::VeryActive => 1.9,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CookingAvailability {
    FullKitchen,
    Minimal,
    None,
}

impl CookingAvailability {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::FullKitchen => "full_kitchen",
            Self::Minimal => "minimal",
            Self::None => "none",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "full_kitchen" | "full" | "yes" => Self::FullKitchen,
            "minimal" | "basic" => Self::Minimal,
            "none" | "no" | "cannot_cook" => Self::None,
            _ => Self::Minimal,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::FullKitchen => "Full kitchen access",
            Self::Minimal => "Minimal (kettle / stove basics)",
            Self::None => "No cooking available (ready / outside food)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "dark" => Self::Dark,
            _ => Self::Light,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MealTimings {
    pub breakfast: String,
    pub lunch: String,
    pub evening_snack: String,
    pub dinner: String,
}

impl Default for MealTimings {
    fn default() -> Self {
        Self {
            breakfast: "08:30".to_string(),
            lunch: "13:00".to_string(),
            evening_snack: "17:00".to_string(),
            dinner: "20:30".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: String,
    pub name: String,
    pub age: u16,
    pub height_cm: f64,
    pub starting_weight_kg: f64,
    pub current_weight_kg: f64,
    pub target_weight_kg: f64,
    pub biological_sex: BiologicalSex,
    pub activity_level: ActivityLevel,
    pub avg_walking_km: f64,
    pub exercise_freq_per_week: u8,
    pub strength_freq_per_week: u8,
    pub daily_walking_goal_km: f64,
    pub daily_water_goal_ml: u32,
    pub daily_food_budget_inr: f64,
    pub cooking_availability: CookingAvailability,
    pub common_foods: Vec<String>,
    pub food_preferences: Vec<String>,
    pub dietary_restrictions: Vec<String>,
    pub wake_time: String,
    pub sleep_time: String,
    pub meal_timings: MealTimings,
    pub theme_mode: ThemeMode,
    pub onboarding_completed: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl Default for UserProfile {
    fn default() -> Self {
        Self {
            id: "default-user".to_string(),
            name: String::new(),
            age: 26,
            height_cm: 170.0,
            starting_weight_kg: 76.0,
            current_weight_kg: 76.0,
            target_weight_kg: 68.0,
            biological_sex: BiologicalSex::Male,
            activity_level: ActivityLevel::Light,
            avg_walking_km: 4.0,
            exercise_freq_per_week: 3,
            strength_freq_per_week: 2,
            daily_walking_goal_km: 5.0,
            daily_water_goal_ml: 2500,
            daily_food_budget_inr: 200.0,
            cooking_availability: CookingAvailability::Minimal,
            common_foods: vec![
                "Dosa".to_string(),
                "Idli".to_string(),
                "Rice".to_string(),
                "Chapathi".to_string(),
                "Boiled Eggs".to_string(),
            ],
            food_preferences: vec!["South Indian".to_string(), "Home-style".to_string()],
            dietary_restrictions: vec![],
            wake_time: "07:00".to_string(),
            sleep_time: "23:00".to_string(),
            meal_timings: MealTimings::default(),
            theme_mode: ThemeMode::Light,
            onboarding_completed: false,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }
}
