use dioxus::prelude::*;

use crate::components::charts::{DailyMetricBarChart, WeightTrendChart};
use crate::components::common::{MetricTile, SectionHeader};
use crate::database::repositories::weight_repo::WeightRepository;
use crate::native::HealthConnectAvailability;
use crate::state::AppState;

const STICKER_WALK_GOAL: Asset = asset!("/assets/images/sticker_walk_goal.svg");
const STICKER_HYDRATION: Asset = asset!("/assets/images/sticker_hydration.svg");

#[component]
pub fn ProgressScreen() -> Element {
    let mut state = use_context::<AppState>();
    let snap = state.snapshot.read().clone();

    let mut period_days = use_signal(|| 7usize);
    let mut chart_metric = use_signal(|| "calories".to_string());
    let mut weight_input = use_signal(move || format!("{:.1}", snap.weight_summary.current_weight_kg));
    let mut weight_note = use_signal(String::new);

    let mut steps_input = use_signal(move || snap.activity.steps.to_string());
    let mut dist_input = use_signal(move || format!("{:.2}", snap.activity.distance_km));
    let mut ex_min_input = use_signal(move || snap.activity.exercise_minutes.to_string());
    let mut custom_water_ml = use_signal(|| "350".to_string());

    let weight_logs = WeightRepository::new(&state.svc().db)
        .list_weight_logs(crate::services::DEFAULT_USER_ID, 60)
        .unwrap_or_default();

    let report = state
        .svc()
        .compute_period_analytics(
            *period_days.read(),
            if *period_days.read() == 7 { "Weekly" } else { "Monthly" },
        )
        .ok();

    let ws = snap.weight_summary.clone();

    rsx! {
        SectionHeader {
            title: "Progress & Analytics".to_string(),
            subtitle: Some("Weight trends, Health Connect activity, water, and consistency".to_string()),
        }

        div { class: "cc-content",
            // Weight Management Card
            div { class: "cc-card",
                div { class: "cc-row", style: "margin-bottom: 10px;",
                    span { style: "font-size: 14px; font-weight: 700;", "Weight Management" }
                    span { class: "cc-chip", "Change: {ws.total_change_kg:+.2} kg" }
                }
                div { class: "cc-grid-2", style: "margin-bottom: 12px;",
                    MetricTile { label: "Starting".to_string(), value: format!("{:.1} kg", ws.starting_weight_kg), hint: None }
                    MetricTile { label: "Current".to_string(), value: format!("{:.1} kg", ws.current_weight_kg), hint: Some(format!("Target {:.1} kg", ws.target_weight_kg)) }
                    MetricTile {
                        label: "Weekly Avg".to_string(),
                        value: ws.current_weekly_avg_kg.map(|v| format!("{:.2} kg", v)).unwrap_or_else(|| "—".to_string()),
                        hint: ws.weekly_trend_kg.map(|d| format!("{:+.2} kg vs last wk", d)),
                    }
                    MetricTile {
                        label: "To Target".to_string(),
                        value: format!("{:.1} kg", ws.remaining_to_target_kg.max(0.0)),
                        hint: None,
                    }
                }

                WeightTrendChart {
                    logs: weight_logs.clone(),
                    weekly_averages: ws.weekly_averages.clone(),
                    target_kg: ws.target_weight_kg,
                }

                div { class: "cc-card-soft", style: "margin: 10px 0;",
                    div { style: "font-size: 12px; font-weight: 700; color: var(--cc-primary); margin-bottom: 3px;",
                        "Weekly Summary"
                    }
                    div { style: "font-size: 13px;", "{ws.coach_note}" }
                }

                div { class: "cc-grid-2", style: "margin-bottom: 8px;",
                    input {
                        class: "cc-input",
                        r#type: "number",
                        step: "0.1",
                        placeholder: "Weight (kg)",
                        value: "{weight_input}",
                        oninput: move |e| weight_input.set(e.value()),
                    }
                    input {
                        class: "cc-input",
                        placeholder: "Note (optional)",
                        value: "{weight_note}",
                        oninput: move |e| weight_note.set(e.value()),
                    }
                }
                button {
                    class: "cc-btn cc-btn-primary",
                    style: "width: 100%;",
                    onclick: move |_| {
                        if let Ok(w) = weight_input.read().parse::<f64>() {
                            let note_str = weight_note.read().trim().to_string();
                            let note_opt = if note_str.is_empty() { None } else { Some(note_str.as_str()) };
                            match state.svc().log_weight(w, note_opt) {
                                Ok(_) => {
                                    weight_note.set(String::new());
                                    state.refresh();
                                    state.notify("Weight logged. Calorie target remains steady on weekly averages.");
                                }
                                Err(e) => state.notify(format!("Weight error: {}", e)),
                            }
                        }
                    },
                    "Save Daily Weight"
                }

                if !ws.monthly_trends.is_empty() {
                    div { style: "margin-top: 12px;",
                        div { style: "font-size: 12px; font-weight: 700; color: var(--cc-text-muted); margin-bottom: 6px;",
                            "Monthly Trends"
                        }
                        for m in ws.monthly_trends.iter().rev().take(3) {
                            div { class: "cc-row", style: "font-size: 12px; padding: 4px 0;",
                                span { "{m.month} ({m.entry_count} logs)" }
                                span { style: "font-weight: 600;", "Avg {m.average_weight_kg:.2} kg ({m.delta_kg:+.2} kg)" }
                            }
                        }
                    }
                }
            }

            // Activity & Health Connect Card
            div { class: "cc-card",
                div { class: "cc-row", style: "margin-bottom: 8px;",
                    div { style: "display: flex; align-items: center; gap: 10px;",
                        img { src: STICKER_WALK_GOAL, alt: "Walking Sticker", class: "cc-sticker cc-sticker-float", style: "width: 42px; height: 42px;" }
                        span { style: "font-size: 14px; font-weight: 700;", "Walking & Health Connect" }
                    }
                    span { class: "cc-chip",
                        if snap.health_connect_status.permissions_granted { "Connected" } else { "Manual / Setup" }
                    }
                }
                p { style: "font-size: 12px; color: var(--cc-text-muted); margin: 0 0 10px 0;",
                    "{snap.health_connect_status.message}"
                }
                div { style: "display: flex; gap: 8px; margin-bottom: 10px;",
                    if snap.health_connect_status.availability == HealthConnectAvailability::Available {
                        button {
                            class: "cc-btn cc-btn-soft",
                            onclick: move |_| {
                                let svc = state.svc();
                                let _ = svc.bridge.request_health_connect_permissions();
                                match svc.sync_health_connect_today() {
                                    Ok(Some(_)) => {
                                        state.refresh();
                                        state.notify("Synced steps & distance from Health Connect.");
                                    }
                                    Ok(None) => state.notify("Requested Health Connect permissions. Tap sync again once granted."),
                                    Err(e) => state.notify(format!("Health Connect error: {}", e)),
                                }
                            },
                            "Sync Health Connect"
                        }
                    }
                }
                div { class: "cc-grid-2", style: "margin-bottom: 8px;",
                    div {
                        label { class: "cc-label", "Steps" }
                        input { class: "cc-input", r#type: "number", value: "{steps_input}", oninput: move |e| steps_input.set(e.value()) }
                    }
                    div {
                        label { class: "cc-label", "Distance (km)" }
                        input { class: "cc-input", r#type: "number", step: "0.1", value: "{dist_input}", oninput: move |e| dist_input.set(e.value()) }
                    }
                }
                div { style: "margin-bottom: 8px;",
                    label { class: "cc-label", "Exercise Duration (minutes)" }
                    input { class: "cc-input", r#type: "number", value: "{ex_min_input}", oninput: move |e| ex_min_input.set(e.value()) }
                }
                button {
                    class: "cc-btn cc-btn-primary",
                    style: "width: 100%;",
                    onclick: move |_| {
                        let s = steps_input.read().parse::<u32>().unwrap_or(0);
                        let d = dist_input.read().parse::<f64>().unwrap_or(0.0);
                        let m = ex_min_input.read().parse::<u32>().unwrap_or(0);
                        match state.svc().log_manual_activity(s, d, m) {
                            Ok(_) => {
                                state.refresh();
                                state.notify("Activity updated.");
                            }
                            Err(e) => state.notify(format!("Activity error: {}", e)),
                        }
                    },
                    "Save Manual Activity"
                }
            }

            // Water Tracker Card
            div { class: "cc-card",
                div { class: "cc-row", style: "margin-bottom: 8px;",
                    div { style: "display: flex; align-items: center; gap: 10px;",
                        img { src: STICKER_HYDRATION, alt: "Hydration Sticker", class: "cc-sticker cc-sticker-pulse", style: "width: 42px; height: 42px;" }
                        span { style: "font-size: 14px; font-weight: 700;", "Water Tracker" }
                    }
                    span { class: "cc-chip", "{snap.hydration.consumed_ml} / {snap.hydration.goal_ml} ml" }
                }
                div { class: "cc-progress-track", style: "margin-bottom: 10px;",
                    div { class: "cc-progress-fill", style: "width: {snap.hydration.completion_pct.min(100.0):.1}%;" }
                }
                div { style: "display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 8px;",
                    for ml in [200u32, 250u32, 500u32] {
                        button {
                            class: "cc-btn cc-btn-soft",
                            onclick: move |_| {
                                let _ = state.svc().log_water(ml);
                                state.refresh();
                            },
                            "+{ml} ml"
                        }
                    }
                }
                div { style: "display: flex; gap: 8px;",
                    input { class: "cc-input", r#type: "number", value: "{custom_water_ml}", oninput: move |e| custom_water_ml.set(e.value()) }
                    button {
                        class: "cc-btn cc-btn-outline",
                        onclick: move |_| {
                            if let Ok(v) = custom_water_ml.read().parse::<u32>() {
                                let _ = state.svc().log_water(v);
                                state.refresh();
                            }
                        },
                        "Add ml"
                    }
                }
            }

            // Weekly & Monthly Analytics Report Card
            if let Some(rep) = report {
                div { class: "cc-card",
                    div { class: "cc-row", style: "margin-bottom: 10px;",
                        span { style: "font-size: 14px; font-weight: 700;", "{rep.period_label} Analytics" }
                        div { style: "display: flex; gap: 6px;",
                            button {
                                class: if *period_days.read() == 7 { "cc-chip cc-chip-active" } else { "cc-chip" },
                                style: "cursor: pointer;",
                                onclick: move |_| period_days.set(7),
                                "7D"
                            }
                            button {
                                class: if *period_days.read() == 30 { "cc-chip cc-chip-active" } else { "cc-chip" },
                                style: "cursor: pointer;",
                                onclick: move |_| period_days.set(30),
                                "30D"
                            }
                        }
                    }
                    div { class: "cc-grid-2", style: "margin-bottom: 10px;",
                        MetricTile { label: "Avg Calories".to_string(), value: format!("{:.0} kcal", rep.avg_calories), hint: Some(format!("{:.0}% target hit", rep.calorie_consistency_pct)) }
                        MetricTile { label: "Avg Protein".to_string(), value: format!("{:.1} g", rep.avg_protein_g), hint: None }
                        MetricTile { label: "Total Walk".to_string(), value: format!("{:.1} km", rep.total_distance_km), hint: Some(format!("{:.0}% walk consistency", rep.walking_consistency_pct)) }
                        MetricTile { label: "Avg Water".to_string(), value: format!("{} ml", rep.avg_water_ml), hint: None }
                    }
                    div { style: "display: flex; gap: 6px; margin-bottom: 8px;",
                        button {
                            class: if *chart_metric.read() == "calories" { "cc-chip cc-chip-active" } else { "cc-chip" },
                            style: "cursor: pointer;",
                            onclick: move |_| chart_metric.set("calories".to_string()),
                            "Calories"
                        }
                        button {
                            class: if *chart_metric.read() == "protein" { "cc-chip cc-chip-active" } else { "cc-chip" },
                            style: "cursor: pointer;",
                            onclick: move |_| chart_metric.set("protein".to_string()),
                            "Protein"
                        }
                        button {
                            class: if *chart_metric.read() == "distance" { "cc-chip cc-chip-active" } else { "cc-chip" },
                            style: "cursor: pointer;",
                            onclick: move |_| chart_metric.set("distance".to_string()),
                            "Walking km"
                        }
                    }
                    {
                        let goal_val = match chart_metric.read().as_str() {
                            "protein" => snap.goals.protein_target_g,
                            "distance" => snap.user.daily_walking_goal_km,
                            _ => snap.goals.calorie_target,
                        };
                        rsx! {
                            DailyMetricBarChart {
                                points: rep.daily_points.clone(),
                                metric: chart_metric.read().clone(),
                                goal: goal_val,
                            }
                        }
                    }
                    p { style: "font-size: 12px; color: var(--cc-text-muted); margin: 8px 0 0 0;",
                        "{rep.summary_message}"
                    }
                }
            }
        }
    }
}
