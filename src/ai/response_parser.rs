use serde::Deserialize;

use crate::ai::error::AIError;
use crate::models::{AiFoodEstimateResponse, BudgetMealOption, MealType};
use crate::utils::round1;

#[derive(Deserialize)]
struct AiMealPlanPayload {
    options: Vec<BudgetMealOption>,
}

/// Strips optional markdown ```json ... ``` fences so Serde can parse structured responses.
pub fn extract_json_payload(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(after_start) = trimmed.strip_prefix("```json") {
        if let Some(end_idx) = after_start.rfind("```") {
            return after_start[..end_idx].trim();
        }
    }
    if let Some(after_start) = trimmed.strip_prefix("```") {
        if let Some(end_idx) = after_start.rfind("```") {
            return after_start[..end_idx].trim();
        }
    }
    if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if end > start {
            return trimmed[start..=end].trim();
        }
    }
    trimmed
}

pub fn parse_and_validate_food_response(raw_text: &str) -> Result<AiFoodEstimateResponse, AIError> {
    let json_slice = extract_json_payload(raw_text);
    let mut parsed: AiFoodEstimateResponse =
        serde_json::from_str(json_slice).map_err(|e| AIError::InvalidResponse {
            message: format!("invalid food JSON: {}", e),
        })?;

    if parsed.foods.is_empty() {
        return Err(AIError::InvalidResponse {
            message: "AI food response contained zero food items".to_string(),
        });
    }

    let normalized_meal = MealType::from_str_lossy(&parsed.meal_type);
    parsed.meal_type = normalized_meal.as_str().to_string();

    let mut computed_total = 0.0;
    for item in &mut parsed.foods {
        if item.name.trim().is_empty() {
            return Err(AIError::InvalidResponse {
                message: "AI food item had an empty name".to_string(),
            });
        }
        if !item.quantity.is_finite() || item.quantity <= 0.0 || item.quantity > 100.0 {
            return Err(AIError::InvalidResponse {
                message: format!("AI food item '{}' had invalid quantity", item.name),
            });
        }
        if !item.calories.is_finite() || item.calories < 0.0 || item.calories > 6000.0 {
            return Err(AIError::InvalidResponse {
                message: format!("AI food item '{}' had implausible calories", item.name),
            });
        }
        item.protein = item.protein.clamp(0.0, 400.0);
        item.carbohydrates = item.carbohydrates.clamp(0.0, 600.0);
        item.fat = item.fat.clamp(0.0, 300.0);
        item.fiber = item.fiber.clamp(0.0, 150.0);
        if item.unit.trim().is_empty() {
            item.unit = "serving".to_string();
        }
        computed_total += item.calories;
    }

    parsed.total_calories = round1(computed_total);
    parsed.confidence = match parsed.confidence.trim().to_lowercase().as_str() {
        "high" => "high".to_string(),
        "low" => "low".to_string(),
        _ => "medium".to_string(),
    };

    Ok(parsed)
}

pub fn parse_and_validate_meal_plan(raw_text: &str) -> Result<Vec<BudgetMealOption>, AIError> {
    let json_slice = extract_json_payload(raw_text);
    let mut parsed: AiMealPlanPayload =
        serde_json::from_str(json_slice).map_err(|e| AIError::InvalidResponse {
            message: format!("invalid meal plan JSON: {}", e),
        })?;

    if parsed.options.is_empty() {
        return Err(AIError::InvalidResponse {
            message: "AI meal plan contained no options".to_string(),
        });
    }

    for opt in &mut parsed.options {
        if opt.title.trim().is_empty() || opt.items.is_empty() {
            return Err(AIError::InvalidResponse {
                message: "AI meal plan option missing title or items".to_string(),
            });
        }
        let sum_kcal: f64 = opt.items.iter().map(|i| i.calories.max(0.0)).sum();
        let sum_p: f64 = opt.items.iter().map(|i| i.protein_g.max(0.0)).sum();
        let sum_c: f64 = opt.items.iter().map(|i| i.carbs_g.max(0.0)).sum();
        let sum_f: f64 = opt.items.iter().map(|i| i.fat_g.max(0.0)).sum();
        let sum_fib: f64 = opt.items.iter().map(|i| i.fiber_g.max(0.0)).sum();
        let sum_cost: f64 = opt.items.iter().map(|i| i.cost_inr.max(0.0)).sum();

        opt.total_calories = sum_kcal.round();
        opt.total_protein_g = (sum_p * 10.0).round() / 10.0;
        opt.total_carbs_g = (sum_c * 10.0).round() / 10.0;
        opt.total_fat_g = (sum_f * 10.0).round() / 10.0;
        opt.total_fiber_g = (sum_fib * 10.0).round() / 10.0;
        opt.total_cost_inr = sum_cost.round();
    }

    Ok(parsed.options)
}
