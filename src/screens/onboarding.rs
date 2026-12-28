use dioxus::prelude::*;

use crate::core::nutrition::{calculate_nutrition_goals, safe_calorie_floor};
use crate::models::{ActivityLevel, BiologicalSex, CookingAvailability, UserProfile};
use crate::state::AppState;

#[component]
pub fn OnboardingScreen(on_complete: EventHandler<()>) -> Element {
    let mut state = use_context::<AppState>();
    let initial = state.snapshot.read().user.clone();

    let mut name = use_signal(move || initial.name.clone());
    let mut age = use_signal(move || initial.age.to_string());
    let mut height_cm = use_signal(move || format!("{:.0}", initial.height_cm));
    let mut current_weight = use_signal(move || format!("{:.1}", initial.current_weight_kg));
    let mut target_weight = use_signal(move || format!("{:.1}", initial.target_weight_kg));
    let mut sex = use_signal(move || initial.biological_sex);
    let mut activity = use_signal(move || initial.activity_level);
    let mut avg_walk = use_signal(move || format!("{:.1}", initial.avg_walking_km));
    let mut ex_freq = use_signal(move || initial.exercise_freq_per_week.to_string());
    let mut strength_freq = use_signal(move || initial.strength_freq_per_week.to_string());
    let mut common_foods = use_signal(move || initial.common_foods.join(", "));
    let mut preferences = use_signal(move || initial.food_preferences.join(", "));
    let mut restrictions = use_signal(move || initial.dietary_restrictions.join(", "));
    let mut cooking = use_signal(move || initial.cooking_availability);
    let mut budget_inr = use_signal(move || format!("{:.0}", initial.daily_food_budget_inr));
    let mut wake_time = use_signal(move || initial.wake_time.clone());
    let mut sleep_time = use_signal(move || initial.sleep_time.clone());
    let mut breakfast_time = use_signal(move || initial.meal_timings.breakfast.clone());
    let mut lunch_time = use_signal(move || initial.meal_timings.lunch.clone());
    let mut dinner_time = use_signal(move || initial.meal_timings.dinner.clone());
    let mut custom_calories = use_signal(|| String::new());
    let mut error_msg = use_signal(|| Option::<String>::None);

    let build_draft = move || -> UserProfile {
        let mut draft = state.snapshot.read().user.clone();
        draft.name = name.read().trim().to_string();
        draft.age = age.read().parse::<u16>().unwrap_or(26).clamp(14, 100);
        draft.height_cm = height_cm.read().parse::<f64>().unwrap_or(170.0).clamp(120.0, 230.0);
        let cw = current_weight.read().parse::<f64>().unwrap_or(75.0).clamp(30.0, 250.0);
        draft.current_weight_kg = cw;
        draft.starting_weight_kg = cw;
        draft.target_weight_kg = target_weight.read().parse::<f64>().unwrap_or(68.0).clamp(30.0, 250.0);
        draft.biological_sex = *sex.read();
        draft.activity_level = *activity.read();
        draft.avg_walking_km = avg_walk.read().parse::<f64>().unwrap_or(4.0).clamp(0.0, 30.0);
        draft.daily_walking_goal_km = draft.avg_walking_km.max(5.0);
        draft.exercise_freq_per_week = ex_freq.read().parse::<u8>().unwrap_or(3).min(14);
        draft.strength_freq_per_week = strength_freq.read().parse::<u8>().unwrap_or(2).min(7);
        draft.cooking_availability = *cooking.read();
        draft.daily_food_budget_inr = budget_inr.read().parse::<f64>().unwrap_or(200.0).clamp(20.0, 5000.0);
        draft.common_foods = split_csv(&common_foods.read());
        draft.food_preferences = split_csv(&preferences.read());
        draft.dietary_restrictions = split_csv(&restrictions.read());
        draft.wake_time = wake_time.read().clone();
        draft.sleep_time = sleep_time.read().clone();
        draft.meal_timings.breakfast = breakfast_time.read().clone();
        draft.meal_timings.lunch = lunch_time.read().clone();
        draft.meal_timings.dinner = dinner_time.read().clone();
        draft
    };

    let preview_profile = build_draft();
    let preview_goals = calculate_nutrition_goals(&preview_profile);
    let floor = safe_calorie_floor(preview_profile.biological_sex);

    rsx! {
        div { class: "cc-content", style: "padding-top: 20px;",
            div {
                h1 { class: "cc-title", "Welcome to Calorie Cup" }
                p { class: "cc-subtitle",
                    "Sustainable fat loss adapted to your real schedule, local foods, and budget."
                }
            }

            if let Some(err) = error_msg.read().as_ref() {
                div { class: "cc-error", "{err}" }
            }

            div { class: "cc-card",
                h3 { style: "margin: 0 0 10px 0; font-size: 15px;", "1. Personal Details" }
                div { style: "display: flex; flex-direction: column; gap: 10px;",
                    div {
                        label { class: "cc-label", "Your Name" }
                        input {
                            class: "cc-input",
                            placeholder: "e.g., Arjun",
                            value: "{name}",
                            oninput: move |e| name.set(e.value()),
                        }
                    }
                    div { class: "cc-grid-2",
                        div {
                            label { class: "cc-label", "Age" }
                            input { class: "cc-input", r#type: "number", value: "{age}", oninput: move |e| age.set(e.value()) }
                        }
                        div {
                            label { class: "cc-label", "Height (cm)" }
                            input { class: "cc-input", r#type: "number", value: "{height_cm}", oninput: move |e| height_cm.set(e.value()) }
                        }
                        div {
                            label { class: "cc-label", "Current Weight (kg)" }
                            input { class: "cc-input", r#type: "number", step: "0.1", value: "{current_weight}", oninput: move |e| current_weight.set(e.value()) }
                        }
                        div {
                            label { class: "cc-label", "Target Weight (kg)" }
                            input { class: "cc-input", r#type: "number", step: "0.1", value: "{target_weight}", oninput: move |e| target_weight.set(e.value()) }
                        }
                    }
                    div {
                        label { class: "cc-label", "Biological Sex (for Mifflin-St Jeor BMR)" }
                        select {
                            class: "cc-select",
                            value: "{sex.read().as_str()}",
                            onchange: move |e| sex.set(BiologicalSex::from_str_lossy(&e.value())),
                            option { value: "male", "Male" }
                            option { value: "female", "Female" }
                            option { value: "other", "Prefer not to say / Midpoint" }
                        }
                    }
                }
            }

            div { class: "cc-card",
                h3 { style: "margin: 0 0 10px 0; font-size: 15px;", "2. Activity & Walking" }
                div { style: "display: flex; flex-direction: column; gap: 10px;",
                    div {
                        label { class: "cc-label", "Activity Level" }
                        select {
                            class: "cc-select",
                            value: "{activity.read().as_str()}",
                            onchange: move |e| activity.set(ActivityLevel::from_str_lossy(&e.value())),
                            option { value: "sedentary", "Sedentary (desk work)" }
                            option { value: "light", "Lightly Active" }
                            option { value: "moderate", "Moderately Active" }
                            option { value: "active", "Active" }
                            option { value: "very_active", "Very Active" }
                        }
                    }
                    div { class: "cc-grid-2",
                        div {
                            label { class: "cc-label", "Avg Daily Walk (km)" }
                            input { class: "cc-input", r#type: "number", step: "0.5", value: "{avg_walk}", oninput: move |e| avg_walk.set(e.value()) }
                        }
                        div {
                            label { class: "cc-label", "Workouts / week" }
                            input { class: "cc-input", r#type: "number", value: "{ex_freq}", oninput: move |e| ex_freq.set(e.value()) }
                        }
                    }
                    div {
                        label { class: "cc-label", "Strength Training Sessions / week" }
                        input { class: "cc-input", r#type: "number", value: "{strength_freq}", oninput: move |e| strength_freq.set(e.value()) }
                    }
                }
            }

            div { class: "cc-card",
                h3 { style: "margin: 0 0 10px 0; font-size: 15px;", "3. Food, Budget & Lifestyle" }
                div { style: "display: flex; flex-direction: column; gap: 10px;",
                    div {
                        label { class: "cc-label", "Common Foods (comma-separated)" }
                        input { class: "cc-input", value: "{common_foods}", oninput: move |e| common_foods.set(e.value()) }
                    }
                    div {
                        label { class: "cc-label", "Preferences & Dietary Restrictions" }
                        input { class: "cc-input", placeholder: "e.g., South Indian, Vegetarian", value: "{preferences}", oninput: move |e| preferences.set(e.value()) }
                        input { class: "cc-input", style: "margin-top: 6px;", placeholder: "Restrictions (e.g., no beef, lactose-free)", value: "{restrictions}", oninput: move |e| restrictions.set(e.value()) }
                    }
                    div { class: "cc-grid-2",
                        div {
                            label { class: "cc-label", "Cooking Access" }
                            select {
                                class: "cc-select",
                                value: "{cooking.read().as_str()}",
                                onchange: move |e| cooking.set(CookingAvailability::from_str_lossy(&e.value())),
                                option { value: "full_kitchen", "Full kitchen" }
                                option { value: "minimal", "Minimal" }
                                option { value: "none", "Cannot cook" }
                            }
                        }
                        div {
                            label { class: "cc-label", "Daily Budget (₹)" }
                            input { class: "cc-input", r#type: "number", value: "{budget_inr}", oninput: move |e| budget_inr.set(e.value()) }
                        }
                    }
                    div { class: "cc-grid-2",
                        div {
                            label { class: "cc-label", "Wake / Sleep" }
                            div { style: "display: flex; gap: 6px;",
                                input { class: "cc-input", value: "{wake_time}", oninput: move |e| wake_time.set(e.value()) }
                                input { class: "cc-input", value: "{sleep_time}", oninput: move |e| sleep_time.set(e.value()) }
                            }
                        }
                        div {
                            label { class: "cc-label", "Typical Meals (B / L / D)" }
                            div { style: "display: flex; gap: 4px;",
                                input { class: "cc-input", style: "padding: 8px;", value: "{breakfast_time}", oninput: move |e| breakfast_time.set(e.value()) }
                                input { class: "cc-input", style: "padding: 8px;", value: "{lunch_time}", oninput: move |e| lunch_time.set(e.value()) }
                                input { class: "cc-input", style: "padding: 8px;", value: "{dinner_time}", oninput: move |e| dinner_time.set(e.value()) }
                            }
                        }
                    }
                }
            }

            div { class: "cc-card-soft",
                h3 { style: "margin: 0 0 8px 0; font-size: 15px; color: var(--cc-primary);",
                    "Your Calculated Metabolic Plan"
                }
                div { class: "cc-grid-2", style: "font-size: 13px;",
                    div { "BMR: ", strong { "{preview_goals.bmr:.0} kcal" } }
                    div { "Est. TDEE: ", strong { "{preview_goals.tdee:.0} kcal" } }
                    div { "Calorie Target: ", strong { "{preview_goals.calorie_target:.0} kcal" } }
                    div { "Protein Target: ", strong { "{preview_goals.protein_target_g:.0} g/day" } }
                }
                p { style: "margin: 8px 0 8px 0; font-size: 12px; color: var(--cc-text-muted);",
                    "Estimated sustainable pace: ~{preview_goals.estimated_weekly_loss_kg:.1} kg/week (safe floor: {floor:.0} kcal)."
                }
                label { class: "cc-label", "Optional Custom Calorie Target (kcal)" }
                input {
                    class: "cc-input",
                    style: "background: var(--cc-surface);",
                    r#type: "number",
                    placeholder: "Leave blank for {preview_goals.calorie_target:.0} kcal",
                    value: "{custom_calories}",
                    oninput: move |e| custom_calories.set(e.value()),
                }
            }

            button {
                class: "cc-btn cc-btn-primary",
                style: "width: 100%; padding: 14px; font-size: 15px;",
                onclick: move |_| {
                    let draft = build_draft();
                    let custom_cal = custom_calories.read().trim().parse::<f64>().ok();
                    match state.svc().save_onboarding_profile(draft, custom_cal) {
                        Ok(_) => {
                            state.refresh();
                            state.notify("Welcome! Your personalized nutrition plan is ready.");
                            on_complete.call(());
                        }
                        Err(e) => {
                            error_msg.set(Some(format!("Could not save profile: {}", e)));
                        }
                    }
                },
                "Save & Start Calorie Cup"
            }
        }
    }
}

fn split_csv(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}
