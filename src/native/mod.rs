pub mod fallback;
#[cfg(target_os = "android")]
pub mod android;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::models::ScheduledReminder;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthConnectAvailability {
    Available,
    NotInstalled,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthConnectStatus {
    pub availability: HealthConnectAvailability,
    pub permissions_granted: bool,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HealthConnectActivityPayload {
    pub date: String,
    pub steps: u32,
    pub distance_km: f64,
    pub exercise_minutes: u32,
    pub active_calories_kcal: f64,
    pub permissions_granted: bool,
}

pub trait NativeBridge: Send + Sync {
    fn app_data_dir(&self) -> PathBuf;

    fn request_notification_permission(&self) -> Result<bool>;

    fn sync_notification_schedule(&self, plan: &[ScheduledReminder]) -> Result<()>;

    fn cancel_notification(&self, notification_id: i32) -> Result<()>;

    fn health_connect_status(&self) -> HealthConnectStatus;

    fn request_health_connect_permissions(&self) -> Result<()>;

    fn read_health_connect_activity(&self, date: &str)
        -> Result<Option<HealthConnectActivityPayload>>;

    /// Stores serialized credential JSON using Android Keystore AES-256-GCM encryption.
    fn save_encrypted_secrets(&self, json: &str) -> Result<()>;

    /// Loads and decrypts credential JSON from Android Keystore-backed storage.
    fn load_encrypted_secrets(&self) -> Result<String>;
}

pub fn create_native_bridge() -> Arc<dyn NativeBridge> {
    #[cfg(target_os = "android")]
    {
        Arc::new(android::AndroidNativeBridge::new())
    }
    #[cfg(not(target_os = "android"))]
    {
        Arc::new(fallback::DesktopNativeBridge::new())
    }
}
