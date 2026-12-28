use anyhow::{anyhow, Context, Result};
use serde::Deserialize;

use crate::ai::provider::extract_json_payload;
use crate::models::BudgetMealOption;

#[derive(Deserialize)]
struct AiMealPlanPayload {
    options: Vec<BudgetMealOption>,
}

pub fn parse_and_validate_meal_plan(raw_text: &str) -> Result<Vec<BudgetMealOption>> {
    let json_slice = extract_json_payload(raw_text);
    let mut parsed: AiMealPlanPayload = serde_json::from_str(json_slice)
        .with_context(|| format!("AI returned invalid meal plan JSON: {}", json_slice))?;

    if parsed.options.is_empty() {
        return Err(anyhow!("AI meal plan contained no options"));
    }

    for opt in &mut parsed.options {
        if opt.title.trim().is_empty() || opt.items.is_empty() {
            return Err(anyhow!("AI meal plan option missing title or items"));
        }
        // Recompute totals deterministically from items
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
