use dioxus::prelude::*;

use crate::components::common::SectionHeader;
use crate::components::food::FoodEstimateReviewCard;
use crate::models::{BudgetMealOption, CookingAvailability, FoodItem, FoodSource, MealType};
use crate::state::AppState;

const STICKER_INDIAN_MEAL: Asset = asset!("/assets/images/sticker_indian_meal.svg");

#[component]
pub fn FoodTrackerScreen() -> Element {
    let mut state = use_context::<AppState>();
    let snap = state.snapshot.read().clone();

    let mut nl_input = use_signal(String::new);
    let mut analyzing = use_signal(|| false);
    let mut search_query = use_signal(String::new);
    let mut selected_meal_type = use_signal(|| MealType::Lunch);

    // Budget Meal Planner state
    let remaining_budget_default =
        (snap.user.daily_food_budget_inr - snap.nutrition.total_cost_inr).max(0.0);
    let mut budget_input = use_signal(move || format!("{:.0}", remaining_budget_default));
    let mut cooking_choice = use_signal(move || snap.user.cooking_availability);
    let mut ingredients_input = use_signal(String::new);
    let mut budget_options = use_signal(Vec::<BudgetMealOption>::new);
    let mut planning_budget = use_signal(|| false);

    // Custom Food form
    let mut show_custom_form = use_signal(|| false);
    let mut custom_name = use_signal(String::new);
    let mut custom_unit = use_signal(|| "serving".to_string());
    let mut custom_cal = use_signal(|| "150".to_string());
    let mut custom_pro = use_signal(|| "6".to_string());
    let mut custom_carb = use_signal(|| "20".to_string());
    let mut custom_fat = use_signal(|| "4".to_string());
    let mut custom_price = use_signal(|| "30".to_string());

    let foods = state
        .svc()
        .search_foods(&search_query.read())
        .unwrap_or_default();

    let pending_opt = state.pending_estimate.read().clone();

    rsx! {
        div { class: "cc-row", style: "padding-right: 16px;",
            SectionHeader {
                title: "Food & Budget".to_string(),
                subtitle: Some(format!(
                    "Logged {:.0} kcal • Budget left ₹{:.0}",
                    snap.nutrition.consumed.calories,
                    (snap.user.daily_food_budget_inr - snap.nutrition.total_cost_inr).max(0.0)
                )),
            }
            img {
                src: STICKER_INDIAN_MEAL,
                alt: "Indian Meal Sticker",
                class: "cc-sticker cc-sticker-float",
            }
        }

        div { class: "cc-content",
            // Natural Language AI Food Logger
            div { class: "cc-card",
                div { style: "font-size: 14px; font-weight: 700; margin-bottom: 6px;",
                    "Natural-Language Meal Log"
                }
                p { style: "font-size: 12px; color: var(--cc-text-muted); margin: 0 0 8px 0;",
                    "Try: \"I ate 3 dosa and tomato chutney\" or \"Had 2 boiled eggs and rice\". Works online with AI and offline via Indian food catalog."
                }
                textarea {
                    class: "cc-textarea",
                    rows: "2",
                    placeholder: "Describe what you ate...",
                    value: "{nl_input}",
                    oninput: move |e| nl_input.set(e.value()),
                }
                div { class: "cc-row", style: "margin-top: 8px;",
                    span { style: "font-size: 11px; color: var(--cc-text-muted);",
                        "Always asks for your confirmation before saving."
                    }
                    button {
                        class: "cc-btn cc-btn-primary",
                        disabled: *analyzing.read() || nl_input.read().trim().is_empty(),
                        onclick: move |_| {
                            let text = nl_input.read().trim().to_string();
                            if text.is_empty() {
                                return;
                            }
                            analyzing.set(true);
                            let svc = state.svc();
                            spawn(async move {
                                match svc.analyze_natural_food(&text).await {
                                    Ok((pending, used_ai)) => {
                                        state.pending_estimate.set(Some(pending));
                                        if used_ai {
                                            state.notify("AI parsed your meal. Review and confirm below.");
                                        } else {
                                            state.notify("Estimated offline from local food catalog. Review and confirm.");
                                        }
                                    }
                                    Err(e) => {
                                        state.notify(format!("Food parse error: {}", e));
                                    }
                                }
                                analyzing.set(false);
                            });
                        },
                        if *analyzing.read() { "Analyzing..." } else { "Estimate Meal" }
                    }
                }
            }

            if let Some(pending) = pending_opt {
                FoodEstimateReviewCard {
                    pending,
                    on_discard: move |_| {
                        state.pending_estimate.set(None);
                    },
                    on_confirm: move |(est_id, mt, items, raw): (
                        String,
                        MealType,
                        Vec<crate::models::AiFoodItemEstimate>,
                        String,
                    )| {
                        match state.svc().confirm_pending_food_estimate(&est_id, mt, &items, &raw) {
                            Ok(_) => {
                                state.pending_estimate.set(None);
                                nl_input.set(String::new());
                                state.refresh();
                                state.notify("Meal confirmed and saved to SQLite.");
                            }
                            Err(e) => {
                                state.notify(format!("Failed to save meal: {}", e));
                            }
                        }
                    }
                }
            }

            // Budget-Aware Meal Planner
            div { class: "cc-card",
                div { style: "font-size: 14px; font-weight: 700; margin-bottom: 8px;",
                    "Budget-Aware Meal Suggestions"
                }
                div { class: "cc-grid-2", style: "margin-bottom: 8px;",
                    div {
                        label { class: "cc-label", "Remaining Budget (₹)" }
                        input {
                            class: "cc-input",
                            r#type: "number",
                            value: "{budget_input}",
                            oninput: move |e| budget_input.set(e.value()),
                        }
                    }
                    div {
                        label { class: "cc-label", "Cooking Today?" }
                        select {
                            class: "cc-select",
                            value: "{cooking_choice.read().as_str()}",
                            onchange: move |e| cooking_choice.set(CookingAvailability::from_str_lossy(&e.value())),
                            option { value: "none", "Cannot cook today" }
                            option { value: "minimal", "Minimal cooking" }
                            option { value: "full_kitchen", "Full kitchen" }
                        }
                    }
                }
                input {
                    class: "cc-input",
                    style: "margin-bottom: 8px;",
                    placeholder: "Available ingredients (optional, e.g. eggs, curd, banana)",
                    value: "{ingredients_input}",
                    oninput: move |e| ingredients_input.set(e.value()),
                }
                button {
                    class: "cc-btn cc-btn-soft",
                    style: "width: 100%;",
                    disabled: *planning_budget.read(),
                    onclick: move |_| {
                        planning_budget.set(true);
                        let b = budget_input.read().parse::<f64>().unwrap_or(50.0).max(0.0);
                        let cook = *cooking_choice.read();
                        let ing: Vec<String> = ingredients_input
                            .read()
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        let svc = state.svc();
                        spawn(async move {
                            match svc.generate_budget_recommendations(b, cook, &ing, true).await {
                                Ok((opts, used_ai)) => {
                                    budget_options.set(opts);
                                    if used_ai {
                                        state.notify("AI budget meal recommendations ready.");
                                    }
                                }
                                Err(e) => state.notify(format!("Planner error: {}", e)),
                            }
                            planning_budget.set(false);
                        });
                    },
                    if *planning_budget.read() { "Finding affordable options..." } else { "Recommend Budget Meals" }
                }

                if !budget_options.read().is_empty() {
                    div { style: "display: flex; flex-direction: column; gap: 8px; margin-top: 10px;",
                        for opt in budget_options.read().iter().cloned() {
                            div {
                                style: "background: var(--cc-surface-muted); border-radius: 14px; padding: 10px;",
                                div { class: "cc-row",
                                    strong { style: "font-size: 13px;", "{opt.title}" }
                                    span { class: "cc-chip", "₹{opt.total_cost_inr:.0} • {opt.total_calories:.0} kcal" }
                                }
                                div { style: "font-size: 12px; color: var(--cc-text-muted); margin: 4px 0 8px 0;",
                                    "Protein {opt.total_protein_g:.1}g • {opt.rationale}"
                                }
                                button {
                                    class: "cc-btn cc-btn-primary",
                                    style: "padding: 6px 12px; font-size: 12px;",
                                    onclick: move |_| {
                                        let mt = *selected_meal_type.read();
                                        if let Err(e) = state.svc().log_budget_option(&opt, mt) {
                                            state.notify(format!("Error logging option: {}", e));
                                        } else {
                                            state.refresh();
                                            state.notify("Added budget meal to your diary.");
                                        }
                                    },
                                    "Add to {selected_meal_type.read().label()}"
                                }
                            }
                        }
                    }
                }
            }

            // Local Indian Food Catalog Search & Custom Food
            div { class: "cc-card",
                div { class: "cc-row", style: "margin-bottom: 8px;",
                    span { style: "font-size: 14px; font-weight: 700;", "Food Search & Quick Add" }
                    button {
                        class: "cc-btn cc-btn-outline",
                        style: "padding: 5px 10px; font-size: 12px;",
                        onclick: move |_| {
                            let cur = *show_custom_form.read();
                            show_custom_form.set(!cur);
                        },
                        if *show_custom_form.read() { "Close Custom" } else { "+ Custom Food" }
                    }
                }

                div { class: "cc-grid-4", style: "margin-bottom: 8px;",
                    for mt in MealType::all() {
                        button {
                            class: if *selected_meal_type.read() == mt { "cc-chip cc-chip-active" } else { "cc-chip" },
                            style: "justify-content: center; cursor: pointer;",
                            onclick: move |_| selected_meal_type.set(mt),
                            "{mt.label()}"
                        }
                    }
                }

                if *show_custom_form.read() {
                    div {
                        style: "background: var(--cc-surface-muted); border-radius: 14px; padding: 12px; margin-bottom: 10px; display: flex; flex-direction: column; gap: 8px;",
                        input { class: "cc-input", placeholder: "Food name (e.g., Ragi Mudde)", value: "{custom_name}", oninput: move |e| custom_name.set(e.value()) }
                        div { class: "cc-grid-2",
                            input { class: "cc-input", placeholder: "Unit (piece/bowl)", value: "{custom_unit}", oninput: move |e| custom_unit.set(e.value()) }
                            input { class: "cc-input", r#type: "number", placeholder: "Calories", value: "{custom_cal}", oninput: move |e| custom_cal.set(e.value()) }
                            input { class: "cc-input", r#type: "number", placeholder: "Protein (g)", value: "{custom_pro}", oninput: move |e| custom_pro.set(e.value()) }
                            input { class: "cc-input", r#type: "number", placeholder: "Carbs (g)", value: "{custom_carb}", oninput: move |e| custom_carb.set(e.value()) }
                            input { class: "cc-input", r#type: "number", placeholder: "Fat (g)", value: "{custom_fat}", oninput: move |e| custom_fat.set(e.value()) }
                            input { class: "cc-input", r#type: "number", placeholder: "Price (₹)", value: "{custom_price}", oninput: move |e| custom_price.set(e.value()) }
                        }
                        button {
                            class: "cc-btn cc-btn-primary",
                            onclick: move |_| {
                                let name_v = custom_name.read().trim().to_string();
                                if name_v.is_empty() {
                                    return;
                                }
                                let item = FoodItem {
                                    id: String::new(),
                                    name: name_v,
                                    aliases: vec![],
                                    category: "custom".to_string(),
                                    serving_unit: custom_unit.read().trim().to_string(),
                                    serving_grams: 100.0,
                                    calories: custom_cal.read().parse().unwrap_or(150.0),
                                    protein_g: custom_pro.read().parse().unwrap_or(5.0),
                                    carbs_g: custom_carb.read().parse().unwrap_or(20.0),
                                    fat_g: custom_fat.read().parse().unwrap_or(4.0),
                                    fiber_g: 2.0,
                                    estimated_price_inr: custom_price.read().parse().unwrap_or(20.0),
                                    is_indian_staple: true,
                                    requires_cooking: false,
                                    is_vegetarian: true,
                                    source: FoodSource::Custom,
                                    created_at: String::new(),
                                };
                                match state.svc().add_custom_food(item) {
                                    Ok(saved) => {
                                        let _ = state.svc().log_catalog_food(&saved, 1.0, *selected_meal_type.read());
                                        custom_name.set(String::new());
                                        show_custom_form.set(false);
                                        state.refresh();
                                        state.notify("Custom food saved and logged.");
                                    }
                                    Err(e) => state.notify(format!("Error saving custom food: {}", e)),
                                }
                            },
                            "Save & Log Custom Food"
                        }
                    }
                }

                input {
                    class: "cc-input",
                    placeholder: "Search dosa, idli, chapathi, egg, rice, dal...",
                    value: "{search_query}",
                    oninput: move |e| search_query.set(e.value()),
                }

                div { style: "display: flex; flex-direction: column; gap: 8px; margin-top: 10px; max-height: 300px; overflow-y: auto;",
                    for food in foods.into_iter().take(20) {
                        div {
                            class: "cc-row",
                            style: "padding: 8px 10px; background: var(--cc-surface-muted); border-radius: 12px;",
                            div {
                                div { style: "font-size: 13px; font-weight: 600;", "{food.name}" }
                                div { style: "font-size: 11px; color: var(--cc-text-muted);",
                                    "1 {food.serving_unit} • {food.calories:.0} kcal • P:{food.protein_g:.1}g • ₹{food.estimated_price_inr:.0}"
                                }
                            }
                            button {
                                class: "cc-btn cc-btn-primary",
                                style: "padding: 6px 12px; font-size: 12px;",
                                onclick: move |_| {
                                    match state.svc().log_catalog_food(&food, 1.0, *selected_meal_type.read()) {
                                        Ok(_) => {
                                            state.refresh();
                                            state.notify(format!("Logged 1 {} of {}.", food.serving_unit, food.name));
                                        }
                                        Err(e) => state.notify(format!("Log error: {}", e)),
                                    }
                                },
                                "+1"
                            }
                        }
                    }
                }
            }

            // Today's Meal History
            div { class: "cc-card",
                div { style: "font-size: 14px; font-weight: 700; margin-bottom: 8px;", "Today's Meal History" }
                if snap.today_meals.is_empty() {
                    p { style: "font-size: 13px; color: var(--cc-text-muted); margin: 0;",
                        "No meals logged yet today. Skip breakfast or irregular timings? That's okay — log whenever you eat."
                    }
                } else {
                    div { style: "display: flex; flex-direction: column; gap: 8px;",
                        for m in snap.today_meals.iter().cloned() {
                            div {
                                style: "background: var(--cc-surface-muted); border-radius: 14px; padding: 10px;",
                                div { class: "cc-row",
                                    strong { style: "font-size: 13px;", "{m.meal.meal_type.label()}" }
                                    div { style: "display: flex; align-items: center; gap: 8px;",
                                        span { style: "font-size: 12px; font-weight: 700;", "{m.meal.total_calories:.0} kcal" }
                                        button {
                                            class: "cc-btn cc-btn-danger",
                                            style: "padding: 3px 8px; font-size: 11px;",
                                            onclick: move |_| {
                                                let _ = state.svc().delete_meal(&m.meal.id);
                                                state.refresh();
                                            },
                                            "Delete"
                                        }
                                    }
                                }
                                for item in m.items.iter() {
                                    div { style: "font-size: 12px; color: var(--cc-text-muted); margin-top: 3px;",
                                        "• {item.name} ({item.quantity:.1} {item.unit}) — {item.calories:.0} kcal, P:{item.protein_g:.1}g"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
