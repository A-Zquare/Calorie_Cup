use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::ai::error::{AIError, FailureCategory};
use crate::ai::key_storage::{KeySlot, KeyStorage};
use crate::database::repositories::ai_repo::AiRepository;
use crate::database::Database;
use crate::utils::now_iso;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyValidityStatus {
    Unchecked,
    Valid,
    Invalid,
    Unavailable,
    RateLimited,
}

impl KeyValidityStatus {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Unchecked => "Not tested",
            Self::Valid => "Healthy",
            Self::Invalid => "Invalid (401)",
            Self::Unavailable => "Unavailable (403)",
            Self::RateLimited => "Rate Limited",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RotationStrategy {
    PrimaryFirst,
    RoundRobin,
}

impl RotationStrategy {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PrimaryFirst => "primary_first",
            Self::RoundRobin => "round_robin",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "round_robin" => Self::RoundRobin,
            _ => Self::PrimaryFirst,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::PrimaryFirst => "Primary-first (Key 1 → Key 2 → Key 3)",
            Self::RoundRobin => "Round-robin across healthy keys",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyHealthMetadata {
    pub slot: KeySlot,
    pub configured: bool,
    pub enabled: bool,
    /// Masked representation (e.g. `gsk_••••8a2f`). Never contains the full key.
    pub masked_preview: String,
    pub validity: KeyValidityStatus,
    pub last_success_at: Option<String>,
    pub last_failure_at: Option<String>,
    pub failure_category: FailureCategory,
    pub cooldown_until_epoch_ms: Option<i64>,
    pub request_count: u64,
}

impl KeyHealthMetadata {
    pub fn empty(slot: KeySlot) -> Self {
        Self {
            slot,
            configured: false,
            enabled: true,
            masked_preview: String::new(),
            validity: KeyValidityStatus::Unchecked,
            last_success_at: None,
            last_failure_at: None,
            failure_category: FailureCategory::None,
            cooldown_until_epoch_ms: None,
            request_count: 0,
        }
    }
}

/// Non-secret Groq BYOK configuration and per-key health metadata stored in SQLite.
/// Raw API keys are NEVER stored in this struct.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroqByokConfig {
    pub provider: String,
    pub model: String,
    pub auto_failover: bool,
    pub rotation_strategy: RotationStrategy,
    pub timeout_secs: u64,
    pub active_slot: Option<KeySlot>,
    pub round_robin_cursor: usize,
    pub keys: [KeyHealthMetadata; 3],
    pub total_prompt_tokens: u64,
    pub total_completion_tokens: u64,
}

impl Default for GroqByokConfig {
    fn default() -> Self {
        Self {
            provider: "groq".to_string(),
            model: "llama-3.3-70b-versatile".to_string(),
            auto_failover: true,
            rotation_strategy: RotationStrategy::PrimaryFirst,
            timeout_secs: 25,
            active_slot: None,
            round_robin_cursor: 0,
            keys: [
                KeyHealthMetadata::empty(KeySlot::Key1),
                KeyHealthMetadata::empty(KeySlot::Key2),
                KeyHealthMetadata::empty(KeySlot::Key3),
            ],
            total_prompt_tokens: 0,
            total_completion_tokens: 0,
        }
    }
}

pub struct ApiKeyManager {
    storage: Arc<dyn KeyStorage>,
    db: Option<Database>,
    state: Mutex<GroqByokConfig>,
}

impl ApiKeyManager {
    pub fn new(storage: Arc<dyn KeyStorage>, db: Option<Database>) -> Result<Self, AIError> {
        let mut cfg = if let Some(ref database) = db {
            AiRepository::new(database)
                .get_byok_config()
                .map_err(|e| AIError::Storage {
                    message: e.to_string(),
                })?
        } else {
            GroqByokConfig::default()
        };

        // Reconcile metadata against encrypted KeyStorage so UI reflects real stored keys.
        let stored_keys = storage.load_all_keys()?;
        for slot in KeySlot::all() {
            let meta = &mut cfg.keys[slot.index()];
            match stored_keys.get(&slot) {
                Some(raw) if !raw.trim().is_empty() => {
                    meta.configured = true;
                    meta.masked_preview = mask_api_key(raw);
                }
                _ => {
                    *meta = KeyHealthMetadata::empty(slot);
                }
            }
        }
        if cfg.active_slot.is_none() {
            cfg.active_slot = KeySlot::all()
                .into_iter()
                .find(|s| cfg.keys[s.index()].configured && cfg.keys[s.index()].enabled);
        }

        let manager = Self {
            storage,
            db,
            state: Mutex::new(cfg),
        };
        manager.persist_metadata_only()?;
        Ok(manager)
    }

    pub fn config_snapshot(&self) -> Result<GroqByokConfig, AIError> {
        let guard = self.state.lock().map_err(|_| AIError::Storage {
            message: "key manager mutex poisoned".to_string(),
        })?;
        Ok(guard.clone())
    }

    pub fn add_or_update_key(&self, slot: KeySlot, raw_key: &str) -> Result<KeyHealthMetadata, AIError> {
        let trimmed = raw_key.trim();
        validate_api_key_format(trimmed)?;

        let mut all = self.storage.load_all_keys()?;
        all.insert(slot, trimmed.to_string());
        self.storage.save_all_keys(&all)?;

        let updated = {
            let mut guard = self.state.lock().map_err(|_| AIError::Storage {
                message: "key manager mutex poisoned".to_string(),
            })?;
            let updated_meta = {
                let meta = &mut guard.keys[slot.index()];
                meta.configured = true;
                meta.enabled = true;
                meta.masked_preview = mask_api_key(trimmed);
                meta.validity = KeyValidityStatus::Unchecked;
                meta.failure_category = FailureCategory::None;
                meta.cooldown_until_epoch_ms = None;
                meta.clone()
            };
            if guard.active_slot.is_none() {
                guard.active_slot = Some(slot);
            }
            updated_meta
        };
        self.persist_metadata_only()?;
        Ok(updated)
    }

    pub fn remove_key(&self, slot: KeySlot) -> Result<(), AIError> {
        let mut all = self.storage.load_all_keys()?;
        all.remove(&slot);
        self.storage.save_all_keys(&all)?;

        {
            let mut guard = self.state.lock().map_err(|_| AIError::Storage {
                message: "key manager mutex poisoned".to_string(),
            })?;
            guard.keys[slot.index()] = KeyHealthMetadata::empty(slot);
            if guard.active_slot == Some(slot) {
                guard.active_slot = KeySlot::all()
                    .into_iter()
                    .find(|s| guard.keys[s.index()].configured && guard.keys[s.index()].enabled);
            }
        }
        self.persist_metadata_only()?;
        Ok(())
    }

    pub fn set_key_enabled(&self, slot: KeySlot, enabled: bool) -> Result<(), AIError> {
        {
            let mut guard = self.state.lock().map_err(|_| AIError::Storage {
                message: "key manager mutex poisoned".to_string(),
            })?;
            guard.keys[slot.index()].enabled = enabled;
        }
        self.persist_metadata_only()
    }

    pub fn update_preferences(
        &self,
        model: String,
        auto_failover: bool,
        rotation_strategy: RotationStrategy,
        timeout_secs: u64,
    ) -> Result<(), AIError> {
        let clean_model = model.trim().to_string();
        if clean_model.is_empty() {
            return Err(AIError::BadRequest {
                message: "Model name cannot be empty.".to_string(),
            });
        }
        {
            let mut guard = self.state.lock().map_err(|_| AIError::Storage {
                message: "key manager mutex poisoned".to_string(),
            })?;
            guard.model = clean_model;
            guard.auto_failover = auto_failover;
            guard.rotation_strategy = rotation_strategy;
            guard.timeout_secs = timeout_secs.clamp(1, 90);
        }
        self.persist_metadata_only()
    }

    pub fn get_key_secret(&self, slot: KeySlot) -> Result<Option<String>, AIError> {
        let all = self.storage.load_all_keys()?;
        Ok(all.get(&slot).cloned())
    }

    pub fn has_any_configured_key(&self) -> Result<bool, AIError> {
        let guard = self.state.lock().map_err(|_| AIError::Storage {
            message: "key manager mutex poisoned".to_string(),
        })?;
        Ok(guard.keys.iter().any(|k| k.configured && k.enabled))
    }

    /// Returns ordered candidate slots eligible for execution at `now_epoch_ms`,
    /// automatically recovering keys whose cooldown has expired.
    pub fn select_candidate_slots(&self, now_epoch_ms: i64) -> Result<Vec<KeySlot>, AIError> {
        let mut guard = self.state.lock().map_err(|_| AIError::Storage {
            message: "key manager mutex poisoned".to_string(),
        })?;

        let mut any_configured = false;
        let mut eligible = Vec::new();

        for idx in 0..3 {
            let meta = &mut guard.keys[idx];
            if !meta.configured || !meta.enabled {
                continue;
            }
            any_configured = true;

            if matches!(
                meta.validity,
                KeyValidityStatus::Invalid | KeyValidityStatus::Unavailable
            ) {
                continue;
            }

            if let Some(until) = meta.cooldown_until_epoch_ms {
                if now_epoch_ms < until {
                    continue;
                }
                // Cooldown elapsed: automatic recovery!
                meta.cooldown_until_epoch_ms = None;
                if meta.validity == KeyValidityStatus::RateLimited {
                    meta.validity = KeyValidityStatus::Unchecked;
                    meta.failure_category = FailureCategory::None;
                }
            }

            eligible.push(meta.slot);
        }

        if !any_configured {
            return Err(AIError::MissingCredentials);
        }

        if eligible.is_empty() {
            let reasons: Vec<String> = guard
                .keys
                .iter()
                .filter(|k| k.configured && k.enabled)
                .map(|k| format!("{}: {}", k.slot.label(), k.validity.label()))
                .collect();
            return Err(AIError::AllKeysUnavailable {
                summary: reasons.join(", "),
            });
        }

        if guard.rotation_strategy == RotationStrategy::RoundRobin && eligible.len() > 1 {
            let shift = guard.round_robin_cursor % eligible.len();
            eligible.rotate_left(shift);
            guard.round_robin_cursor = (guard.round_robin_cursor + 1) % eligible.len();
        }

        if !guard.auto_failover {
            eligible.truncate(1);
        }

        drop(guard);
        let _ = self.persist_metadata_only();
        Ok(eligible)
    }

    pub fn record_success(
        &self,
        slot: KeySlot,
        prompt_tokens: u64,
        completion_tokens: u64,
    ) -> Result<(), AIError> {
        {
            let mut guard = self.state.lock().map_err(|_| AIError::Storage {
                message: "key manager mutex poisoned".to_string(),
            })?;
            let meta = &mut guard.keys[slot.index()];
            meta.validity = KeyValidityStatus::Valid;
            meta.failure_category = FailureCategory::None;
            meta.cooldown_until_epoch_ms = None;
            meta.last_success_at = Some(now_iso());
            meta.request_count = meta.request_count.saturating_add(1);
            guard.active_slot = Some(slot);
            guard.total_prompt_tokens = guard.total_prompt_tokens.saturating_add(prompt_tokens);
            guard.total_completion_tokens =
                guard.total_completion_tokens.saturating_add(completion_tokens);
        }
        self.persist_metadata_only()
    }

    pub fn record_failure(
        &self,
        slot: KeySlot,
        err: &AIError,
        now_epoch_ms: i64,
    ) -> Result<(), AIError> {
        {
            let mut guard = self.state.lock().map_err(|_| AIError::Storage {
                message: "key manager mutex poisoned".to_string(),
            })?;
            let meta = &mut guard.keys[slot.index()];
            meta.last_failure_at = Some(now_iso());
            meta.failure_category = err.failure_category();
            meta.request_count = meta.request_count.saturating_add(1);

            match err {
                AIError::RateLimited {
                    retry_after_secs, ..
                } => {
                    meta.validity = KeyValidityStatus::RateLimited;
                    let wait_ms = (retry_after_secs.unwrap_or(60).clamp(1, 3600) as i64) * 1000;
                    meta.cooldown_until_epoch_ms = Some(now_epoch_ms + wait_ms);
                }
                AIError::Unauthorized { .. } => {
                    meta.validity = KeyValidityStatus::Invalid;
                    meta.cooldown_until_epoch_ms = None;
                }
                AIError::Forbidden { .. } => {
                    meta.validity = KeyValidityStatus::Unavailable;
                    meta.cooldown_until_epoch_ms = None;
                }
                AIError::ProviderServerError { .. }
                | AIError::Timeout { .. }
                | AIError::Network { .. } => {
                    meta.cooldown_until_epoch_ms = Some(now_epoch_ms + 15_000);
                }
                _ => {}
            }
        }
        self.persist_metadata_only()
    }

    fn persist_metadata_only(&self) -> Result<(), AIError> {
        if let Some(ref db) = self.db {
            let guard = self.state.lock().map_err(|_| AIError::Storage {
                message: "key manager mutex poisoned".to_string(),
            })?;
            AiRepository::new(db)
                .save_byok_config(&guard)
                .map_err(|e| AIError::Storage {
                    message: e.to_string(),
                })?;
        }
        Ok(())
    }

    pub fn stored_keys_map(&self) -> Result<BTreeMap<KeySlot, String>, AIError> {
        self.storage.load_all_keys()
    }
}

pub fn validate_api_key_format(key: &str) -> Result<(), AIError> {
    if key.is_empty() {
        return Err(AIError::BadRequest {
            message: "API key cannot be empty.".to_string(),
        });
    }
    if key.chars().any(char::is_whitespace) {
        return Err(AIError::BadRequest {
            message: "API key must not contain spaces or newlines.".to_string(),
        });
    }
    if key.len() < 12 {
        return Err(AIError::BadRequest {
            message: "API key looks too short to be valid.".to_string(),
        });
    }
    Ok(())
}

pub fn mask_api_key(key: &str) -> String {
    let trimmed = key.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let prefix: String = chars.iter().take(4).collect();
    let suffix: String = chars.iter().skip(chars.len() - 4).collect();
    format!("{}••••{}", prefix, suffix)
}
