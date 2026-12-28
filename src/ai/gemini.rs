use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::ai::prompts::{
    COACH_SYSTEM_PROMPT, FOOD_ANALYSIS_SYSTEM_PROMPT, MEAL_PLANNER_SYSTEM_PROMPT,
};
use crate::ai::provider::{execute_with_retry, AiProvider, AiProviderResponse, TokenUsage};

pub struct GeminiProvider {
    client: reqwest::Client,
    api_key: String,
    model: String,
    max_retries: u8,
}

#[derive(Serialize)]
struct GeminiRequest<'a> {
    #[serde(rename = "systemInstruction")]
    system_instruction: GeminiContent<'a>,
    contents: Vec<GeminiContent<'a>>,
    #[serde(rename = "generationConfig")]
    generation_config: GeminiGenerationConfig<'a>,
}

#[derive(Serialize)]
struct GeminiContent<'a> {
    parts: Vec<GeminiPart<'a>>,
}

#[derive(Serialize)]
struct GeminiPart<'a> {
    text: &'a str,
}

#[derive(Serialize)]
struct GeminiGenerationConfig<'a> {
    temperature: f32,
    #[serde(skip_serializing_if = "Option::is_none", rename = "responseMimeType")]
    response_mime_type: Option<&'a str>,
}

#[derive(Deserialize)]
struct GeminiResponse {
    #[serde(default)]
    candidates: Vec<GeminiCandidate>,
    #[serde(rename = "usageMetadata")]
    usage_metadata: Option<GeminiUsageMetadata>,
    error: Option<GeminiError>,
}

#[derive(Deserialize)]
struct GeminiCandidate {
    content: Option<GeminiCandidateContent>,
}

#[derive(Deserialize)]
struct GeminiCandidateContent {
    #[serde(default)]
    parts: Vec<GeminiResponsePart>,
}

#[derive(Deserialize)]
struct GeminiResponsePart {
    text: Option<String>,
}

#[derive(Deserialize)]
struct GeminiUsageMetadata {
    #[serde(default, rename = "promptTokenCount")]
    prompt_token_count: u64,
    #[serde(default, rename = "candidatesTokenCount")]
    candidates_token_count: u64,
    #[serde(default, rename = "totalTokenCount")]
    total_token_count: u64,
}

#[derive(Deserialize)]
struct GeminiError {
    message: Option<String>,
}

impl GeminiProvider {
    pub fn new(
        api_key: String,
        model: String,
        timeout_secs: u64,
        max_retries: u8,
    ) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_secs.clamp(5, 90)))
            .build()
            .context("failed to build Gemini HTTP client")?;
        Ok(Self {
            client,
            api_key,
            model,
            max_retries,
        })
    }

    async fn call_generate(
        &self,
        system: &str,
        user_prompt: &str,
        json_mode: bool,
    ) -> Result<AiProviderResponse> {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
            self.model, self.api_key
        );

        let payload = GeminiRequest {
            system_instruction: GeminiContent {
                parts: vec![GeminiPart { text: system }],
            },
            contents: vec![GeminiContent {
                parts: vec![GeminiPart { text: user_prompt }],
            }],
            generation_config: GeminiGenerationConfig {
                temperature: if json_mode { 0.2 } else { 0.5 },
                response_mime_type: if json_mode {
                    Some("application/json")
                } else {
                    None
                },
            },
        };

        let resp = execute_with_retry(self.max_retries, || {
            self.client.post(&url).json(&payload).send()
        })
        .await?;

        let status = resp.status();
        let body = resp.text().await.context("failed to read Gemini response")?;
        if !status.is_success() {
            return Err(anyhow!("Gemini API error ({}): {}", status, body));
        }

        let parsed: GeminiResponse =
            serde_json::from_str(&body).context("failed to deserialize Gemini response")?;
        if let Some(err) = parsed.error {
            return Err(anyhow!(
                "Gemini API error: {}",
                err.message.unwrap_or_else(|| "unknown error".to_string())
            ));
        }

        let text = parsed
            .candidates
            .into_iter()
            .filter_map(|c| c.content)
            .flat_map(|c| c.parts)
            .filter_map(|p| p.text)
            .collect::<Vec<_>>()
            .join("\n");

        if text.trim().is_empty() {
            return Err(anyhow!("Gemini returned an empty response"));
        }

        let usage = parsed
            .usage_metadata
            .map(|u| TokenUsage {
                prompt_tokens: u.prompt_token_count,
                completion_tokens: u.candidates_token_count,
                total_tokens: u.total_token_count,
            })
            .unwrap_or_default();

        Ok(AiProviderResponse {
            text,
            provider_name: "gemini".to_string(),
            model: self.model.clone(),
            usage,
        })
    }
}

#[async_trait]
impl AiProvider for GeminiProvider {
    fn name(&self) -> &str {
        "gemini"
    }

    async fn analyze_food(&self, input: &str, context: &str) -> Result<AiProviderResponse> {
        let prompt = format!("USER CONTEXT:\n{}\n\nFOOD DESCRIPTION:\n{}", context, input);
        self.call_generate(FOOD_ANALYSIS_SYSTEM_PROMPT, &prompt, true)
            .await
    }

    async fn generate_meal_plan(&self, context: &str) -> Result<AiProviderResponse> {
        self.call_generate(MEAL_PLANNER_SYSTEM_PROMPT, context, true)
            .await
    }

    async fn chat(&self, context: &str, message: &str) -> Result<AiProviderResponse> {
        let prompt = format!("USER CONTEXT:\n{}\n\nUSER QUESTION:\n{}", context, message);
        self.call_generate(COACH_SYSTEM_PROMPT, &prompt, false)
            .await
    }
}
