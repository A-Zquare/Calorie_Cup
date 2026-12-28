use dioxus::prelude::*;

use crate::components::common::SectionHeader;
use crate::core::nutrition::{apply_custom_calorie_target, calculate_nutrition_goals};
use crate::database::repositories::{
    ai_repo::AiRepository, notification_repo::NotificationRepository, user_repo::UserRepository,
};
use crate::models::{AiProviderKind, CookingAvailability, NotificationSetting};
use crate::state::AppState;

#[component]
pub fn NotificationSettingsScreen(on_back: EventHandler<()>) -> Element {
    let mut state = use_context::<AppState>();
    let mut tick = use_signal(|| 0usize);
    let _ = *tick.read();

    let svc = state.svc();
    let repo = NotificationRepository::new(&svc.db);
    let settings = repo
        .ensure_default_settings(crate::services::DEFAULT_USER_ID)
        .unwrap_or_default();

    let mut q_start = use_signal(|| {
        settings
            .first()
            .map(|s| s.quiet_hours_start.clone())
            .unwrap_or_else(|| "22:30".to_string())
    });
    let mut q_end = use_signal(|| {
        settings
            .first()
            .map(|s| s.quiet_hours_end.clone())
            .unwrap_or_else(|| "06:30".to_string())
    });

    rsx! {
        SectionHeader {
            title: "Notification Settings".to_string(),
            subtitle: Some("Adaptive meal reminders, quiet hours, and snooze".to_string()),
        }

        div { class: "cc-content",
            button {
                class: "cc-btn cc-btn-outline",
                onclick: move |_| on_back.call(()),
                "← Back to Profile"
            }

            div { class: "cc-card",
                div { class: "cc-row", style: "margin-bottom: 10px;",
                    span { style: "font-size: 14px; font-weight: 700;", "Android Permission & Quiet Hours" }
                    button {
                        class: "cc-btn cc-btn-soft",
                        style: "padding: 6px 10px; font-size: 12px;",
                        onclick: move |_| {
                            let svc = state.svc();
                            match svc.bridge.request_notification_permission() {
                                Ok(true) => {
                                    let _ = svc.reschedule_notifications();
                                    state.notify("Notification permission active and schedule synced.");
                                }
                                Ok(false) => state.notify("Requested Android notification permission."),
                                Err(e) => state.notify(format!("Permission error: {}", e)),
                            }
                        },
                        "Enable Permission"
                    }
                }
                div { class: "cc-grid-2",
                    div {
                        label { class: "cc-label", "Quiet Hours Start" }
                        input { class: "cc-input", value: "{q_start}", oninput: move |e| q_start.set(e.value()) }
                    }
                    div {
                        label { class: "cc-label", "Quiet Hours End" }
                        input { class: "cc-input", value: "{q_end}", oninput: move |e| q_end.set(e.value()) }
                    }
                }
                button {
                    class: "cc-btn cc-btn-primary",
                    style: "margin-top: 10px; width: 100%;",
                    onclick: move |_| {
                        let svc = state.svc();
                        let repo = NotificationRepository::new(&svc.db);
                        if let Ok(list) = repo.ensure_default_settings(crate::services::DEFAULT_USER_ID) {
                            for mut s in list {
                                s.quiet_hours_start = q_start.read().clone();
                                s.quiet_hours_end = q_end.read().clone();
                                let _ = svc.save_notification_setting(&s);
                            }
                            let next = *tick.read() + 1;
                            tick.set(next);
                            state.notify("Quiet hours saved and reminders rescheduled.");
                        }
                    },
                    "Apply Quiet Hours"
                }
            }

            for setting in settings {
                NotificationSettingRow {
                    setting,
                    on_changed: move |_| {
                        let next = *tick.read() + 1;
                        tick.set(next);
                    },
                }
            }
        }
    }
}

#[component]
fn NotificationSettingRow(
    setting: NotificationSetting,
    on_changed: EventHandler<()>,
) -> Element {
    let mut state = use_context::<AppState>();
    let mut time_val = use_signal(|| setting.time_hhmm.clone());
    let s_toggle = setting.clone();
    let s_time = setting.clone();
    let s_snooze = setting.clone();

    rsx! {
        div { class: "cc-card",
            div { class: "cc-row", style: "margin-bottom: 6px;",
                div {
                    strong { style: "font-size: 14px;", "{setting.category.title()}" }
                    div { style: "font-size: 12px; color: var(--cc-text-muted);", "{setting.category.default_message()}" }
                }
                button {
                    class: if setting.enabled { "cc-chip cc-chip-active" } else { "cc-chip" },
                    style: "cursor: pointer;",
                    onclick: move |_| {
                        let mut updated = s_toggle.clone();
                        updated.enabled = !updated.enabled;
                        let _ = state.svc().save_notification_setting(&updated);
                        on_changed.call(());
                    },
                    if setting.enabled { "On" } else { "Off" }
                }
            }

            div { class: "cc-row", style: "margin-top: 8px;",
                input {
                    class: "cc-input",
                    style: "max-width: 110px;",
                    value: "{time_val}",
                    oninput: move |e| time_val.set(e.value()),
                }
                button {
                    class: "cc-btn cc-btn-soft",
                    style: "padding: 8px 12px; font-size: 12px;",
                    onclick: move |_| {
                        let mut updated = s_time.clone();
                        updated.time_hhmm = time_val.read().trim().to_string();
                        let _ = state.svc().save_notification_setting(&updated);
                        state.notify("Reminder time updated.");
                        on_changed.call(());
                    },
                    "Save Time"
                }
                button {
                    class: "cc-btn cc-btn-outline",
                    style: "padding: 8px 12px; font-size: 12px;",
                    onclick: move |_| {
                        let _ = state.svc().snooze_notification(s_snooze.category);
                        state.notify(format!("Snoozed {} for {} min.", s_snooze.category.title(), s_snooze.snooze_minutes));
                        on_changed.call(());
                    },
                    "Snooze {setting.snooze_minutes}m"
                }
            }
        }
    }
}

#[component]
pub fn AiSettingsScreen(on_back: EventHandler<()>) -> Element {
    let mut state = use_context::<AppState>();
    let svc = state.svc();
    let initial = AiRepository::new(&svc.db)
        .get_ai_settings()
        .unwrap_or_default();

    let init_provider = initial.provider;
    let init_gem_key = initial.gemini_api_key.clone();
    let init_gem_model = initial.gemini_model.clone();
    let init_groq_key = initial.groq_api_key.clone();
    let init_groq_model = initial.groq_model.clone();
    let init_proxy_url = initial.proxy_url.clone();
    let init_proxy_token = initial.proxy_token.clone();
    let init_prompt_tok = initial.total_prompt_tokens;
    let init_comp_tok = initial.total_completion_tokens;

    let mut provider = use_signal(move || init_provider);
    let mut gemini_key = use_signal(move || init_gem_key);
    let mut gemini_model = use_signal(move || init_gem_model);
    let mut groq_key = use_signal(move || init_groq_key);
    let mut groq_model = use_signal(move || init_groq_model);
    let mut proxy_url = use_signal(move || init_proxy_url);
    let mut proxy_token = use_signal(move || init_proxy_token);

    rsx! {
        SectionHeader {
            title: "AI Provider Settings".to_string(),
            subtitle: Some("Gemini, Groq, or serverless proxy configuration".to_string()),
        }

        div { class: "cc-content",
            button {
                class: "cc-btn cc-btn-outline",
                onclick: move |_| on_back.call(()),
                "← Back to Profile"
            }

            div { class: "cc-card-soft",
                strong { style: "font-size: 13px;", "Security Note" }
                p { style: "font-size: 12px; margin: 4px 0 0 0; color: var(--cc-text-muted);",
                    "Never hardcode API keys in source code or public APKs. Use personal API keys below only for local/personal builds, or configure an HTTPS serverless proxy for public distribution."
                }
            }

            div { class: "cc-card", style: "display: flex; flex-direction: column; gap: 10px;",
                div {
                    label { class: "cc-label", "Active AI Provider" }
                    select {
                        class: "cc-select",
                        value: "{provider.read().as_str()}",
                        onchange: move |e| provider.set(AiProviderKind::from_str_lossy(&e.value())),
                        option { value: "gemini", "Google Gemini" }
                        option { value: "groq", "Groq" }
                        option { value: "custom_proxy", "HTTPS Serverless Proxy" }
                    }
                }

                div {
                    label { class: "cc-label", "Gemini API Key (Personal Dev)" }
                    input { class: "cc-input", r#type: "password", value: "{gemini_key}", oninput: move |e| gemini_key.set(e.value()) }
                    label { class: "cc-label", style: "margin-top: 6px;", "Gemini Model" }
                    input { class: "cc-input", value: "{gemini_model}", oninput: move |e| gemini_model.set(e.value()) }
                }

                div {
                    label { class: "cc-label", "Groq API Key (Personal Dev)" }
                    input { class: "cc-input", r#type: "password", value: "{groq_key}", oninput: move |e| groq_key.set(e.value()) }
                    label { class: "cc-label", style: "margin-top: 6px;", "Groq Model" }
                    input { class: "cc-input", value: "{groq_model}", oninput: move |e| groq_model.set(e.value()) }
                }

                div {
                    label { class: "cc-label", "Serverless Proxy URL (HTTPS)" }
                    input { class: "cc-input", placeholder: "https://...", value: "{proxy_url}", oninput: move |e| proxy_url.set(e.value()) }
                    label { class: "cc-label", style: "margin-top: 6px;", "Proxy Bearer Token (optional)" }
                    input { class: "cc-input", r#type: "password", value: "{proxy_token}", oninput: move |e| proxy_token.set(e.value()) }
                }

                div { style: "font-size: 12px; color: var(--cc-text-muted);",
                    "Tracked usage: {init_prompt_tok} prompt tokens • {init_comp_tok} completion tokens"
                }

                button {
                    class: "cc-btn cc-btn-primary",
                    onclick: move |_| {
                        let mut updated = initial.clone();
                        updated.provider = *provider.read();
                        updated.gemini_api_key = gemini_key.read().trim().to_string();
                        updated.gemini_model = gemini_model.read().trim().to_string();
                        updated.groq_api_key = groq_key.read().trim().to_string();
                        updated.groq_model = groq_model.read().trim().to_string();
                        updated.proxy_url = proxy_url.read().trim().to_string();
                        updated.proxy_token = proxy_token.read().trim().to_string();
                        match AiRepository::new(&state.svc().db).save_ai_settings(&updated) {
                            Ok(_) => state.notify("AI settings saved locally."),
                            Err(e) => state.notify(format!("Error saving AI settings: {}", e)),
                        }
                    },
                    "Save AI Configuration"
                }
            }
        }
    }
}

#[component]
pub fn BudgetSettingsScreen(on_back: EventHandler<()>) -> Element {
    let mut state = use_context::<AppState>();
    let snap = state.snapshot.read().clone();
    let mut budget = use_signal(move || format!("{:.0}", snap.user.daily_food_budget_inr));
    let mut cooking = use_signal(move || snap.user.cooking_availability);
    let mut food_filter = use_signal(String::new);

    let foods = state
        .svc()
        .search_foods(&food_filter.read())
        .unwrap_or_default();

    rsx! {
        SectionHeader {
            title: "Budget & Food Prices".to_string(),
            subtitle: Some("Food prices are local estimates — edit them to match your area".to_string()),
        }

        div { class: "cc-content",
            button {
                class: "cc-btn cc-btn-outline",
                onclick: move |_| on_back.call(()),
                "← Back to Profile"
            }

            div { class: "cc-card", style: "display: flex; flex-direction: column; gap: 10px;",
                div {
                    label { class: "cc-label", "Daily Food Budget (₹)" }
                    input { class: "cc-input", r#type: "number", value: "{budget}", oninput: move |e| budget.set(e.value()) }
                }
                div {
                    label { class: "cc-label", "Default Cooking Availability" }
                    select {
                        class: "cc-select",
                        value: "{cooking.read().as_str()}",
                        onchange: move |e| cooking.set(CookingAvailability::from_str_lossy(&e.value())),
                        option { value: "full_kitchen", "Full kitchen" }
                        option { value: "minimal", "Minimal" }
                        option { value: "none", "No cooking available" }
                    }
                }
                button {
                    class: "cc-btn cc-btn-primary",
                    onclick: move |_| {
                        let mut user = state.snapshot.read().user.clone();
                        user.daily_food_budget_inr = budget.read().parse::<f64>().unwrap_or(200.0).max(20.0);
                        user.cooking_availability = *cooking.read();
                        if UserRepository::new(&state.svc().db).upsert_user(&user).is_ok() {
                            state.refresh();
                            state.notify("Budget preferences updated.");
                        }
                    },
                    "Save Budget Settings"
                }
            }

            div { class: "cc-card",
                div { style: "font-size: 14px; font-weight: 700; margin-bottom: 8px;", "Configure Local Food Prices (₹)" }
                input {
                    class: "cc-input",
                    style: "margin-bottom: 10px;",
                    placeholder: "Filter foods...",
                    value: "{food_filter}",
                    oninput: move |e| food_filter.set(e.value()),
                }
                div { style: "display: flex; flex-direction: column; gap: 8px; max-height: 300px; overflow-y: auto;",
                    for f in foods.into_iter().take(20) {
                        FoodPriceRow { food: f }
                    }
                }
            }
        }
    }
}

#[component]
fn FoodPriceRow(food: crate::models::FoodItem) -> Element {
    let mut state = use_context::<AppState>();
    let mut price = use_signal(|| format!("{:.0}", food.estimated_price_inr));

    rsx! {
        div { class: "cc-row",
            div {
                div { style: "font-size: 13px; font-weight: 600;", "{food.name}" }
                div { style: "font-size: 11px; color: var(--cc-text-muted);", "per {food.serving_unit}" }
            }
            div { style: "display: flex; gap: 6px; align-items: center;",
                input {
                    class: "cc-input",
                    style: "width: 78px; padding: 6px 8px;",
                    r#type: "number",
                    value: "{price}",
                    oninput: move |e| price.set(e.value()),
                }
                button {
                    class: "cc-btn cc-btn-soft",
                    style: "padding: 6px 10px; font-size: 12px;",
                    onclick: move |_| {
                        if let Ok(p) = price.read().parse::<f64>() {
                            let _ = state.svc().update_food_price(&food.id, p);
                            state.notify(format!("Updated {} price to ₹{:.0}", food.name, p));
                        }
                    },
                    "Save"
                }
            }
        }
    }
}

#[component]
pub fn NutritionSettingsScreen(on_back: EventHandler<()>) -> Element {
    let mut state = use_context::<AppState>();
    let snap = state.snapshot.read().clone();

    let mut target_cal = use_signal(move || format!("{:.0}", snap.goals.calorie_target));
    let mut walk_goal = use_signal(move || format!("{:.1}", snap.user.daily_walking_goal_km));
    let mut water_goal = use_signal(move || snap.user.daily_water_goal_ml.to_string());
    let mut target_wt = use_signal(move || format!("{:.1}", snap.user.target_weight_kg));

    rsx! {
        SectionHeader {
            title: "Nutrition & Activity Targets".to_string(),
            subtitle: Some("Safe calorie floors prevent extreme restriction".to_string()),
        }

        div { class: "cc-content",
            button {
                class: "cc-btn cc-btn-outline",
                onclick: move |_| on_back.call(()),
                "← Back to Profile"
            }

            div { class: "cc-card", style: "display: flex; flex-direction: column; gap: 10px;",
                div {
                    label { class: "cc-label", "Daily Calorie Target (kcal)" }
                    input { class: "cc-input", r#type: "number", value: "{target_cal}", oninput: move |e| target_cal.set(e.value()) }
                }
                div {
                    label { class: "cc-label", "Target Weight (kg)" }
                    input { class: "cc-input", r#type: "number", step: "0.1", value: "{target_wt}", oninput: move |e| target_wt.set(e.value()) }
                }
                div {
                    label { class: "cc-label", "Daily Walking Goal (km)" }
                    input { class: "cc-input", r#type: "number", step: "0.5", value: "{walk_goal}", oninput: move |e| walk_goal.set(e.value()) }
                }
                div {
                    label { class: "cc-label", "Daily Water Goal (ml)" }
                    input { class: "cc-input", r#type: "number", value: "{water_goal}", oninput: move |e| water_goal.set(e.value()) }
                }
                div { style: "display: flex; gap: 8px;",
                    button {
                        class: "cc-btn cc-btn-primary",
                        style: "flex: 1;",
                        onclick: move |_| {
                            let current_snap = state.snapshot.read().clone();
                            let mut user = current_snap.user.clone();
                            user.target_weight_kg = target_wt.read().parse::<f64>().unwrap_or(user.target_weight_kg).clamp(35.0, 220.0);
                            user.daily_walking_goal_km = walk_goal.read().parse::<f64>().unwrap_or(5.0).clamp(0.5, 30.0);
                            user.daily_water_goal_ml = water_goal.read().parse::<u32>().unwrap_or(2500).clamp(1000, 6000);
                            let svc = state.svc();
                            let repo = UserRepository::new(&svc.db);
                            let _ = repo.upsert_user(&user);

                            let req_kcal = target_cal.read().parse::<f64>().unwrap_or(current_snap.goals.calorie_target);
                            let updated_goals = apply_custom_calorie_target(
                                current_snap.goals.clone(),
                                req_kcal,
                                user.biological_sex,
                            );
                            let _ = repo.upsert_nutrition_goals(&updated_goals);
                            state.refresh();
                            state.notify("Updated nutrition & activity goals safely.");
                        },
                        "Save Targets"
                    }
                    button {
                        class: "cc-btn cc-btn-soft",
                        onclick: move |_| {
                            let current_user = state.snapshot.read().user.clone();
                            let recalc = calculate_nutrition_goals(&current_user);
                            let _ = UserRepository::new(&state.svc().db).upsert_nutrition_goals(&recalc);
                            target_cal.set(format!("{:.0}", recalc.calorie_target));
                            state.refresh();
                            state.notify("Recalculated metabolic targets from profile.");
                        },
                        "Auto-Calc"
                    }
                }
            }
        }
    }
}
