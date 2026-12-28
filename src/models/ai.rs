use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiProviderKind {
    Gemini,
    Groq,
    CustomProxy,
}

impl AiProviderKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Gemini => "gemini",
            Self::Groq => "groq",
            Self::CustomProxy => "custom_proxy",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "groq" => Self::Groq,
            "custom_proxy" | "proxy" => Self::CustomProxy,
            _ => Self::Gemini,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Gemini => "Google Gemini",
            Self::Groq => "Groq",
            Self::CustomProxy => "Serverless Proxy (Recommended for Release)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiSettings {
    pub provider: AiProviderKind,
    pub gemini_api_key: String,
    pub gemini_model: String,
    pub groq_api_key: String,
    pub groq_model: String,
    pub proxy_url: String,
    pub proxy_token: String,
    pub timeout_secs: u64,
    pub max_retries: u8,
    pub total_prompt_tokens: u64,
    pub total_completion_tokens: u64,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: AiProviderKind::Gemini,
            gemini_api_key: String::new(),
            gemini_model: "gemini-2.5-flash".to_string(),
            groq_api_key: String::new(),
            groq_model: "llama-3.3-70b-versatile".to_string(),
            proxy_url: String::new(),
            proxy_token: String::new(),
            timeout_secs: 25,
            max_retries: 2,
            total_prompt_tokens: 0,
            total_completion_tokens: 0,
        }
    }
}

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
