use async_trait::async_trait;

use crate::ai::error::AIError;

#[async_trait]
pub trait AIProvider: Send + Sync {
    fn provider_name(&self) -> &str;

    async fn chat(&self, message: &str) -> Result<String, AIError>;

    async fn analyze_food(&self, description: &str) -> Result<String, AIError>;

    async fn generate_meal_plan(&self, context: &str) -> Result<String, AIError>;
}
