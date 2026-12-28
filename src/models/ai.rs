use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiChatRole {
    User,
    Assistant,
    System,
}

impl AiChatRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
            Self::System => "system",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "assistant" | "model" => Self::Assistant,
            "system" => Self::System,
            _ => Self::User,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiConversationMessage {
    pub id: String,
    pub user_id: String,
    pub role: AiChatRole,
    pub content: String,
    pub provider: Option<String>,
    pub tokens_used: Option<u64>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HabitProfile {
    pub id: String,
    pub user_id: String,
    pub skips_breakfast_rate: f64,
    pub avg_breakfast_time: Option<String>,
    pub avg_lunch_time: Option<String>,
    pub avg_dinner_time: Option<String>,
    pub top_foods: Vec<String>,
    pub protein_consistency_pct: f64,
    pub walking_consistency_pct: f64,
    pub summary_text: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BudgetMealOption {
    pub title: String,
    pub items: Vec<BudgetMealItem>,
    pub total_cost_inr: f64,
    pub total_calories: f64,
    pub total_protein_g: f64,
    pub total_carbs_g: f64,
    pub total_fat_g: f64,
    pub total_fiber_g: f64,
    pub requires_cooking: bool,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BudgetMealItem {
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
