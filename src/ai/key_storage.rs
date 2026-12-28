use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::ai::error::AIError;
use crate::native::NativeBridge;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeySlot {
    Key1,
    Key2,
    Key3,
}

impl KeySlot {
    pub fn all() -> [Self; 3] {
        [Self::Key1, Self::Key2, Self::Key3]
    }

    pub fn index(&self) -> usize {
        match self {
            Self::Key1 => 0,
            Self::Key2 => 1,
            Self::Key3 => 2,
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Key1 => "key_1",
            Self::Key2 => "key_2",
            Self::Key3 => "key_3",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Key1 => "Groq Key 1",
            Self::Key2 => "Groq Key 2",
            Self::Key3 => "Groq Key 3",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_lowercase().as_str() {
            "key_1" | "1" => Some(Self::Key1),
            "key_2" | "2" => Some(Self::Key2),
            "key_3" | "3" => Some(Self::Key3),
            _ => None,
        }
    }
}

pub trait KeyStorage: Send + Sync {
    fn load_all_keys(&self) -> Result<BTreeMap<KeySlot, String>, AIError>;
    fn save_all_keys(&self, keys: &BTreeMap<KeySlot, String>) -> Result<(), AIError>;
}

/// Android Keystore-backed encrypted credential storage via NativeBridge JNI.
/// Plaintext API keys are never written to SQLite, SharedPreferences, or logs.
pub struct NativeKeystoreStorage {
    bridge: Arc<dyn NativeBridge>,
}

impl NativeKeystoreStorage {
    pub fn new(bridge: Arc<dyn NativeBridge>) -> Self {
        Self { bridge }
    }
}

impl KeyStorage for NativeKeystoreStorage {
    fn load_all_keys(&self) -> Result<BTreeMap<KeySlot, String>, AIError> {
        let json = self
            .bridge
            .load_encrypted_secrets()
            .map_err(|e| AIError::Storage {
                message: e.to_string(),
            })?;
        if json.trim().is_empty() || json.trim() == "{}" {
            return Ok(BTreeMap::new());
        }
        serde_json::from_str::<BTreeMap<KeySlot, String>>(&json).map_err(|e| AIError::Storage {
            message: format!("failed to decode decrypted key vault: {}", e),
        })
    }

    fn save_all_keys(&self, keys: &BTreeMap<KeySlot, String>) -> Result<(), AIError> {
        let json = serde_json::to_string(keys).map_err(|e| AIError::Storage {
            message: e.to_string(),
        })?;
        self.bridge
            .save_encrypted_secrets(&json)
            .map_err(|e| AIError::Storage {
                message: e.to_string(),
            })
    }
}

/// In-memory key storage for unit & integration tests (zero disk/SQLite persistence).
#[derive(Default)]
pub struct MemoryKeyStorage {
    inner: Mutex<BTreeMap<KeySlot, String>>,
}

impl MemoryKeyStorage {
    pub fn new() -> Self {
        Self::default()
    }
}

impl KeyStorage for MemoryKeyStorage {
    fn load_all_keys(&self) -> Result<BTreeMap<KeySlot, String>, AIError> {
        let guard = self.inner.lock().map_err(|_| AIError::Storage {
            message: "memory keystore mutex poisoned".to_string(),
        })?;
        Ok(guard.clone())
    }

    fn save_all_keys(&self, keys: &BTreeMap<KeySlot, String>) -> Result<(), AIError> {
        let mut guard = self.inner.lock().map_err(|_| AIError::Storage {
            message: "memory keystore mutex poisoned".to_string(),
        })?;
        *guard = keys.clone();
        Ok(())
    }
}

/// Helper for computing private keystore path when needed on desktop.
pub fn keystore_file_path(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("calorie_cup_keystore.enc")
}
