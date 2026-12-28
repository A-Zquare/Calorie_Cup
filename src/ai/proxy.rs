use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::ai::prompts::{
    COACH_SYSTEM_PROMPT, FOOD_ANALYSIS_SYSTEM_PROMPT, MEAL_PLANNER_SYSTEM_PROMPT,
};
use crate::ai::provider::{execute_with_retry, AiProvider, AiProviderResponse, TokenUsage};

/// Serverless HTTPS proxy provider recommended for public APK distribution so
/// production API keys are never embedded inside the mobile binary.
pub struct ProxyProvider {
    client: reqwest::Client,
    proxy_url: String,
    proxy_token: String,
    max_retries: u8,
}

#[derive(Serialize)]
struct ProxyRequest<'a> {
    task: &'a str,
    system: &'a str,
    prompt: &'a str,
    json_mode: bool,
}

#[derive(Deserialize)]
struct ProxyResponse {
    text: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    usage: TokenUsage,
}

impl ProxyProvider {
    pub fn new(
        proxy_url: String,
        proxy_token: String,
        timeout_secs: u64,
        max_retries: u8,
    ) -> Result<Self> {
        if !proxy_url.starts_with("https://") && !proxy_url.starts_with("http://localhost") {
            return Err(anyhow!(
                "Proxy URL must use HTTPS (or http://localhost for local testing)"
            ));
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_secs.clamp(5, 90)))
            .build()
            .context("failed to build proxy HTTP client")?;
        Ok(Self {
            client,
            proxy_url,
            proxy_token,
            max_retries,
        })
    }

    async fn call_proxy(
        &self,
        task: &str,
        system: &str,
        prompt: &str,
        json_mode: bool,
    ) -> Result<AiProviderResponse> {
        let payload = ProxyRequest {
            task,
            system,
            prompt,
            json_mode,
        };

        let resp = execute_with_retry(self.max_retries, || {
            let mut req = self.client.post(&self.proxy_url).json(&payload);
            if !self.proxy_token.trim().is_empty() {
                req = req.bearer_auth(&self.proxy_token);
            }
            req.send()
        })
        .await?;

        let status = resp.status();
        let body = resp.text().await.context("failed to read proxy response")?;
        if !status.is_success() {
            return Err(anyhow!("Proxy error ({}): {}", status, body));
        }
        let parsed: ProxyResponse =
            serde_json::from_str(&body).context("invalid JSON from proxy server")?;
        if parsed.text.trim().is_empty() {
            return Err(anyhow!("Proxy returned empty text"));
        }

        Ok(AiProviderResponse {
            text: parsed.text,
            provider_name: "custom_proxy".to_string(),
            model: if parsed.model.is_empty() {
                "proxy-default".to_string()
            } else {
                parsed.model
            },
            usage: parsed.usage,
        })
    }
}

#[async_trait]
impl AiProvider for ProxyProvider {
    fn name(&self) -> &str {
        "custom_proxy"
    }

    async fn analyze_food(&self, input: &str, context: &str) -> Result<AiProviderResponse> {
        let prompt = format!("USER CONTEXT:\n{}\n\nFOOD DESCRIPTION:\n{}", context, input);
        self.call_proxy("analyze_food", FOOD_ANALYSIS_SYSTEM_PROMPT, &prompt, true)
            .await
    }

    async fn generate_meal_plan(&self, context: &str) -> Result<AiProviderResponse> {
        self.call_proxy("meal_plan", MEAL_PLANNER_SYSTEM_PROMPT, context, true)
            .await
    }

    async fn chat(&self, context: &str, message: &str) -> Result<AiProviderResponse> {
        let prompt = format!("USER CONTEXT:\n{}\n\nUSER QUESTION:\n{}", context, message);
        self.call_proxy("chat", COACH_SYSTEM_PROMPT, &prompt, false)
            .await
    }
}
