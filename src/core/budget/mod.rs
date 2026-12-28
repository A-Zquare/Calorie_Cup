use crate::models::{BudgetMealItem, BudgetMealOption, CookingAvailability, FoodItem};
use crate::utils::round1;

pub struct BudgetPlannerRequest<'a> {
    pub remaining_budget_inr: f64,
    pub remaining_calories: f64,
    pub remaining_protein_g: f64,
    pub cooking_availability: CookingAvailability,
    pub dietary_restrictions: &'a [String],
    pub available_ingredients: &'a [String],
}

pub fn recommend_budget_meals(
    catalog: &[FoodItem],
    req: &BudgetPlannerRequest<'_>,
) -> Vec<BudgetMealOption> {
    let vegetarian_only = req
        .dietary_restrictions
        .iter()
        .any(|r| r.to_lowercase().contains("veg") && !r.to_lowercase().contains("non"));
    let no_dairy = req
        .dietary_restrictions
        .iter()
        .any(|r| r.to_lowercase().contains("dairy") || r.to_lowercase().contains("vegan"));

    let eligible: Vec<&FoodItem> = catalog
        .iter()
        .filter(|f| f.calories >= 30.0)
        .filter(|f| !vegetarian_only || f.is_vegetarian)
        .filter(|f| !no_dairy || f.category != "dairy")
        .filter(|f| match req.cooking_availability {
            CookingAvailability::None => !f.requires_cooking,
            CookingAvailability::Minimal | CookingAvailability::FullKitchen => true,
        })
        .filter(|f| f.estimated_price_inr <= req.remaining_budget_inr.max(0.0))
        .collect();

    let mut options: Vec<BudgetMealOption> = Vec::new();
    let max_kcal = if req.remaining_calories > 150.0 {
        req.remaining_calories + 120.0
    } else {
        500.0
    };

    // Single high-protein/value items (e.g. Curd Rice, Egg Fried Rice, Chole)
    for food in &eligible {
        if food.calories >= 120.0 && food.calories <= max_kcal {
            let item = to_budget_item(food, 1.0);
            let mut bonus_note = String::new();
            if !req.available_ingredients.is_empty()
                && req
                    .available_ingredients
                    .iter()
                    .any(|ing| food.name.to_lowercase().contains(&ing.to_lowercase()))
            {
                bonus_note = " Uses your available ingredients.".to_string();
            }
            options.push(BudgetMealOption {
                title: food.name.clone(),
                items: vec![item.clone()],
                total_cost_inr: item.cost_inr,
                total_calories: item.calories,
                total_protein_g: item.protein_g,
                total_carbs_g: item.carbs_g,
                total_fat_g: item.fat_g,
                total_fiber_g: item.fiber_g,
                requires_cooking: food.requires_cooking,
                rationale: format!(
                    "Fits ₹{:.0} budget with {:.0}g protein and {:.0} kcal.{}",
                    req.remaining_budget_inr, item.protein_g, item.calories, bonus_note
                ),
            });
        }
    }

    // Two-item balanced combos (e.g., 2 Boiled Eggs + 2 Chapathi, Idli + Sambar, Roasted Chana + Banana)
    for (i, a) in eligible.iter().enumerate() {
        for b in eligible.iter().skip(i + 1) {
            let qty_a = if a.calories < 90.0 { 2.0 } else { 1.0 };
            let qty_b = if b.calories < 90.0 { 2.0 } else { 1.0 };
            let cost = round1(a.estimated_price_inr * qty_a + b.estimated_price_inr * qty_b);
            let kcal = round1(a.calories * qty_a + b.calories * qty_b);
            let protein = round1(a.protein_g * qty_a + b.protein_g * qty_b);
            if cost <= req.remaining_budget_inr && kcal >= 140.0 && kcal <= max_kcal && protein >= 8.0
            {
                let item_a = to_budget_item(a, qty_a);
                let item_b = to_budget_item(b, qty_b);
                options.push(BudgetMealOption {
                    title: format!("{} + {}", format_qty_name(qty_a, &a.name), format_qty_name(qty_b, &b.name)),
                    total_cost_inr: cost,
                    total_calories: kcal,
                    total_protein_g: protein,
                    total_carbs_g: round1(item_a.carbs_g + item_b.carbs_g),
                    total_fat_g: round1(item_a.fat_g + item_b.fat_g),
                    total_fiber_g: round1(item_a.fiber_g + item_b.fiber_g),
                    requires_cooking: a.requires_cooking || b.requires_cooking,
                    items: vec![item_a, item_b],
                    rationale: format!(
                        "Balanced ₹{:.0} combo delivering {:.0}g protein (~{:.0} kcal).",
                        cost, protein, kcal
                    ),
                });
            }
        }
    }

    // Rank by protein density + budget efficiency + closeness to remaining protein need
    options.sort_by(|x, y| {
        let score_x = score_option(x, req.remaining_protein_g, req.remaining_calories);
        let score_y = score_option(y, req.remaining_protein_g, req.remaining_calories);
        score_y
            .partial_cmp(&score_x)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    options.truncate(8);
    options
}

fn score_option(opt: &BudgetMealOption, rem_protein: f64, rem_kcal: f64) -> f64 {
    let cost_denom = opt.total_cost_inr.max(5.0);
    let protein_per_rupee = opt.total_protein_g / cost_denom;
    let protein_fit = if rem_protein > 0.0 {
        (opt.total_protein_g / rem_protein.max(10.0)).min(1.0) * 10.0
    } else {
        opt.total_protein_g * 0.2
    };
    let kcal_fit = if rem_kcal > 100.0 {
        10.0 - ((opt.total_calories - (rem_kcal * 0.5).min(500.0)).abs() / 100.0)
    } else {
        5.0
    };
    (protein_per_rupee * 12.0) + protein_fit + kcal_fit
}

fn to_budget_item(food: &FoodItem, qty: f64) -> BudgetMealItem {
    BudgetMealItem {
        food_item_id: Some(food.id.clone()),
        name: food.name.clone(),
        quantity: qty,
        unit: food.serving_unit.clone(),
        calories: round1(food.calories * qty),
        protein_g: round1(food.protein_g * qty),
        carbs_g: round1(food.carbs_g * qty),
        fat_g: round1(food.fat_g * qty),
        fiber_g: round1(food.fiber_g * qty),
        cost_inr: round1(food.estimated_price_inr * qty),
    }
}

fn format_qty_name(qty: f64, name: &str) -> String {
    if (qty - 1.0).abs() < 0.01 {
        name.to_string()
    } else {
        format!("{:.0}x {}", qty, name)
    }
}
