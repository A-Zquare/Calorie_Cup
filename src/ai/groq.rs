use std::sync::Arc;

use async_trait::async_trait;

use crate::ai::error::AIError;
use crate::ai::failover::{FailoverCompletion, FailoverManager};
use crate::ai::key_manager::ApiKeyManager;
use crate::ai::key_storage::KeySlot;
use crate::ai::prompts::{
    COACH_SYSTEM_PROMPT, FOOD_ANALYSIS_SYSTEM_PROMPT, MEAL_PLANNER_SYSTEM_PROMPT,
};
use crate::ai::provider::AIProvider;

pub struct GroqProvider {
    failover: FailoverManager,
}

impl GroqProvider {
    pub fn new(key_manager: Arc<ApiKeyManager>) -> Self {
        Self {
            failover: FailoverManager::new(key_manager),
        }
    }

    pub fn with_endpoint(key_manager: Arc<ApiKeyManager>, endpoint_url: String) -> Self {
        Self {
            failover: FailoverManager::with_endpoint(key_manager, endpoint_url),
        }
    }

    pub fn key_manager(&self) -> &Arc<ApiKeyManager> {
        self.failover.key_manager()
    }

    pub async fn chat_with_context(
        &self,
        context: &str,
        message: &str,
    ) -> Result<FailoverCompletion, AIError> {
        let prompt = format!("USER CONTEXT:\n{}\n\nUSER QUESTION:\n{}", context, message);
        self.failover
            .execute_chat(COACH_SYSTEM_PROMPT, &prompt, false)
            .await
    }

    pub async fn analyze_food_with_context(
        &self,
        description: &str,
        context: &str,
    ) -> Result<FailoverCompletion, AIError> {
        let prompt = format!("USER CONTEXT:\n{}\n\nFOOD DESCRIPTION:\n{}", context, description);
        self.failover
            .execute_chat(FOOD_ANALYSIS_SYSTEM_PROMPT, &prompt, true)
            .await
    }

    pub async fn generate_meal_plan_detailed(
        &self,
        context: &str,
    ) -> Result<FailoverCompletion, AIError> {
        self.failover
            .execute_chat(MEAL_PLANNER_SYSTEM_PROMPT, context, true)
            .await
    }

    pub async fn test_connection(&self, slot: Option<KeySlot>) -> Result<FailoverCompletion, AIError> {
        match slot {
            Some(s) => self.failover.test_single_slot(s).await,
            None => {
                self.failover
                    .execute_chat(
                        "You are a connectivity test assistant. Reply with OK.",
                        "Reply with OK.",
                        false,
                    )
                    .await
            }
        }
    }
}

#[async_trait]
impl AIProvider for GroqProvider {
    fn provider_name(&self) -> &str {
        "groq"
    }

    async fn chat(&self, message: &str) -> Result<String, AIError> {
        let completion = self
            .failover
            .execute_chat(COACH_SYSTEM_PROMPT, message, false)
            .await?;
        Ok(completion.text)
    }

    async fn analyze_food(&self, description: &str) -> Result<String, AIError> {
        let completion = self
            .failover
            .execute_chat(FOOD_ANALYSIS_SYSTEM_PROMPT, description, true)
            .await?;
        Ok(completion.text)
    }

    async fn generate_meal_plan(&self, context: &str) -> Result<String, AIError> {
        let completion = self
            .failover
            .execute_chat(MEAL_PLANNER_SYSTEM_PROMPT, context, true)
            .await?;
        Ok(completion.text)
    }
}
