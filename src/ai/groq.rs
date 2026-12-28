use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::ai::prompts::{
    COACH_SYSTEM_PROMPT, FOOD_ANALYSIS_SYSTEM_PROMPT, MEAL_PLANNER_SYSTEM_PROMPT,
};
use crate::ai::provider::{execute_with_retry, AiProvider, AiProviderResponse, TokenUsage};

pub struct GroqProvider {
    client: reqwest::Client,
    api_key: String,
    model: String,
    max_retries: u8,
}

#[derive(Serialize)]
struct GroqRequest<'a> {
    model: &'a str,
    messages: Vec<GroqMessage<'a>>,
    temperature: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<GroqResponseFormat<'a>>,
}

#[derive(Serialize)]
struct GroqMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Serialize)]
struct GroqResponseFormat<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
}

#[derive(Deserialize)]
struct GroqResponse {
    #[serde(default)]
    choices: Vec<GroqChoice>,
    usage: Option<GroqUsage>,
}

#[derive(Deserialize)]
struct GroqChoice {
    message: Option<GroqChoiceMessage>,
}

#[derive(Deserialize)]
struct GroqChoiceMessage {
    content: Option<String>,
}

#[derive(Deserialize)]
struct GroqUsage {
    #[serde(default)]
    prompt_tokens: u64,
    #[serde(default)]
    completion_tokens: u64,
    #[serde(default)]
    total_tokens: u64,
}

impl GroqProvider {
    pub fn new(
        api_key: String,
        model: String,
        timeout_secs: u64,
        max_retries: u8,
    ) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_secs.clamp(5, 90)))
            .build()
            .context("failed to build Groq HTTP client")?;
        Ok(Self {
            client,
            api_key,
            model,
            max_retries,
        })
    }

    async fn call_chat(
        &self,
        system: &str,
        user_prompt: &str,
        json_mode: bool,
    ) -> Result<AiProviderResponse> {
        let url = "https://api.groq.com/openai/v1/chat/completions";
        let payload = GroqRequest {
            model: &self.model,
            messages: vec![
                GroqMessage {
                    role: "system",
                    content: system,
                },
                GroqMessage {
                    role: "user",
                    content: user_prompt,
                },
            ],
            temperature: if json_mode { 0.2 } else { 0.5 },
            response_format: if json_mode {
                Some(GroqResponseFormat { kind: "json_object" })
            } else {
                None
            },
        };

        let resp = execute_with_retry(self.max_retries, || {
            self.client
                .post(url)
                .bearer_auth(&self.api_key)
                .json(&payload)
                .send()
        })
        .await?;

        let status = resp.status();
        let body = resp.text().await.context("failed to read Groq response")?;
        if !status.is_success() {
            return Err(anyhow!("Groq API error ({}): {}", status, body));
        }

        let parsed: GroqResponse =
            serde_json::from_str(&body).context("failed to deserialize Groq response")?;

        let text = parsed
            .choices
            .into_iter()
            .filter_map(|c| c.message)
            .filter_map(|m| m.content)
            .collect::<Vec<_>>()
            .join("\n");

        if text.trim().is_empty() {
            return Err(anyhow!("Groq returned an empty response"));
        }

        let usage = parsed
            .usage
            .map(|u| TokenUsage {
                prompt_tokens: u.prompt_tokens,
                completion_tokens: u.completion_tokens,
                total_tokens: u.total_tokens,
            })
            .unwrap_or_default();

        Ok(AiProviderResponse {
            text,
            provider_name: "groq".to_string(),
            model: self.model.clone(),
            usage,
        })
    }
}

#[async_trait]
impl AiProvider for GroqProvider {
    fn name(&self) -> &str {
        "groq"
    }

    async fn analyze_food(&self, input: &str, context: &str) -> Result<AiProviderResponse> {
        let prompt = format!("USER CONTEXT:\n{}\n\nFOOD DESCRIPTION:\n{}", context, input);
        self.call_chat(FOOD_ANALYSIS_SYSTEM_PROMPT, &prompt, true)
            .await
    }

    async fn generate_meal_plan(&self, context: &str) -> Result<AiProviderResponse> {
        self.call_chat(MEAL_PLANNER_SYSTEM_PROMPT, context, true)
            .await
    }

    async fn chat(&self, context: &str, message: &str) -> Result<AiProviderResponse> {
        let prompt = format!("USER CONTEXT:\n{}\n\nUSER QUESTION:\n{}", context, message);
        self.call_chat(COACH_SYSTEM_PROMPT, &prompt, false).await
    }
}
