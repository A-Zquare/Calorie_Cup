use std::time::Duration;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::ai::gemini::GeminiProvider;
use crate::ai::groq::GroqProvider;
use crate::ai::proxy::ProxyProvider;
use crate::models::{AiProviderKind, AiSettings};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiProviderResponse {
    pub text: String,
    pub provider_name: String,
    pub model: String,
    pub usage: TokenUsage,
}

#[async_trait]
pub trait AiProvider: Send + Sync {
    fn name(&self) -> &str;

    async fn analyze_food(&self, input: &str, context: &str) -> Result<AiProviderResponse>;

    async fn generate_meal_plan(&self, context: &str) -> Result<AiProviderResponse>;

    async fn chat(&self, context: &str, message: &str) -> Result<AiProviderResponse>;
}

pub fn build_provider(settings: &AiSettings) -> Result<Box<dyn AiProvider>> {
    match settings.provider {
        AiProviderKind::Gemini => {
            if settings.gemini_api_key.trim().is_empty() {
                return Err(anyhow!(
                    "Gemini API key is not configured. Open AI Settings to add your key or configure a serverless proxy."
                ));
            }
            Ok(Box::new(GeminiProvider::new(
                settings.gemini_api_key.clone(),
                settings.gemini_model.clone(),
                settings.timeout_secs,
                settings.max_retries,
            )?))
        }
        AiProviderKind::Groq => {
            if settings.groq_api_key.trim().is_empty() {
                return Err(anyhow!(
                    "Groq API key is not configured. Open AI Settings to add your key or configure a serverless proxy."
                ));
            }
            Ok(Box::new(GroqProvider::new(
                settings.groq_api_key.clone(),
                settings.groq_model.clone(),
                settings.timeout_secs,
                settings.max_retries,
            )?))
        }
        AiProviderKind::CustomProxy => {
            if settings.proxy_url.trim().is_empty() {
                return Err(anyhow!(
                    "Proxy URL is not configured. Open AI Settings to enter your HTTPS proxy URL."
                ));
            }
            Ok(Box::new(ProxyProvider::new(
                settings.proxy_url.clone(),
                settings.proxy_token.clone(),
                settings.timeout_secs,
                settings.max_retries,
            )?))
        }
    }
}

pub async fn execute_with_retry<F, Fut>(max_retries: u8, mut op: F) -> Result<reqwest::Response>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<reqwest::Response, reqwest::Error>>,
{
    let mut attempt: u8 = 0;
    loop {
        match op().await {
            Ok(resp) => {
                let status = resp.status();
                if (status.as_u16() == 429 || status.is_server_error()) && attempt < max_retries {
                    attempt += 1;
                    let backoff_ms = 600u64 * (1u64 << attempt.min(4));
                    tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
                    continue;
                }
                return Ok(resp);
            }
            Err(err) => {
                if attempt < max_retries && (err.is_timeout() || err.is_connect()) {
                    attempt += 1;
                    let backoff_ms = 600u64 * (1u64 << attempt.min(4));
                    tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
                    continue;
                }
                return Err(anyhow!("network error calling AI provider: {}", err));
            }
        }
    }
}

/// Strips optional markdown ```json ... ``` fences so Serde can parse structured responses.
pub fn extract_json_payload(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(after_start) = trimmed.strip_prefix("```json") {
        if let Some(end_idx) = after_start.rfind("```") {
            return after_start[..end_idx].trim();
        }
    }
    if let Some(after_start) = trimmed.strip_prefix("```") {
        if let Some(end_idx) = after_start.rfind("```") {
            return after_start[..end_idx].trim();
        }
    }
    if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if end > start {
            return trimmed[start..=end].trim();
        }
    }
    trimmed
}
