use dioxus::prelude::*;

use crate::components::navigation::{BottomNavBar, TabRoute};
use crate::screens::ai_coach::AiCoachScreen;
use crate::screens::dashboard::DashboardScreen;
use crate::screens::food_tracker::FoodTrackerScreen;
use crate::screens::onboarding::OnboardingScreen;
use crate::screens::profile::{ProfileScreen, SettingsSubpage};
use crate::screens::progress::ProgressScreen;
use crate::screens::settings::{
    AiSettingsScreen, BudgetSettingsScreen, NotificationSettingsScreen, NutritionSettingsScreen,
};
use crate::state::{init_app_state, AppState};
use crate::theme::app_stylesheet;

#[derive(Routable, Clone, PartialEq)]
pub enum Route {
    #[layout(ShellLayout)]
    #[route("/")]
    Home {},
    #[route("/food")]
    Food {},
    #[route("/coach")]
    Coach {},
    #[route("/progress")]
    Progress {},
    #[route("/profile")]
    Profile {},
    #[route("/settings/notifications")]
    NotificationSettings {},
    #[route("/settings/ai")]
    AiSettings {},
    #[route("/settings/budget")]
    BudgetSettings {},
    #[route("/settings/nutrition")]
    NutritionSettings {},
    #[end_layout]
    #[route("/onboarding")]
    Onboarding {},
}

#[derive(Clone, Copy)]
struct ModalControls {
    show_weight_modal: Signal<bool>,
    show_walk_modal: Signal<bool>,
}

#[component]
pub fn App() -> Element {
    let state_res = use_hook(init_app_state);
    match state_res {
        Ok(app_state) => {
            use_context_provider(|| app_state);
            rsx! { Router::<Route> {} }
        }
        Err(err) => rsx! {
            div {
                style: "padding: 24px; font-family: system-ui, sans-serif; background: #F7F5F0; color: #1F2933; min-height: 100vh;",
                h2 { style: "color: #B85C5C;", "Calorie Cup Startup Error" }
                p { "{err}" }
            }
        },
    }
}

#[component]
fn ShellLayout() -> Element {
    let mut state = use_context::<AppState>();
    let nav = use_navigator();
    let current_route = use_route::<Route>();
    let theme_mode = *state.theme.read();
    let css = app_stylesheet(theme_mode);

    let show_weight_modal = use_signal(|| false);
    let show_walk_modal = use_signal(|| false);
    use_context_provider(|| ModalControls {
        show_weight_modal,
        show_walk_modal,
    });

    let onboarding_done = state.snapshot.read().user.onboarding_completed;
    use_effect(move || {
        if !onboarding_done {
            nav.replace(Route::Onboarding {});
        }
    });

    let active_tab = match current_route {
        Route::Home {} => TabRoute::Home,
        Route::Food {} => TabRoute::Food,
        Route::Coach {} => TabRoute::AiCoach,
        Route::Progress {} => TabRoute::Progress,
        _ => TabRoute::Profile,
    };

    let mut quick_weight = use_signal(|| {
        format!(
            "{:.1}",
            state.snapshot.read().weight_summary.current_weight_kg
        )
    });
    let mut quick_walk_km = use_signal(|| "2.5".to_string());
    let mut quick_walk_min = use_signal(|| "30".to_string());
    let mut show_weight_sig = show_weight_modal;
    let mut show_walk_sig = show_walk_modal;
    let banner = state.banner_message.read().clone();

    rsx! {
        style { "{css}" }
        div { class: "cc-shell",
            if let Some(msg) = banner {
                div { style: "padding: 12px 16px 0 16px;",
                    div { class: "cc-banner cc-row",
                        span { "{msg}" }
                        button {
                            class: "cc-btn cc-btn-outline",
                            style: "padding: 2px 8px; font-size: 11px;",
                            onclick: move |_| state.clear_banner(),
                            "Dismiss"
                        }
                    }
                }
            }

            Outlet::<Route> {}

            if *show_weight_sig.read() {
                div {
                    style: "position: fixed; inset: 0; background: rgba(0,0,0,0.45); display: flex; align-items: center; justify-content: center; padding: 16px; z-index: 60;",
                    div { class: "cc-card", style: "width: 100%; max-width: 380px;",
                        h3 { style: "margin: 0 0 10px 0;", "Quick Weight Update" }
                        label { class: "cc-label", "Weight (kg)" }
                        input {
                            class: "cc-input",
                            r#type: "number",
                            step: "0.1",
                            value: "{quick_weight}",
                            oninput: move |e| quick_weight.set(e.value()),
                        }
                        div { class: "cc-row", style: "margin-top: 12px;",
                            button {
                                class: "cc-btn cc-btn-outline",
                                onclick: move |_| show_weight_sig.set(false),
                                "Cancel"
                            }
                            button {
                                class: "cc-btn cc-btn-primary",
                                onclick: move |_| {
                                    if let Ok(w) = quick_weight.read().parse::<f64>() {
                                        let _ = state.svc().log_weight(w, None);
                                        state.refresh();
                                        state.notify(format!("Saved weight {:.1} kg.", w));
                                    }
                                    show_weight_sig.set(false);
                                },
                                "Save"
                            }
                        }
                    }
                }
            }

            if *show_walk_sig.read() {
                div {
                    style: "position: fixed; inset: 0; background: rgba(0,0,0,0.45); display: flex; align-items: center; justify-content: center; padding: 16px; z-index: 60;",
                    div { class: "cc-card", style: "width: 100%; max-width: 380px;",
                        h3 { style: "margin: 0 0 10px 0;", "Log Walking / Activity" }
                        div { class: "cc-grid-2",
                            div {
                                label { class: "cc-label", "Distance (km)" }
                                input { class: "cc-input", r#type: "number", step: "0.1", value: "{quick_walk_km}", oninput: move |e| quick_walk_km.set(e.value()) }
                            }
                            div {
                                label { class: "cc-label", "Duration (min)" }
                                input { class: "cc-input", r#type: "number", value: "{quick_walk_min}", oninput: move |e| quick_walk_min.set(e.value()) }
                            }
                        }
                        div { class: "cc-row", style: "margin-top: 12px;",
                            button {
                                class: "cc-btn cc-btn-outline",
                                onclick: move |_| show_walk_sig.set(false),
                                "Cancel"
                            }
                            button {
                                class: "cc-btn cc-btn-primary",
                                onclick: move |_| {
                                    let km = quick_walk_km.read().parse::<f64>().unwrap_or(0.0);
                                    let min = quick_walk_min.read().parse::<u32>().unwrap_or(0);
                                    let steps = (km / 0.00075).round() as u32;
                                    let _ = state.svc().log_manual_activity(steps, km, min);
                                    state.refresh();
                                    state.notify(format!("Logged {:.1} km walk ({} steps).", km, steps));
                                    show_walk_sig.set(false);
                                },
                                "Save"
                            }
                        }
                    }
                }
            }

            BottomNavBar {
                active: active_tab,
                on_select: move |tab| {
                    let target = match tab {
                        TabRoute::Home => Route::Home {},
                        TabRoute::Food => Route::Food {},
                        TabRoute::AiCoach => Route::Coach {},
                        TabRoute::Progress => Route::Progress {},
                        TabRoute::Profile => Route::Profile {},
                    };
                    nav.replace(target);
                },
            }
        }
    }
}

#[component]
fn Home() -> Element {
    let nav = use_navigator();
    let mut modals = use_context::<ModalControls>();
    rsx! {
        DashboardScreen {
            on_navigate_tab: move |tab| {
                let target = match tab {
                    TabRoute::Home => Route::Home {},
                    TabRoute::Food => Route::Food {},
                    TabRoute::AiCoach => Route::Coach {},
                    TabRoute::Progress => Route::Progress {},
                    TabRoute::Profile => Route::Profile {},
                };
                nav.replace(target);
            },
            on_open_weight_modal: move |_| modals.show_weight_modal.set(true),
            on_open_walk_modal: move |_| modals.show_walk_modal.set(true),
        }
    }
}

#[component]
fn Food() -> Element {
    rsx! { FoodTrackerScreen {} }
}

#[component]
fn Coach() -> Element {
    let nav = use_navigator();
    rsx! {
        AiCoachScreen {
            on_open_ai_settings: move |_| {
                nav.push(Route::AiSettings {});
            }
        }
    }
}

#[component]
fn Progress() -> Element {
    rsx! { ProgressScreen {} }
}

#[component]
fn Profile() -> Element {
    let nav = use_navigator();
    rsx! {
        ProfileScreen {
            on_open_subpage: move |sub| match sub {
                SettingsSubpage::None => {}
                SettingsSubpage::Notifications => {
                    nav.push(Route::NotificationSettings {});
                }
                SettingsSubpage::Ai => {
                    nav.push(Route::AiSettings {});
                }
                SettingsSubpage::Budget => {
                    nav.push(Route::BudgetSettings {});
                }
                SettingsSubpage::Nutrition => {
                    nav.push(Route::NutritionSettings {});
                }
            },
            on_reopen_onboarding: move |_| {
                nav.push(Route::Onboarding {});
            },
        }
    }
}

#[component]
fn NotificationSettings() -> Element {
    let nav = use_navigator();
    rsx! {
        NotificationSettingsScreen {
            on_back: move |_| { nav.replace(Route::Profile {}); }
        }
    }
}

#[component]
fn AiSettings() -> Element {
    let nav = use_navigator();
    rsx! {
        AiSettingsScreen {
            on_back: move |_| { nav.replace(Route::Profile {}); }
        }
    }
}

#[component]
fn BudgetSettings() -> Element {
    let nav = use_navigator();
    rsx! {
        BudgetSettingsScreen {
            on_back: move |_| { nav.replace(Route::Profile {}); }
        }
    }
}

#[component]
fn NutritionSettings() -> Element {
    let nav = use_navigator();
    rsx! {
        NutritionSettingsScreen {
            on_back: move |_| { nav.replace(Route::Profile {}); }
        }
    }
}

#[component]
fn Onboarding() -> Element {
    let state = use_context::<AppState>();
    let nav = use_navigator();
    let css = app_stylesheet(*state.theme.read());
    rsx! {
        style { "{css}" }
        div { class: "cc-shell", style: "padding-bottom: 24px;",
            OnboardingScreen {
                on_complete: move |_| {
                    nav.replace(Route::Home {});
                }
            }
        }
    }
}
