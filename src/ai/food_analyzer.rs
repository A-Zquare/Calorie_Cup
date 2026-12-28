use anyhow::{anyhow, Context, Result};

use crate::ai::provider::extract_json_payload;
use crate::models::{AiFoodEstimateResponse, MealType};
use crate::utils::round1;

/// Deserializes and strictly validates AI food estimates before showing them for user confirmation.
pub fn parse_and_validate_food_response(raw_text: &str) -> Result<AiFoodEstimateResponse> {
    let json_slice = extract_json_payload(raw_text);
    let mut parsed: AiFoodEstimateResponse = serde_json::from_str(json_slice)
        .with_context(|| format!("AI returned invalid food JSON: {}", json_slice))?;

    if parsed.foods.is_empty() {
        return Err(anyhow!("AI food response contained zero food items"));
    }

    let normalized_meal = MealType::from_str_lossy(&parsed.meal_type);
    parsed.meal_type = normalized_meal.as_str().to_string();

    let mut computed_total = 0.0;
    for item in &mut parsed.foods {
        if item.name.trim().is_empty() {
            return Err(anyhow!("AI food item had an empty name"));
        }
        if !item.quantity.is_finite() || item.quantity <= 0.0 || item.quantity > 100.0 {
            return Err(anyhow!(
                "AI food item '{}' had invalid quantity {}",
                item.name,
                item.quantity
            ));
        }
        if !item.calories.is_finite() || item.calories < 0.0 || item.calories > 6000.0 {
            return Err(anyhow!(
                "AI food item '{}' had implausible calories {}",
                item.name,
                item.calories
            ));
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

    // Keep total_calories deterministic with the sum of validated items.
    parsed.total_calories = round1(computed_total);
    parsed.confidence = match parsed.confidence.trim().to_lowercase().as_str() {
        "high" => "high".to_string(),
        "low" => "low".to_string(),
        _ => "medium".to_string(),
    };

    Ok(parsed)
}
