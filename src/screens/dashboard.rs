use dioxus::prelude::*;

use crate::components::common::SectionHeader;
use crate::components::dashboard::{
    ActivityHydrationCard, AiInsightCard, CalorieSummaryCard, MacroSummaryCard, MealSummaryCard,
};
use crate::components::navigation::TabRoute;
use crate::state::AppState;

const STICKER_CUP_CHEER: Asset = asset!("/assets/images/sticker_cup_cheer.png");

#[component]
pub fn DashboardScreen(
    on_navigate_tab: EventHandler<TabRoute>,
    on_open_weight_modal: EventHandler<()>,
    on_open_walk_modal: EventHandler<()>,
) -> Element {
    let mut state = use_context::<AppState>();
    let snap = state.snapshot.read().clone();

    let greeting = if snap.user.name.trim().is_empty() {
        "Today's Cup".to_string()
    } else {
        format!("Hi, {}", snap.user.name)
    };

    rsx! {
        div { class: "cc-row", style: "padding-right: 16px;",
            SectionHeader {
                title: greeting,
                subtitle: Some(format!(
                    "{} • Target {:.1} kg",
                    snap.nutrition.date, snap.user.target_weight_kg
                )),
            }
            img {
                src: STICKER_CUP_CHEER,
                alt: "Calorie Cup Mascot",
                class: "cc-sticker cc-sticker-float",
            }
        }

        div { class: "cc-content",
            CalorieSummaryCard { nutrition: snap.nutrition.clone() }

            div { class: "cc-card",
                div { style: "font-size: 13px; font-weight: 700; margin-bottom: 8px;", "Quick Actions" }
                div { style: "display: flex; flex-wrap: wrap; gap: 8px;",
                    button {
                        class: "cc-btn cc-btn-primary",
                        onclick: move |_| on_navigate_tab.call(TabRoute::Food),
                        "+ Log Food"
                    }
                    button {
                        class: "cc-btn cc-btn-soft",
                        onclick: move |_| {
                            if let Err(e) = state.svc().log_water(250) {
                                state.notify(format!("Water log error: {}", e));
                            } else {
                                state.refresh();
                                state.notify("Added +250 ml water.");
                            }
                        },
                        "+250ml Water"
                    }
                    button {
                        class: "cc-btn cc-btn-outline",
                        onclick: move |_| on_open_weight_modal.call(()),
                        "Update Weight"
                    }
                    button {
                        class: "cc-btn cc-btn-outline",
                        onclick: move |_| on_open_walk_modal.call(()),
                        "Log Walk"
                    }
                    button {
                        class: "cc-btn cc-btn-outline",
                        onclick: move |_| on_navigate_tab.call(TabRoute::AiCoach),
                        "Ask AI"
                    }
                }
            }

            AiInsightCard {
                insight: snap.daily_insight.clone(),
                on_ask_ai: move |_| on_navigate_tab.call(TabRoute::AiCoach),
            }

            MacroSummaryCard {
                nutrition: snap.nutrition.clone(),
                goals: snap.goals.clone(),
            }

            ActivityHydrationCard {
                activity: snap.activity.clone(),
                hydration: snap.hydration.clone(),
            }

            MealSummaryCard {
                nutrition: snap.nutrition.clone(),
                on_open_food: move |_| on_navigate_tab.call(TabRoute::Food),
            }
        }
    }
}
