use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::ai::error::AIError;
use crate::ai::key_manager::ApiKeyManager;
use crate::ai::key_storage::KeySlot;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailoverCompletion {
    pub text: String,
    pub model: String,
    pub slot_used: KeySlot,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
}

#[derive(Serialize)]
struct GroqChatRequest<'a> {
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
struct GroqChatResponse {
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

#[derive(Deserialize)]
struct GroqErrorEnvelope {
    error: Option<GroqErrorDetail>,
}

#[derive(Deserialize)]
struct GroqErrorDetail {
    message: Option<String>,
    #[serde(rename = "type")]
    _err_type: Option<String>,
    code: Option<String>,
}

pub struct FailoverManager {
    key_manager: Arc<ApiKeyManager>,
    endpoint_url: String,
}

impl FailoverManager {
    pub const DEFAULT_GROQ_URL: &'static str = "https://api.groq.com/openai/v1/chat/completions";

    pub fn new(key_manager: Arc<ApiKeyManager>) -> Self {
        Self {
            key_manager,
            endpoint_url: Self::DEFAULT_GROQ_URL.to_string(),
        }
    }

    pub fn with_endpoint(key_manager: Arc<ApiKeyManager>, endpoint_url: String) -> Self {
        Self {
            key_manager,
            endpoint_url,
        }
    }

    pub fn key_manager(&self) -> &Arc<ApiKeyManager> {
        &self.key_manager
    }

    pub async fn execute_chat(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        json_mode: bool,
    ) -> Result<FailoverCompletion, AIError> {
        let now_ms = chrono::Utc::now().timestamp_millis();
        let candidates = self.key_manager.select_candidate_slots(now_ms)?;
        let cfg = self.key_manager.config_snapshot()?;
        self.execute_on_slots(&candidates, &cfg.model, cfg.timeout_secs, system_prompt, user_prompt, json_mode)
            .await
    }

    pub async fn test_single_slot(&self, slot: KeySlot) -> Result<FailoverCompletion, AIError> {
        let cfg = self.key_manager.config_snapshot()?;
        self.execute_on_slots(
            &[slot],
            &cfg.model,
            cfg.timeout_secs,
            "You are a connectivity test assistant. Reply with OK.",
            "Reply with OK.",
            false,
        )
        .await
    }

    async fn execute_on_slots(
        &self,
        slots: &[KeySlot],
        model: &str,
        timeout_secs: u64,
        system_prompt: &str,
        user_prompt: &str,
        json_mode: bool,
    ) -> Result<FailoverCompletion, AIError> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_secs.clamp(1, 90)))
            .build()
            .map_err(|e| AIError::Network {
                message: e.to_string(),
            })?;

        let payload = GroqChatRequest {
            model,
            messages: vec![
                GroqMessage {
                    role: "system",
                    content: system_prompt,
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

        let mut errors_summary: Vec<String> = Vec::new();

        for &slot in slots {
            let Some(secret) = self.key_manager.get_key_secret(slot)? else {
                continue;
            };

            let send_res = client
                .post(&self.endpoint_url)
                .bearer_auth(&secret)
                .json(&payload)
                .send()
                .await;

            match send_res {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    let retry_after = parse_retry_after(resp.headers());
                    let body = resp.text().await.unwrap_or_default();

                    if (200..300).contains(&status) {
                        let parsed: GroqChatResponse =
                            serde_json::from_str(&body).map_err(|e| AIError::InvalidResponse {
                                message: format!("invalid Groq JSON response: {}", e),
                            })?;
                        let text = parsed
                            .choices
                            .into_iter()
                            .filter_map(|c| c.message)
                            .filter_map(|m| m.content)
                            .collect::<Vec<_>>()
                            .join("\n");
                        if text.trim().is_empty() {
                            return Err(AIError::InvalidResponse {
                                message: "Groq returned empty completion text".to_string(),
                            });
                        }
                        let usage = parsed.usage.unwrap_or(GroqUsage {
                            prompt_tokens: 0,
                            completion_tokens: 0,
                            total_tokens: 0,
                        });
                        self.key_manager.record_success(
                            slot,
                            usage.prompt_tokens,
                            usage.completion_tokens,
                        )?;
                        return Ok(FailoverCompletion {
                            text,
                            model: model.to_string(),
                            slot_used: slot,
                            prompt_tokens: usage.prompt_tokens,
                            completion_tokens: usage.completion_tokens,
                            total_tokens: usage.total_tokens,
                        });
                    }

                    let classified = classify_http_error(status, retry_after, &body);
                    let err_now_ms = chrono::Utc::now().timestamp_millis();

                    if !classified.should_rotate() {
                        // HTTP 400 malformed request: return immediately without rotating keys.
                        return Err(classified);
                    }

                    self.key_manager
                        .record_failure(slot, &classified, err_now_ms)?;
                    errors_summary.push(format!("{}: {}", slot.label(), classified.failure_category().label()));
                }
                Err(req_err) => {
                    let classified = if req_err.is_timeout() {
                        AIError::Timeout {
                            message: req_err.to_string(),
                        }
                    } else {
                        AIError::Network {
                            message: req_err.to_string(),
                        }
                    };
                    let err_now_ms = chrono::Utc::now().timestamp_millis();
                    self.key_manager
                        .record_failure(slot, &classified, err_now_ms)?;
                    errors_summary.push(format!("{}: {}", slot.label(), classified.failure_category().label()));
                }
            }
        }

        if errors_summary.is_empty() {
            Err(AIError::MissingCredentials)
        } else {
            Err(AIError::AllKeysUnavailable {
                summary: errors_summary.join("; "),
            })
        }
    }
}

fn classify_http_error(status: u16, retry_after_secs: Option<u64>, body: &str) -> AIError {
    let provider_msg = extract_provider_error_message(body);
    match status {
        429 => AIError::RateLimited {
            retry_after_secs,
            message: provider_msg,
        },
        401 => AIError::Unauthorized {
            message: provider_msg,
        },
        403 => AIError::Forbidden {
            message: provider_msg,
        },
        400 => AIError::BadRequest {
            message: provider_msg,
        },
        500 | 502 | 503 | 504 => AIError::ProviderServerError {
            status,
            message: provider_msg,
        },
        _ if status >= 500 => AIError::ProviderServerError {
            status,
            message: provider_msg,
        },
        _ => AIError::BadRequest {
            message: format!("HTTP {}: {}", status, provider_msg),
        },
    }
}

fn extract_provider_error_message(body: &str) -> String {
    if let Ok(env) = serde_json::from_str::<GroqErrorEnvelope>(body) {
        if let Some(err) = env.error {
            if let Some(msg) = err.message {
                let code_prefix = err
                    .code
                    .map(|c| format!("[{}] ", c))
                    .unwrap_or_default();
                return format!("{}{}", code_prefix, msg);
            }
        }
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        "empty error body".to_string()
    } else {
        trimmed.chars().take(160).collect()
    }
}

fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    if let Some(val) = headers.get(reqwest::header::RETRY_AFTER) {
        if let Ok(s) = val.to_str() {
            if let Ok(secs) = s.trim().parse::<u64>() {
                return Some(secs);
            }
        }
    }
    if let Some(val) = headers.get("x-ratelimit-reset-requests") {
        if let Ok(s) = val.to_str() {
            if let Some(secs) = parse_duration_hint_secs(s) {
                return Some(secs);
            }
        }
    }
    None
}

fn parse_duration_hint_secs(s: &str) -> Option<u64> {
    let trimmed = s.trim().to_lowercase();
    if let Some(num) = trimmed.strip_suffix("ms") {
        return num.trim().parse::<f64>().ok().map(|v| (v / 1000.0).ceil() as u64);
    }
    if let Some(num) = trimmed.strip_suffix('s') {
        return num.trim().parse::<f64>().ok().map(|v| v.ceil() as u64);
    }
    trimmed.parse::<u64>().ok()
}
