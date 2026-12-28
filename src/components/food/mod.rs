use dioxus::prelude::*;

use crate::models::{AiFoodItemEstimate, MealType, PendingFoodEstimate};

#[component]
pub fn FoodEstimateReviewCard(
    pending: PendingFoodEstimate,
    on_confirm: EventHandler<(String, MealType, Vec<AiFoodItemEstimate>, String)>,
    on_discard: EventHandler<()>,
) -> Element {
    let initial_meal = MealType::from_str_lossy(&pending.response.meal_type);
    let mut meal_type = use_signal(move || initial_meal);
    let mut items = use_signal(move || pending.response.foods.clone());

    let total_kcal: f64 = items.read().iter().map(|i| i.calories).sum();
    let total_pro: f64 = items.read().iter().map(|i| i.protein).sum();

    rsx! {
        div { class: "cc-card", style: "border-color: var(--cc-primary);",
            div { class: "cc-row", style: "margin-bottom: 8px;",
                div {
                    div { style: "font-size: 15px; font-weight: 700;", "Confirm Parsed Meal" }
                    div { style: "font-size: 12px; color: var(--cc-text-muted);",
                        "Source: {pending.provider} • Confidence: {pending.response.confidence}"
                    }
                }
                span { class: "cc-chip cc-chip-active", "{total_kcal:.0} kcal" }
            }

            if !pending.response.clarification_questions.is_empty() {
                div { class: "cc-banner", style: "margin-bottom: 10px;",
                    for q in pending.response.clarification_questions.iter() {
                        div { "• {q}" }
                    }
                }
            }

            div { style: "margin-bottom: 10px;",
                label { class: "cc-label", "Meal Slot" }
                div { class: "cc-grid-4",
                    for mt in MealType::all() {
                        button {
                            class: if *meal_type.read() == mt { "cc-chip cc-chip-active" } else { "cc-chip" },
                            style: "justify-content: center; cursor: pointer;",
                            onclick: move |_| meal_type.set(mt),
                            "{mt.label()}"
                        }
                    }
                }
            }

            div { style: "display: flex; flex-direction: column; gap: 10px; margin-bottom: 12px;",
                for (idx, item) in items.read().iter().enumerate() {
                    div {
                        style: "background: var(--cc-surface-muted); border-radius: 14px; padding: 10px;",
                        div { class: "cc-row", style: "margin-bottom: 6px;",
                            strong { style: "font-size: 14px;", "{item.name}" }
                            span { style: "font-size: 12px; color: var(--cc-text-muted);", "{item.unit}" }
                        }
                        div { class: "cc-grid-2",
                            div {
                                label { class: "cc-label", "Qty" }
                                input {
                                    class: "cc-input",
                                    r#type: "number",
                                    step: "0.5",
                                    value: "{item.quantity}",
                                    oninput: move |e| {
                                        if let Ok(new_q) = e.value().parse::<f64>() {
                                            let mut list = items.write();
                                            if let Some(target) = list.get_mut(idx) {
                                                let old_q = target.quantity.max(0.1);
                                                let ratio = new_q.max(0.1) / old_q;
                                                target.quantity = new_q.max(0.1);
                                                target.calories = (target.calories * ratio).round();
                                                target.protein = ((target.protein * ratio) * 10.0).round() / 10.0;
                                                target.carbohydrates = ((target.carbohydrates * ratio) * 10.0).round() / 10.0;
                                                target.fat = ((target.fat * ratio) * 10.0).round() / 10.0;
                                                target.fiber = ((target.fiber * ratio) * 10.0).round() / 10.0;
                                            }
                                        }
                                    }
                                }
                            }
                            div {
                                label { class: "cc-label", "Calories" }
                                input {
                                    class: "cc-input",
                                    r#type: "number",
                                    value: "{item.calories}",
                                    oninput: move |e| {
                                        if let Ok(kcal) = e.value().parse::<f64>() {
                                            if let Some(target) = items.write().get_mut(idx) {
                                                target.calories = kcal.max(0.0);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { style: "font-size: 11px; color: var(--cc-text-muted); margin-top: 6px;",
                            "P: {item.protein:.1}g • C: {item.carbohydrates:.1}g • F: {item.fat:.1}g"
                        }
                    }
                }
            }

            div { class: "cc-row",
                span { style: "font-size: 13px; color: var(--cc-text-muted);",
                    "Total Protein: {total_pro:.1}g"
                }
                div { style: "display: flex; gap: 8px;",
                    button {
                        class: "cc-btn cc-btn-outline",
                        onclick: move |_| on_discard.call(()),
                        "Discard"
                    }
                    button {
                        class: "cc-btn cc-btn-primary",
                        onclick: move |_| {
                            on_confirm.call((
                                pending.id.clone(),
                                *meal_type.read(),
                                items.read().clone(),
                                pending.raw_input.clone(),
                            ));
                        },
                        "Confirm & Save"
                    }
                }
            }
        }
    }
}
