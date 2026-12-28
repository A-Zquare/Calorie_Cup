use std::path::PathBuf;

use anyhow::{anyhow, Context, Result};
use jni::objects::{JObject, JString, JValue};
use jni::JavaVM;

use crate::models::ScheduledReminder;
use crate::native::{
    HealthConnectActivityPayload, HealthConnectAvailability, HealthConnectStatus, NativeBridge,
};

pub struct AndroidNativeBridge;

impl AndroidNativeBridge {
    pub fn new() -> Self {
        Self
    }

    fn with_context<F, R>(&self, f: F) -> Result<R>
    where
        F: FnOnce(&mut jni::JNIEnv<'_>, &JObject<'_>) -> Result<R>,
    {
        let android_ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(android_ctx.vm().cast()) }
            .context("failed to obtain JavaVM from ndk_context")?;
        let mut env = vm
            .attach_current_thread()
            .context("failed to attach thread to JVM")?;
        let ctx_obj = unsafe { JObject::from_raw(android_ctx.context().cast()) };
        let res = f(&mut env, &ctx_obj);
        std::mem::forget(ctx_obj);
        res
    }
}

impl NativeBridge for AndroidNativeBridge {
    fn app_data_dir(&self) -> PathBuf {
        let dir = self.with_context(|env, ctx| {
            let files_dir = env
                .call_method(ctx, "getFilesDir", "()Ljava/io/File;", &[])?
                .l()?;
            let path_obj = env
                .call_method(&files_dir, "getAbsolutePath", "()Ljava/lang/String;", &[])?
                .l()?;
            let path_jstr = JString::from(path_obj);
            let path_str: String = env.get_string(&path_jstr)?.into();
            Ok(PathBuf::from(path_str))
        });
        dir.unwrap_or_else(|e| {
            log::error!("Android app_data_dir fallback due to JNI error: {}", e);
            PathBuf::from("/data/local/tmp/calorie_cup")
        })
    }

    fn request_notification_permission(&self) -> Result<bool> {
        self.with_context(|env, ctx| {
            let granted = env
                .call_method(
                    ctx,
                    "bridgeRequestNotificationPermission",
                    "()Z",
                    &[],
                )?
                .z()?;
            Ok(granted)
        })
    }

    fn sync_notification_schedule(&self, plan: &[ScheduledReminder]) -> Result<()> {
        let json = serde_json::to_string(plan)?;
        self.with_context(|env, ctx| {
            let jjson = env.new_string(&json)?;
            let arg = JValue::Object(&jjson);
            env.call_method(
                ctx,
                "bridgeScheduleRemindersJson",
                "(Ljava/lang/String;)V",
                &[arg],
            )?;
            Ok(())
        })
    }

    fn cancel_notification(&self, notification_id: i32) -> Result<()> {
        self.with_context(|env, ctx| {
            env.call_method(
                ctx,
                "bridgeCancelReminder",
                "(I)V",
                &[JValue::Int(notification_id)],
            )?;
            Ok(())
        })
    }

    fn health_connect_status(&self) -> HealthConnectStatus {
        let res = self.with_context(|env, ctx| {
            let obj = env
                .call_method(
                    ctx,
                    "bridgeGetHealthConnectStatusJson",
                    "()Ljava/lang/String;",
                    &[],
                )?
                .l()?;
            let jstr = JString::from(obj);
            let json_str: String = env.get_string(&jstr)?.into();
            let parsed: HealthConnectStatus = serde_json::from_str(&json_str)?;
            Ok(parsed)
        });
        res.unwrap_or_else(|e| HealthConnectStatus {
            availability: HealthConnectAvailability::Unsupported,
            permissions_granted: false,
            message: format!("Health Connect bridge unavailable: {}", e),
        })
    }

    fn request_health_connect_permissions(&self) -> Result<()> {
        self.with_context(|env, ctx| {
            env.call_method(ctx, "bridgeRequestHealthConnectPermissions", "()V", &[])?;
            Ok(())
        })
    }

    fn read_health_connect_activity(
        &self,
        date: &str,
    ) -> Result<Option<HealthConnectActivityPayload>> {
        self.with_context(|env, ctx| {
            let jdate = env.new_string(date)?;
            let obj = env
                .call_method(
                    ctx,
                    "bridgeReadHealthConnectActivityJson",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(&jdate)],
                )?
                .l()?;
            if obj.is_null() {
                return Ok(None);
            }
            let jstr = JString::from(obj);
            let json_str: String = env.get_string(&jstr)?.into();
            if json_str.trim().is_empty() || json_str == "null" {
                return Ok(None);
            }
            let parsed: HealthConnectActivityPayload = serde_json::from_str(&json_str)
                .map_err(|e| anyhow!("invalid Health Connect payload: {}", e))?;
            Ok(Some(parsed))
        })
    }

    fn save_encrypted_secrets(&self, json: &str) -> Result<()> {
        self.with_context(|env, ctx| {
            let jjson = env.new_string(json)?;
            let ok = env
                .call_method(
                    ctx,
                    "bridgeSaveEncryptedSecrets",
                    "(Ljava/lang/String;)Z",
                    &[JValue::Object(&jjson)],
                )?
                .z()?;
            if !ok {
                return Err(anyhow!("Android Keystore encryption failed"));
            }
            Ok(())
        })
    }

    fn load_encrypted_secrets(&self) -> Result<String> {
        self.with_context(|env, ctx| {
            let obj = env
                .call_method(
                    ctx,
                    "bridgeLoadEncryptedSecrets",
                    "()Ljava/lang/String;",
                    &[],
                )?
                .l()?;
            if obj.is_null() {
                return Ok("{}".to_string());
            }
            let jstr = JString::from(obj);
            let json_str: String = env.get_string(&jstr)?.into();
            Ok(json_str)
        })
    }
}
