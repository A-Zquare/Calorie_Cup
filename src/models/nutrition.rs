use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MealType {
    Breakfast,
    Lunch,
    EveningSnack,
    Dinner,
}

impl MealType {
    pub fn all() -> [Self; 4] {
        [Self::Breakfast, Self::Lunch, Self::EveningSnack, Self::Dinner]
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Breakfast => "breakfast",
            Self::Lunch => "lunch",
            Self::EveningSnack => "evening_snack",
            Self::Dinner => "dinner",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "breakfast" | "morning" => Self::Breakfast,
            "lunch" | "afternoon" => Self::Lunch,
            "evening_snack" | "evening_snacks" | "snack" | "snacks" | "evening" => {
                Self::EveningSnack
            }
            "dinner" | "night" | "supper" => Self::Dinner,
            _ => Self::Lunch,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Breakfast => "Breakfast",
            Self::Lunch => "Lunch",
            Self::EveningSnack => "Evening Snacks",
            Self::Dinner => "Dinner",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct MacroNutrients {
    pub calories: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
}

impl MacroNutrients {
    pub fn add(&mut self, other: &Self) {
        self.calories += other.calories;
        self.protein_g += other.protein_g;
        self.carbs_g += other.carbs_g;
        self.fat_g += other.fat_g;
        self.fiber_g += other.fiber_g;
    }

    pub fn scale(&self, factor: f64) -> Self {
        let f = factor.max(0.0);
        Self {
            calories: self.calories * f,
            protein_g: self.protein_g * f,
            carbs_g: self.carbs_g * f,
            fat_g: self.fat_g * f,
            fiber_g: self.fiber_g * f,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NutritionGoals {
    pub id: String,
    pub user_id: String,
    pub bmr: f64,
    pub tdee: f64,
    pub calorie_target: f64,
    pub protein_target_g: f64,
    pub carbs_target_g: f64,
    pub fat_target_g: f64,
    pub fiber_target_g: f64,
    pub daily_deficit_kcal: f64,
    pub estimated_weekly_loss_kg: f64,
    pub custom_override: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MealBreakdown {
    pub breakfast_kcal: f64,
    pub lunch_kcal: f64,
    pub evening_snack_kcal: f64,
    pub dinner_kcal: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DailyNutritionSummary {
    pub date: String,
    pub target_calories: f64,
    pub consumed: MacroNutrients,
    pub remaining_calories: f64,
    pub activity_expenditure_kcal: f64,
    pub meals: MealBreakdown,
    pub total_cost_inr: f64,
}
