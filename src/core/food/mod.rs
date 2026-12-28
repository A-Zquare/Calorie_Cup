pub mod seed;

pub use seed::seed_foods;

use crate::models::{
    AiFoodEstimateResponse, AiFoodItemEstimate, FoodItem, MealFoodItem, MealType,
};
use crate::utils::round1;

pub fn scale_food_to_meal_item(food: &FoodItem, quantity: f64, unit_override: Option<&str>) -> MealFoodItem {
    let q = quantity.max(0.1);
    MealFoodItem {
        id: uuid::Uuid::new_v4().to_string(),
        meal_log_id: String::new(),
        food_item_id: Some(food.id.clone()),
        name: food.name.clone(),
        quantity: round1(q),
        unit: unit_override
            .map(|u| u.to_string())
            .unwrap_or_else(|| food.serving_unit.clone()),
        calories: round1(food.calories * q),
        protein_g: round1(food.protein_g * q),
        carbs_g: round1(food.carbs_g * q),
        fat_g: round1(food.fat_g * q),
        fiber_g: round1(food.fiber_g * q),
        cost_inr: round1(food.estimated_price_inr * q),
    }
}

pub fn infer_meal_type_from_text(text: &str) -> MealType {
    let lower = text.to_lowercase();
    if lower.contains("breakfast") || lower.contains("morning") {
        MealType::Breakfast
    } else if lower.contains("lunch") || lower.contains("afternoon") {
        MealType::Lunch
    } else if lower.contains("snack") || lower.contains("evening") || lower.contains("tea") {
        MealType::EveningSnack
    } else if lower.contains("dinner") || lower.contains("tonight") || lower.contains("night") {
        MealType::Dinner
    } else {
        MealType::Lunch
    }
}

/// Deterministic offline natural-language parser matched against local food database.
/// Always produces an estimate for explicit user confirmation — never auto-saves.
pub fn parse_offline_food_input(input: &str, catalog: &[FoodItem]) -> AiFoodEstimateResponse {
    let cleaned = input
        .to_lowercase()
        .replace("with my friends", "")
        .replace("with friends", "")
        .replace("tonight i ate", "")
        .replace("today i ate", "")
        .replace("i ate", "")
        .replace("i had", "")
        .replace("had", "")
        .replace("ate", "");

    let parts: Vec<String> = cleaned
        .replace(" and ", ",")
        .replace(" with ", ",")
        .replace(" + ", ",")
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let mut matched_items: Vec<AiFoodItemEstimate> = Vec::new();
    let mut unmatched_parts: Vec<String> = Vec::new();

    for part in parts {
        let (qty, phrase) = extract_leading_quantity(&part);
        if let Some(food) = best_food_match(&phrase, catalog) {
            let q = qty.unwrap_or(1.0);
            matched_items.push(AiFoodItemEstimate {
                name: food.name.clone(),
                quantity: round1(q),
                unit: food.serving_unit.clone(),
                calories: round1(food.calories * q),
                protein: round1(food.protein_g * q),
                carbohydrates: round1(food.carbs_g * q),
                fat: round1(food.fat_g * q),
                fiber: round1(food.fiber_g * q),
                estimated_cost_inr: Some(round1(food.estimated_price_inr * q)),
            });
        } else {
            unmatched_parts.push(part);
        }
    }

    let total_calories = round1(matched_items.iter().map(|i| i.calories).sum());
    let mut questions = Vec::new();
    if matched_items.is_empty() {
        questions.push(
            "Could not match those foods offline. Try searching from the food list or connect to internet for AI parsing."
                .to_string(),
        );
    } else if !unmatched_parts.is_empty() {
        questions.push(format!(
            "Could not match: {}. Add or adjust items before confirming.",
            unmatched_parts.join(", ")
        ));
    }

    let confidence = if matched_items.is_empty() {
        "low"
    } else if unmatched_parts.is_empty() {
        "medium"
    } else {
        "low"
    };

    AiFoodEstimateResponse {
        meal_type: infer_meal_type_from_text(input).as_str().to_string(),
        foods: matched_items,
        total_calories,
        confidence: confidence.to_string(),
        clarification_questions: questions,
        notes: Some("Estimated offline from local Calorie Cup food database".to_string()),
    }
}

fn extract_leading_quantity(phrase: &str) -> (Option<f64>, String) {
    let tokens: Vec<&str> = phrase.split_whitespace().collect();
    if tokens.is_empty() {
        return (None, String::new());
    }
    let first = tokens[0];
    let num = match first {
        "a" | "an" | "one" => Some(1.0),
        "two" => Some(2.0),
        "three" => Some(3.0),
        "four" => Some(4.0),
        "five" => Some(5.0),
        "six" => Some(6.0),
        "half" => Some(0.5),
        _ => first.parse::<f64>().ok(),
    };
    if let Some(q) = num {
        (Some(q.clamp(0.25, 20.0)), tokens[1..].join(" "))
    } else {
        (None, phrase.to_string())
    }
}

fn best_food_match<'a>(phrase: &str, catalog: &'a [FoodItem]) -> Option<&'a FoodItem> {
    let p = phrase.trim().trim_end_matches('.').to_lowercase();
    if p.is_empty() {
        return None;
    }

    // Exact match on name or alias
    for food in catalog {
        if food.name.to_lowercase() == p || food.aliases.iter().any(|a| a.to_lowercase() == p) {
            return Some(food);
        }
    }

    // Contains match prioritizing longer food names so "tomato chutney" wins over "chutney"
    let mut best: Option<(&FoodItem, usize)> = None;
    for food in catalog {
        let name_l = food.name.to_lowercase();
        if p.contains(&name_l) || name_l.contains(&p) {
            let score = name_l.len();
            if best.map(|(_, s)| score > s).unwrap_or(true) {
                best = Some((food, score));
            }
            continue;
        }
        for alias in &food.aliases {
            let al = alias.to_lowercase();
            if p.contains(&al) || al.contains(&p) {
                let score = al.len();
                if best.map(|(_, s)| score > s).unwrap_or(true) {
                    best = Some((food, score));
                }
            }
        }
    }
    best.map(|(f, _)| f)
}
