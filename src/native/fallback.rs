use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::Result;

use crate::models::ScheduledReminder;
use crate::native::{
    HealthConnectActivityPayload, HealthConnectAvailability, HealthConnectStatus, NativeBridge,
};

/// Desktop/host fallback bridge.
/// Keeps BYOK keys strictly in process memory (never written plaintext to SQLite or disk).
pub struct DesktopNativeBridge {
    in_memory_vault: Mutex<String>,
}

impl DesktopNativeBridge {
    pub fn new() -> Self {
        Self {
            in_memory_vault: Mutex::new("{}".to_string()),
        }
    }
}

impl Default for DesktopNativeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeBridge for DesktopNativeBridge {
    fn app_data_dir(&self) -> PathBuf {
        if let Ok(path) = std::env::var("CALORIE_CUP_DB_PATH") {
            if let Some(parent) = PathBuf::from(&path).parent() {
                if !parent.as_os_str().is_empty() {
                    return parent.to_path_buf();
                }
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".local/share/calorie_cup");
        }
        PathBuf::from(".calorie_cup")
    }

    fn request_notification_permission(&self) -> Result<bool> {
        Ok(true)
    }

    fn sync_notification_schedule(&self, plan: &[ScheduledReminder]) -> Result<()> {
        log::info!(
            "[DesktopBridge] Scheduled {} local reminder(s)",
            plan.len()
        );
        Ok(())
    }

    fn cancel_notification(&self, notification_id: i32) -> Result<()> {
        log::info!("[DesktopBridge] Cancelled reminder {}", notification_id);
        Ok(())
    }

    fn health_connect_status(&self) -> HealthConnectStatus {
        HealthConnectStatus {
            availability: HealthConnectAvailability::Unsupported,
            permissions_granted: false,
            message: "Health Connect runs on Android devices. Use manual entry here.".to_string(),
        }
    }

    fn request_health_connect_permissions(&self) -> Result<()> {
        Ok(())
    }

    fn read_health_connect_activity(
        &self,
        _date: &str,
    ) -> Result<Option<HealthConnectActivityPayload>> {
        Ok(None)
    }

    fn save_encrypted_secrets(&self, json: &str) -> Result<()> {
        let mut guard = self
            .in_memory_vault
            .lock()
            .map_err(|_| anyhow::anyhow!("vault mutex poisoned"))?;
        *guard = json.to_string();
        Ok(())
    }

    fn load_encrypted_secrets(&self) -> Result<String> {
        let guard = self
            .in_memory_vault
            .lock()
            .map_err(|_| anyhow::anyhow!("vault mutex poisoned"))?;
        Ok(guard.clone())
    }
}
