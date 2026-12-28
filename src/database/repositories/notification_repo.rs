use anyhow::Result;
use rusqlite::params;

use crate::database::Database;
use crate::models::{NotificationCategory, NotificationSetting};

pub struct NotificationRepository<'a> {
    db: &'a Database,
}

impl<'a> NotificationRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn ensure_default_settings(&self, user_id: &str) -> Result<Vec<NotificationSetting>> {
        let existing = self.list_settings(user_id)?;
        if existing.len() == NotificationCategory::all().len() {
            return Ok(existing);
        }

        for cat in NotificationCategory::all() {
            if !existing.iter().any(|s| s.category == cat) {
                let setting = NotificationSetting {
                    id: uuid::Uuid::new_v4().to_string(),
                    user_id: user_id.to_string(),
                    category: cat,
                    enabled: true,
                    time_hhmm: cat.default_time_hhmm().to_string(),
                    adaptive_enabled: true,
                    quiet_hours_start: "22:30".to_string(),
                    quiet_hours_end: "06:30".to_string(),
                    snooze_minutes: 20,
                    snoozed_until: None,
                };
                self.upsert_setting(&setting)?;
            }
        }
        self.list_settings(user_id)
    }

    pub fn list_settings(&self, user_id: &str) -> Result<Vec<NotificationSetting>> {
        let conn = self.db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, user_id, category, enabled, time_hhmm, adaptive_enabled,
                    quiet_hours_start, quiet_hours_end, snooze_minutes, snoozed_until
             FROM notification_settings
             WHERE user_id = ?1
             ORDER BY time_hhmm ASC",
        )?;
        let rows = stmt.query_map([user_id], |row| {
            let cat: String = row.get(2)?;
            Ok(NotificationSetting {
                id: row.get(0)?,
                user_id: row.get(1)?,
                category: NotificationCategory::from_str_lossy(&cat),
                enabled: row.get::<_, i32>(3)? != 0,
                time_hhmm: row.get(4)?,
                adaptive_enabled: row.get::<_, i32>(5)? != 0,
                quiet_hours_start: row.get(6)?,
                quiet_hours_end: row.get(7)?,
                snooze_minutes: row.get::<_, i64>(8)?.clamp(5, 180) as u16,
                snoozed_until: row.get(9)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn upsert_setting(&self, setting: &NotificationSetting) -> Result<()> {
        let conn = self.db.conn()?;
        conn.execute(
            "INSERT INTO notification_settings (
                id, user_id, category, enabled, time_hhmm, adaptive_enabled,
                quiet_hours_start, quiet_hours_end, snooze_minutes, snoozed_until
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            ON CONFLICT(user_id, category) DO UPDATE SET
                enabled = excluded.enabled,
                time_hhmm = excluded.time_hhmm,
                adaptive_enabled = excluded.adaptive_enabled,
                quiet_hours_start = excluded.quiet_hours_start,
                quiet_hours_end = excluded.quiet_hours_end,
                snooze_minutes = excluded.snooze_minutes,
                snoozed_until = excluded.snoozed_until",
            params![
                setting.id,
                setting.user_id,
                setting.category.as_str(),
                i32::from(setting.enabled),
                setting.time_hhmm,
                i32::from(setting.adaptive_enabled),
                setting.quiet_hours_start,
                setting.quiet_hours_end,
                setting.snooze_minutes as i64,
                setting.snoozed_until,
            ],
        )?;
        Ok(())
    }
}
