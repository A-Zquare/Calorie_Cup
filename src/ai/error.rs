use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureCategory {
    None,
    RateLimit,
    AuthInvalid,
    Forbidden,
    ServerError,
    Timeout,
    Network,
    BadRequest,
}

impl FailureCategory {
    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "None",
            Self::RateLimit => "Rate Limited (429)",
            Self::AuthInvalid => "Invalid Key (401)",
            Self::Forbidden => "Access Denied (403)",
            Self::ServerError => "Server Error (5xx)",
            Self::Timeout => "Timeout",
            Self::Network => "Network Error",
            Self::BadRequest => "Bad Request (400)",
        }
    }
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum AIError {
    #[error("No Groq API keys are configured. Add up to 3 keys in AI Settings.")]
    MissingCredentials,

    #[error("All configured Groq API keys are currently unavailable: {summary}")]
    AllKeysUnavailable { summary: String },

    #[error("Groq rate limit exceeded (HTTP 429): {message}")]
    RateLimited {
        retry_after_secs: Option<u64>,
        message: String,
    },

    #[error("Groq API key rejected (HTTP 401): {message}")]
    Unauthorized { message: String },

    #[error("Groq API access denied (HTTP 403): {message}")]
    Forbidden { message: String },

    #[error("Invalid request to Groq API (HTTP 400): {message}")]
    BadRequest { message: String },

    #[error("Groq service temporarily unavailable (HTTP {status}): {message}")]
    ProviderServerError { status: u16, message: String },

    #[error("Groq request timed out: {message}")]
    Timeout { message: String },

    #[error("Network connection error: {message}")]
    Network { message: String },

    #[error("Invalid AI response format: {message}")]
    InvalidResponse { message: String },

    #[error("Credential storage error: {message}")]
    Storage { message: String },
}

impl AIError {
    pub fn should_rotate(&self) -> bool {
        matches!(
            self,
            Self::RateLimited { .. }
                | Self::Unauthorized { .. }
                | Self::Forbidden { .. }
                | Self::ProviderServerError { .. }
                | Self::Timeout { .. }
                | Self::Network { .. }
        )
    }

    pub fn failure_category(&self) -> FailureCategory {
        match self {
            Self::RateLimited { .. } => FailureCategory::RateLimit,
            Self::Unauthorized { .. } => FailureCategory::AuthInvalid,
            Self::Forbidden { .. } => FailureCategory::Forbidden,
            Self::ProviderServerError { .. } => FailureCategory::ServerError,
            Self::Timeout { .. } => FailureCategory::Timeout,
            Self::Network { .. } => FailureCategory::Network,
            Self::BadRequest { .. } => FailureCategory::BadRequest,
            _ => FailureCategory::None,
        }
    }

    /// Safe message suitable for UI banners without exposing raw API keys or sensitive provider bodies.
    pub fn safe_user_message(&self) -> String {
        match self {
            Self::MissingCredentials => {
                "No Groq API key configured. Open Profile -> AI Settings to add up to 3 Groq keys."
                    .to_string()
            }
            Self::AllKeysUnavailable { summary } => format!(
                "AI temporarily unavailable ({}). Check key health in AI Settings or retry later.",
                summary
            ),
            Self::RateLimited {
                retry_after_secs, ..
            } => match retry_after_secs {
                Some(s) => format!("Groq rate limit hit. Cooldown {}s before next attempt.", s),
                None => "Groq rate limit hit. Please try again shortly.".to_string(),
            },
            Self::Unauthorized { .. } => {
                "Groq rejected this API key (401). Update or replace it in AI Settings."
                    .to_string()
            }
            Self::Forbidden { .. } => {
                "Groq denied access for this API key (403). Check permissions in Groq console."
                    .to_string()
            }
            Self::BadRequest { message } => {
                format!("Request could not be processed (400): {}", message)
            }
            Self::ProviderServerError { status, .. } => {
                format!("Groq service error ({}). Please retry shortly.", status)
            }
            Self::Timeout { .. } => {
                "Groq request timed out. Check your connection and retry.".to_string()
            }
            Self::Network { .. } => {
                "Network unavailable. Offline food logging still works locally.".to_string()
            }
            Self::InvalidResponse { .. } => {
                "AI returned an unexpected format. Please try again.".to_string()
            }
            Self::Storage { message } => format!("Credential keystore error: {}", message),
        }
    }
}
