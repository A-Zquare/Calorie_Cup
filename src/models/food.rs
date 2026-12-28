use serde::{Deserialize, Serialize};

use super::nutrition::MealType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoodSource {
    Seed,
    Custom,
    AiConfirmed,
}

impl FoodSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Seed => "seed",
            Self::Custom => "custom",
            Self::AiConfirmed => "ai_confirmed",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "seed" => Self::Seed,
            "ai_confirmed" => Self::AiConfirmed,
            _ => Self::Custom,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoodItem {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub category: String,
    pub serving_unit: String,
    pub serving_grams: f64,
    pub calories: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub estimated_price_inr: f64,
    pub is_indian_staple: bool,
    pub requires_cooking: bool,
    pub is_vegetarian: bool,
    pub source: FoodSource,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MealLog {
    pub id: String,
    pub user_id: String,
    pub date: String,
    pub meal_type: MealType,
    pub raw_input: Option<String>,
    pub total_calories: f64,
    pub total_protein_g: f64,
    pub total_carbs_g: f64,
    pub total_fat_g: f64,
    pub total_fiber_g: f64,
    pub total_cost_inr: f64,
    pub logged_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MealFoodItem {
    pub id: String,
    pub meal_log_id: String,
    pub food_item_id: Option<String>,
    pub name: String,
    pub quantity: f64,
    pub unit: String,
    pub calories: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub cost_inr: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MealWithItems {
    pub meal: MealLog,
    pub items: Vec<MealFoodItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfidenceLevel {
    High,
    Medium,
    Low,
}

impl ConfidenceLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "high" => Self::High,
            "low" => Self::Low,
            _ => Self::Medium,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiFoodItemEstimate {
    pub name: String,
    pub quantity: f64,
    pub unit: String,
    pub calories: f64,
    pub protein: f64,
    pub carbohydrates: f64,
    pub fat: f64,
    #[serde(default)]
    pub fiber: f64,
    #[serde(default)]
    pub estimated_cost_inr: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiFoodEstimateResponse {
    pub meal_type: String,
    pub foods: Vec<AiFoodItemEstimate>,
    pub total_calories: f64,
    pub confidence: String,
    #[serde(default)]
    pub clarification_questions: Vec<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingFoodEstimate {
    pub id: String,
    pub user_id: String,
    pub raw_input: String,
    pub provider: String,
    pub response: AiFoodEstimateResponse,
    pub confirmed: bool,
    pub created_at: String,
}
