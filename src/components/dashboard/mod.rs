use dioxus::prelude::*;

use crate::components::charts::CalorieProgressRing;
use crate::components::common::{MacroBar, MetricTile};
use crate::models::{DailyActivitySummary, DailyHydrationSummary, DailyNutritionSummary, NutritionGoals};

#[component]
pub fn CalorieSummaryCard(nutrition: DailyNutritionSummary) -> Element {
    rsx! {
        div { class: "cc-card",
            div { class: "cc-row", style: "margin-bottom: 10px;",
                span { style: "font-size: 14px; font-weight: 700;", "Calorie Summary" }
                span { class: "cc-chip", "Spent ₹{nutrition.total_cost_inr:.0}" }
            }
            CalorieProgressRing {
                consumed: nutrition.consumed.calories,
                target: nutrition.target_calories,
                remaining: nutrition.remaining_calories,
                activity_kcal: nutrition.activity_expenditure_kcal,
            }
        }
    }
}

#[component]
pub fn MacroSummaryCard(nutrition: DailyNutritionSummary, goals: NutritionGoals) -> Element {
    rsx! {
        div { class: "cc-card",
            div { style: "font-size: 14px; font-weight: 700; margin-bottom: 10px;", "Nutrition" }
            div { style: "display: flex; flex-direction: column; gap: 10px;",
                MacroBar {
                    label: "Protein".to_string(),
                    current: nutrition.consumed.protein_g,
                    target: goals.protein_target_g,
                    unit: "g".to_string(),
                }
                MacroBar {
                    label: "Carbohydrates".to_string(),
                    current: nutrition.consumed.carbs_g,
                    target: goals.carbs_target_g,
                    unit: "g".to_string(),
                }
                MacroBar {
                    label: "Fat".to_string(),
                    current: nutrition.consumed.fat_g,
                    target: goals.fat_target_g,
                    unit: "g".to_string(),
                }
                MacroBar {
                    label: "Fiber".to_string(),
                    current: nutrition.consumed.fiber_g,
                    target: goals.fiber_target_g,
                    unit: "g".to_string(),
                }
            }
        }
    }
}

#[component]
pub fn ActivityHydrationCard(
    activity: DailyActivitySummary,
    hydration: DailyHydrationSummary,
) -> Element {
    rsx! {
        div { class: "cc-card",
            div { class: "cc-row", style: "margin-bottom: 10px;",
                span { style: "font-size: 14px; font-weight: 700;", "Movement & Hydration" }
                span { class: "cc-chip",
                    if activity.health_connect_synced { "Health Connect" } else { "Local Log" }
                }
            }
            div { class: "cc-grid-2",
                MetricTile {
                    label: "Steps".to_string(),
                    value: format!("{}", activity.steps),
                    hint: Some(format!("{:.0}% of walk goal", activity.goal_completion_pct)),
                }
                MetricTile {
                    label: "Walking".to_string(),
                    value: format!("{:.2} km", activity.distance_km),
                    hint: Some(format!("Goal {:.1} km", activity.walking_goal_km)),
                }
                MetricTile {
                    label: "Exercise".to_string(),
                    value: format!("{} min", activity.exercise_minutes),
                    hint: Some(format!("{:.0} active kcal", activity.active_calories_kcal)),
                }
                MetricTile {
                    label: "Water".to_string(),
                    value: format!("{} ml", hydration.consumed_ml),
                    hint: Some(format!("Goal {} ml", hydration.goal_ml)),
                }
            }
        }
    }
}

#[component]
pub fn MealSummaryCard(nutrition: DailyNutritionSummary, on_open_food: EventHandler<()>) -> Element {
    rsx! {
        div { class: "cc-card",
            div { class: "cc-row", style: "margin-bottom: 10px;",
                span { style: "font-size: 14px; font-weight: 700;", "Meals Today" }
                button {
                    class: "cc-btn cc-btn-soft",
                    style: "padding: 6px 12px; font-size: 12px;",
                    onclick: move |_| on_open_food.call(()),
                    "+ Log Meal"
                }
            }
            div { class: "cc-grid-2",
                MetricTile { label: "Breakfast".to_string(), value: format!("{:.0} kcal", nutrition.meals.breakfast_kcal), hint: None }
                MetricTile { label: "Lunch".to_string(), value: format!("{:.0} kcal", nutrition.meals.lunch_kcal), hint: None }
                MetricTile { label: "Evening Snacks".to_string(), value: format!("{:.0} kcal", nutrition.meals.evening_snack_kcal), hint: None }
                MetricTile { label: "Dinner".to_string(), value: format!("{:.0} kcal", nutrition.meals.dinner_kcal), hint: None }
            }
        }
    }
}

#[component]
pub fn AiInsightCard(insight: String, on_ask_ai: EventHandler<()>) -> Element {
    rsx! {
        div { class: "cc-card-soft",
            div { class: "cc-row", style: "margin-bottom: 6px;",
                span { style: "font-size: 13px; font-weight: 700; color: var(--cc-primary);", "Calorie Cup Insight" }
                button {
                    class: "cc-btn cc-btn-outline",
                    style: "padding: 4px 10px; font-size: 11px; background: var(--cc-surface);",
                    onclick: move |_| on_ask_ai.call(()),
                    "Ask AI"
                }
            }
            p { style: "margin: 0; font-size: 13px; line-height: 1.5;", "{insight}" }
        }
    }
}
