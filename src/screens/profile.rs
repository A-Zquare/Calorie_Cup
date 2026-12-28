use dioxus::prelude::*;

use crate::components::common::{MetricTile, SectionHeader};
use crate::database::repositories::user_repo::UserRepository;
use crate::models::ThemeMode;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSubpage {
    None,
    Notifications,
    Ai,
    Budget,
    Nutrition,
}

#[component]
pub fn ProfileScreen(
    on_open_subpage: EventHandler<SettingsSubpage>,
    on_reopen_onboarding: EventHandler<()>,
) -> Element {
    let mut state = use_context::<AppState>();
    let snap = state.snapshot.read().clone();
    let is_dark = *state.theme.read() == ThemeMode::Dark;

    rsx! {
        SectionHeader {
            title: if snap.user.name.is_empty() { "Your Profile".to_string() } else { snap.user.name.clone() },
            subtitle: Some(format!(
                "BMR {:.0} • TDEE {:.0} • Target {:.0} kcal",
                snap.goals.bmr, snap.goals.tdee, snap.goals.calorie_target
            )),
        }

        div { class: "cc-content",
            div { class: "cc-card",
                div { class: "cc-row", style: "margin-bottom: 10px;",
                    span { style: "font-size: 14px; font-weight: 700;", "Habit Profile" }
                    span { class: "cc-chip", "Protein {snap.habit_profile.protein_consistency_pct:.0}%" }
                }
                p { style: "font-size: 13px; margin: 0 0 10px 0;", "{snap.habit_profile.summary_text}" }
                div { class: "cc-grid-2",
                    MetricTile {
                        label: "Breakfast Skip Rate".to_string(),
                        value: format!("{:.0}%", snap.habit_profile.skips_breakfast_rate),
                        hint: snap.habit_profile.avg_lunch_time.clone().map(|t| format!("Avg lunch {}", t)),
                    }
                    MetricTile {
                        label: "Walk Goal Hit".to_string(),
                        value: format!("{:.0}%", snap.habit_profile.walking_consistency_pct),
                        hint: Some(format!("Goal {:.1} km/day", snap.user.daily_walking_goal_km)),
                    }
                }
                if !snap.habit_profile.top_foods.is_empty() {
                    div { style: "margin-top: 10px; font-size: 12px; color: var(--cc-text-muted);",
                        "Top foods: {snap.habit_profile.top_foods.join(\", \")}"
                    }
                }
            }

            div { class: "cc-card", style: "display: flex; flex-direction: column; gap: 10px;",
                div { style: "font-size: 14px; font-weight: 700;", "Settings & Tools" }

                button {
                    class: "cc-btn cc-btn-outline",
                    style: "text-align: left;",
                    onclick: move |_| on_open_subpage.call(SettingsSubpage::Notifications),
                    "🔔 Smart Meal & Walk Notifications"
                }
                button {
                    class: "cc-btn cc-btn-outline",
                    style: "text-align: left;",
                    onclick: move |_| on_open_subpage.call(SettingsSubpage::Ai),
                    "🤖 AI Provider & API Keys (Gemini / Groq / Proxy)"
                }
                button {
                    class: "cc-btn cc-btn-outline",
                    style: "text-align: left;",
                    onclick: move |_| on_open_subpage.call(SettingsSubpage::Budget),
                    "₹ Budget & Food Price Configuration"
                }
                button {
                    class: "cc-btn cc-btn-outline",
                    style: "text-align: left;",
                    onclick: move |_| on_open_subpage.call(SettingsSubpage::Nutrition),
                    "🎯 Nutrition, Walking & Water Targets"
                }
                button {
                    class: "cc-btn cc-btn-outline",
                    style: "text-align: left;",
                    onclick: move |_| {
                        let mut user = state.snapshot.read().user.clone();
                        user.theme_mode = if is_dark { ThemeMode::Light } else { ThemeMode::Dark };
                        if UserRepository::new(&state.svc().db).upsert_user(&user).is_ok() {
                            state.refresh();
                        }
                    },
                    if is_dark { "☀️ Switch to Light Theme" } else { "🌙 Switch to Dark Theme" }
                }
                button {
                    class: "cc-btn cc-btn-soft",
                    style: "text-align: left;",
                    onclick: move |_| {
                        match state.svc().export_backup() {
                            Ok((json_path, _db_path)) => {
                                state.notify(format!("Backup exported to {}", json_path));
                            }
                            Err(e) => state.notify(format!("Backup failed: {}", e)),
                        }
                    },
                    "💾 Export JSON & SQLite Backup"
                }
                button {
                    class: "cc-btn cc-btn-outline",
                    style: "text-align: left;",
                    onclick: move |_| on_reopen_onboarding.call(()),
                    "📝 Re-run Onboarding Wizard"
                }
            }
        }
    }
}
