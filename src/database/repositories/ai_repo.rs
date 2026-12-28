use anyhow::Result;
use rusqlite::{params, OptionalExtension};

use crate::database::Database;
use crate::models::{
    AiChatRole, AiConversationMessage, AiProviderKind, AiSettings, HabitProfile,
};
use crate::utils::now_iso;

const AI_SETTINGS_KEY: &str = "ai_settings";

pub struct AiRepository<'a> {
    db: &'a Database,
}

impl<'a> AiRepository<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub fn get_ai_settings(&self) -> Result<AiSettings> {
        let conn = self.db.conn()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = ?1",
                [AI_SETTINGS_KEY],
                |row| row.get(0),
            )
            .optional()?;

        let mut settings = match raw {
            Some(json) => serde_json::from_str::<AiSettings>(&json).unwrap_or_default(),
            None => AiSettings::default(),
        };

        // Overlay non-empty environment overrides for local development convenience.
        if let Ok(provider) = std::env::var("CALORIE_CUP_AI_PROVIDER") {
            if !provider.trim().is_empty() {
                settings.provider = AiProviderKind::from_str_lossy(&provider);
            }
        }
        if settings.gemini_api_key.trim().is_empty() {
            if let Ok(k) = std::env::var("GEMINI_API_KEY") {
                if !k.trim().is_empty() {
                    settings.gemini_api_key = k;
                }
            }
        }
        if let Ok(m) = std::env::var("GEMINI_MODEL") {
            if !m.trim().is_empty() && settings.gemini_model == "gemini-2.5-flash" {
                settings.gemini_model = m;
            }
        }
        if settings.groq_api_key.trim().is_empty() {
            if let Ok(k) = std::env::var("GROQ_API_KEY") {
                if !k.trim().is_empty() {
                    settings.groq_api_key = k;
                }
            }
        }
        if let Ok(m) = std::env::var("GROQ_MODEL") {
            if !m.trim().is_empty() && settings.groq_model == "llama-3.3-70b-versatile" {
                settings.groq_model = m;
            }
        }
        if settings.proxy_url.trim().is_empty() {
            if let Ok(u) = std::env::var("CALORIE_CUP_AI_PROXY_URL") {
                if !u.trim().is_empty() {
                    settings.proxy_url = u;
                }
            }
        }
        if settings.proxy_token.trim().is_empty() {
            if let Ok(t) = std::env::var("CALORIE_CUP_AI_PROXY_TOKEN") {
                if !t.trim().is_empty() {
                    settings.proxy_token = t;
                }
            }
        }

        Ok(settings)
    }

    pub fn save_ai_settings(&self, settings: &AiSettings) -> Result<()> {
        let conn = self.db.conn()?;
        let json = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT INTO app_settings (key, value_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![AI_SETTINGS_KEY, json, now_iso()],
        )?;
        Ok(())
    }

    pub fn add_token_usage(&self, prompt_tokens: u64, completion_tokens: u64) -> Result<()> {
        let mut settings = self.get_ai_settings()?;
        settings.total_prompt_tokens = settings.total_prompt_tokens.saturating_add(prompt_tokens);
        settings.total_completion_tokens = settings
            .total_completion_tokens
            .saturating_add(completion_tokens);
        self.save_ai_settings(&settings)
    }

    pub fn append_message(
        &self,
        user_id: &str,
        role: AiChatRole,
        content: &str,
        provider: Option<&str>,
        tokens_used: Option<u64>,
    ) -> Result<AiConversationMessage> {
        let conn = self.db.conn()?;
        let id = uuid::Uuid::new_v4().to_string();
        let created_at = now_iso();
        conn.execute(
            "INSERT INTO ai_conversations (id, user_id, role, content, provider, tokens_used, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                user_id,
                role.as_str(),
                content,
                provider,
                tokens_used.map(|t| t as i64),
                created_at,
            ],
        )?;
        Ok(AiConversationMessage {
            id,
            user_id: user_id.to_string(),
            role,
            content: content.to_string(),
            provider: provider.map(|s| s.to_string()),
            tokens_used,
            created_at,
        })
    }

    pub fn list_messages(
        &self,
        user_id: &str,
        limit: usize,
    ) -> Result<Vec<AiConversationMessage>> {
        let conn = self.db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, user_id, role, content, provider, tokens_used, created_at
             FROM ai_conversations
             WHERE user_id = ?1
             ORDER BY created_at DESC
             LIMIT ?2",
        )?;
        let mut msgs: Vec<AiConversationMessage> = stmt
            .query_map(params![user_id, limit.max(1) as i64], |row| {
                let role_str: String = row.get(2)?;
                Ok(AiConversationMessage {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    role: AiChatRole::from_str_lossy(&role_str),
                    content: row.get(3)?,
                    provider: row.get(4)?,
                    tokens_used: row.get::<_, Option<i64>>(5)?.map(|v| v.max(0) as u64),
                    created_at: row.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        msgs.reverse();
        Ok(msgs)
    }

    pub fn clear_messages(&self, user_id: &str) -> Result<()> {
        let conn = self.db.conn()?;
        conn.execute("DELETE FROM ai_conversations WHERE user_id = ?1", [user_id])?;
        Ok(())
    }

    pub fn upsert_habit_profile(&self, profile: &HabitProfile) -> Result<()> {
        let conn = self.db.conn()?;
        let top_foods = serde_json::to_string(&profile.top_foods)?;
        conn.execute(
            "INSERT INTO habit_profiles (
                id, user_id, skips_breakfast_rate, avg_breakfast_time, avg_lunch_time,
                avg_dinner_time, top_foods_json, protein_consistency_pct,
                walking_consistency_pct, summary_text, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(user_id) DO UPDATE SET
                skips_breakfast_rate = excluded.skips_breakfast_rate,
                avg_breakfast_time = excluded.avg_breakfast_time,
                avg_lunch_time = excluded.avg_lunch_time,
                avg_dinner_time = excluded.avg_dinner_time,
                top_foods_json = excluded.top_foods_json,
                protein_consistency_pct = excluded.protein_consistency_pct,
                walking_consistency_pct = excluded.walking_consistency_pct,
                summary_text = excluded.summary_text,
                updated_at = excluded.updated_at",
            params![
                profile.id,
                profile.user_id,
                profile.skips_breakfast_rate,
                profile.avg_breakfast_time,
                profile.avg_lunch_time,
                profile.avg_dinner_time,
                top_foods,
                profile.protein_consistency_pct,
                profile.walking_consistency_pct,
                profile.summary_text,
                profile.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_habit_profile(&self, user_id: &str) -> Result<Option<HabitProfile>> {
        let conn = self.db.conn()?;
        conn.query_row(
            "SELECT id, user_id, skips_breakfast_rate, avg_breakfast_time, avg_lunch_time,
                    avg_dinner_time, top_foods_json, protein_consistency_pct,
                    walking_consistency_pct, summary_text, updated_at
             FROM habit_profiles WHERE user_id = ?1",
            [user_id],
            |row| {
                let top_json: String = row.get(6)?;
                Ok(HabitProfile {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    skips_breakfast_rate: row.get(2)?,
                    avg_breakfast_time: row.get(3)?,
                    avg_lunch_time: row.get(4)?,
                    avg_dinner_time: row.get(5)?,
                    top_foods: serde_json::from_str(&top_json).unwrap_or_default(),
                    protein_consistency_pct: row.get(7)?,
                    walking_consistency_pct: row.get(8)?,
                    summary_text: row.get(9)?,
                    updated_at: row.get(10)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }
}
