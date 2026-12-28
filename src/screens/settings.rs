use dioxus::prelude::*;

use crate::ai::key_manager::{KeyHealthMetadata, KeyValidityStatus, RotationStrategy};
use crate::components::common::SectionHeader;
use crate::core::nutrition::{apply_custom_calorie_target, calculate_nutrition_goals};
use crate::database::repositories::{
    notification_repo::NotificationRepository, user_repo::UserRepository,
};
use crate::models::{CookingAvailability, NotificationSetting};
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
    let mut tick = use_signal(|| 0usize);
    let _ = *tick.read();

    let cfg = state.svc().get_byok_config().unwrap_or_default();
    let init_model = cfg.model.clone();
    let init_auto_failover = cfg.auto_failover;
    let init_strategy = cfg.rotation_strategy;
    let init_timeout = cfg.timeout_secs.to_string();

    let mut model = use_signal(move || init_model);
    let mut auto_failover = use_signal(move || init_auto_failover);
    let mut strategy = use_signal(move || init_strategy);
    let mut timeout_secs = use_signal(move || init_timeout);
    let mut testing_all = use_signal(|| false);

    let active_key_text = cfg
        .active_slot
        .map(|s| format!("{} ({})", s.label(), s.id()))
        .unwrap_or_else(|| "None active".to_string());

    rsx! {
        SectionHeader {
            title: "AI Settings (BYOK)".to_string(),
            subtitle: Some("Groq provider with 3 encrypted API key slots & automatic failover".to_string()),
        }

        div { class: "cc-content",
            button {
                class: "cc-btn cc-btn-outline",
                onclick: move |_| on_back.call(()),
                "← Back to Profile"
            }

            div { class: "cc-card-soft",
                div { class: "cc-row", style: "margin-bottom: 4px;",
                    strong { style: "font-size: 13px;", "Current Provider: Groq (BYOK)" }
                    span { class: "cc-chip cc-chip-active", "Active: {active_key_text}" }
                }
                p { style: "font-size: 12px; margin: 4px 0 0 0; color: var(--cc-text-muted);",
                    "Keys are encrypted via Android Keystore AES-256-GCM on Android devices. Plaintext keys are never stored in SQLite, ordinary preferences, or logs, and are masked immediately after saving."
                }
            }

            div { class: "cc-card", style: "display: flex; flex-direction: column; gap: 10px;",
                div { style: "font-size: 14px; font-weight: 700;", "Groq Model & Failover Strategy" }
                div {
                    label { class: "cc-label", "Model Name (configurable)" }
                    input {
                        class: "cc-input",
                        placeholder: "e.g., llama-3.3-70b-versatile",
                        value: "{model}",
                        oninput: move |e| model.set(e.value()),
                    }
                    div { style: "display: flex; flex-wrap: wrap; gap: 6px; margin-top: 6px;",
                        for preset in ["llama-3.3-70b-versatile", "llama-3.1-8b-instant", "qwen/qwen3-32b"] {
                            button {
                                class: "cc-chip",
                                style: "cursor: pointer;",
                                onclick: move |_| model.set(preset.to_string()),
                                "{preset}"
                            }
                        }
                    }
                }

                div { class: "cc-row",
                    div {
                        div { style: "font-size: 13px; font-weight: 600;", "Automatic Failover" }
                        div { style: "font-size: 11px; color: var(--cc-text-muted);",
                            "Automatically rotate to the next healthy key on 429/401/5xx/timeouts"
                        }
                    }
                    button {
                        class: if *auto_failover.read() { "cc-chip cc-chip-active" } else { "cc-chip" },
                        style: "cursor: pointer;",
                        onclick: move |_| {
                            let cur = *auto_failover.read();
                            auto_failover.set(!cur);
                        },
                        if *auto_failover.read() { "Enabled" } else { "Disabled" }
                    }
                }

                div { class: "cc-grid-2",
                    div {
                        label { class: "cc-label", "Rotation Strategy" }
                        select {
                            class: "cc-select",
                            value: "{strategy.read().as_str()}",
                            onchange: move |e| strategy.set(RotationStrategy::from_str_lossy(&e.value())),
                            option { value: "primary_first", "Primary-first (Key 1 → 2 → 3)" }
                            option { value: "round_robin", "Round-robin" }
                        }
                    }
                    div {
                        label { class: "cc-label", "Timeout (seconds)" }
                        input {
                            class: "cc-input",
                            r#type: "number",
                            value: "{timeout_secs}",
                            oninput: move |e| timeout_secs.set(e.value()),
                        }
                    }
                }

                div { style: "display: flex; gap: 8px;",
                    button {
                        class: "cc-btn cc-btn-primary",
                        style: "flex: 1;",
                        onclick: move |_| {
                            let t = timeout_secs.read().parse::<u64>().unwrap_or(25);
                            match state.svc().update_byok_preferences(
                                model.read().clone(),
                                *auto_failover.read(),
                                *strategy.read(),
                                t,
                            ) {
                                Ok(_) => {
                                    let next = *tick.read() + 1;
                                    tick.set(next);
                                    state.notify("Saved Groq model & rotation preferences.");
                                }
                                Err(e) => state.notify(e.safe_user_message()),
                            }
                        },
                        "Save Preferences"
                    }
                    button {
                        class: "cc-btn cc-btn-soft",
                        disabled: *testing_all.read(),
                        onclick: move |_| {
                            testing_all.set(true);
                            let svc = state.svc();
                            spawn(async move {
                                match svc.test_groq_connection(None).await {
                                    Ok(c) => {
                                        state.notify(format!("Connected via {} ({}).", c.slot_used.label(), c.model));
                                    }
                                    Err(e) => state.notify(e.safe_user_message()),
                                }
                                testing_all.set(false);
                                let next = *tick.read() + 1;
                                tick.set(next);
                            });
                        },
                        if *testing_all.read() { "Testing..." } else { "Test Connection" }
                    }
                }

                div { style: "font-size: 12px; color: var(--cc-text-muted);",
                    "Total usage: {cfg.total_prompt_tokens} prompt tokens • {cfg.total_completion_tokens} completion tokens"
                }
            }

            for key_meta in cfg.keys {
                {
                    let active_match = cfg.active_slot == Some(key_meta.slot);
                    rsx! {
                        GroqKeySlotCard {
                            meta: key_meta,
                            is_active: active_match,
                            on_changed: move |_| {
                                let next = *tick.read() + 1;
                                tick.set(next);
                            },
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn GroqKeySlotCard(
    meta: KeyHealthMetadata,
    is_active: bool,
    on_changed: EventHandler<()>,
) -> Element {
    let mut state = use_context::<AppState>();
    let mut key_draft = use_signal(String::new);
    let mut testing = use_signal(|| false);
    let slot = meta.slot;

    let health_badge = if !meta.configured {
        "Empty".to_string()
    } else if !meta.enabled {
        "Paused".to_string()
    } else {
        meta.validity.label().to_string()
    };

    let health_style = if !meta.configured || !meta.enabled {
        ""
    } else {
        match meta.validity {
            KeyValidityStatus::Valid => "background: var(--cc-primary); color: #fff; border-color: var(--cc-primary);",
            KeyValidityStatus::Invalid | KeyValidityStatus::Unavailable => "background: rgba(184,92,92,0.18); color: var(--cc-danger); border-color: var(--cc-danger);",
            KeyValidityStatus::RateLimited => "background: rgba(201,138,75,0.2); color: var(--cc-amber); border-color: var(--cc-amber);",
            KeyValidityStatus::Unchecked => "",
        }
    };

    rsx! {
        div { class: "cc-card",
            div { class: "cc-row", style: "margin-bottom: 6px;",
                div {
                    strong { style: "font-size: 14px;",
                        "{slot.label()}"
                        if is_active { " • Active" }
                    }
                    div { style: "font-size: 12px; color: var(--cc-text-muted);",
                        if meta.configured {
                            "Stored: {meta.masked_preview} • Requests: {meta.request_count}"
                        } else {
                            "Not configured ({slot.id()})"
                        }
                    }
                }
                span { class: "cc-chip", style: "{health_style}", "{health_badge}" }
            }

            if meta.configured {
                div { style: "font-size: 11px; color: var(--cc-text-muted); margin-bottom: 8px;",
                    "Failure: {meta.failure_category.label()}"
                    if let Some(ref ok_at) = meta.last_success_at {
                        " • Last OK: {ok_at}"
                    }
                }
            }

            div { style: "display: flex; gap: 8px; margin-bottom: 8px;",
                input {
                    class: "cc-input",
                    r#type: "password",
                    placeholder: if meta.configured { "Enter new key to replace..." } else { "Paste Groq API key (gsk_...)" },
                    value: "{key_draft}",
                    oninput: move |e| key_draft.set(e.value()),
                }
                button {
                    class: "cc-btn cc-btn-primary",
                    disabled: key_draft.read().trim().is_empty(),
                    onclick: move |_| {
                        let raw = key_draft.read().clone();
                        match state.svc().add_or_update_groq_key(slot, &raw) {
                            Ok(_) => {
                                key_draft.set(String::new());
                                state.notify(format!("Saved {} securely (masked).", slot.label()));
                                on_changed.call(());
                            }
                            Err(e) => state.notify(e.safe_user_message()),
                        }
                    },
                    if meta.configured { "Update" } else { "Add" }
                }
            }

            if meta.configured {
                div { style: "display: flex; flex-wrap: wrap; gap: 6px;",
                    button {
                        class: "cc-btn cc-btn-soft",
                        style: "padding: 6px 10px; font-size: 12px;",
                        disabled: *testing.read(),
                        onclick: move |_| {
                            testing.set(true);
                            let svc = state.svc();
                            spawn(async move {
                                match svc.test_groq_connection(Some(slot)).await {
                                    Ok(c) => state.notify(format!("{} healthy ({}).", slot.label(), c.model)),
                                    Err(e) => state.notify(e.safe_user_message()),
                                }
                                testing.set(false);
                                on_changed.call(());
                            });
                        },
                        if *testing.read() { "Testing..." } else { "Test Key" }
                    }
                    button {
                        class: "cc-btn cc-btn-outline",
                        style: "padding: 6px 10px; font-size: 12px;",
                        onclick: move |_| {
                            let _ = state.svc().set_groq_key_enabled(slot, !meta.enabled);
                            on_changed.call(());
                        },
                        if meta.enabled { "Pause Key" } else { "Resume Key" }
                    }
                    button {
                        class: "cc-btn cc-btn-danger",
                        style: "padding: 6px 10px; font-size: 12px;",
                        onclick: move |_| {
                            let _ = state.svc().remove_groq_key(slot);
                            state.notify(format!("Removed {}.", slot.label()));
                            on_changed.call(());
                        },
                        "Remove"
                    }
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
