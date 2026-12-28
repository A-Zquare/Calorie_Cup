use crate::models::{
    ActivityLevel, BiologicalSex, DailyNutritionSummary, MacroNutrients, MealBreakdown, MealType,
    MealWithItems, NutritionGoals, UserProfile,
};
use crate::utils::{now_iso, round1};

pub fn safe_calorie_floor(sex: BiologicalSex) -> f64 {
    match sex {
        BiologicalSex::Male => 1500.0,
        BiologicalSex::Female => 1200.0,
        BiologicalSex::Other => 1350.0,
    }
}

/// Mifflin-St Jeor BMR equation (kcal/day).
pub fn calculate_bmr(weight_kg: f64, height_cm: f64, age: u16, sex: BiologicalSex) -> f64 {
    let w = weight_kg.clamp(30.0, 250.0);
    let h = height_cm.clamp(120.0, 230.0);
    let a = (age.clamp(14, 100)) as f64;
    let sex_offset = match sex {
        BiologicalSex::Male => 5.0,
        BiologicalSex::Female => -161.0,
        BiologicalSex::Other => -78.0,
    };
    round1((10.0 * w) + (6.25 * h) - (5.0 * a) + sex_offset)
}

/// Estimates TDEE from BMR, self-reported activity level, and walking/exercise cadence.
pub fn calculate_tdee(
    bmr: f64,
    activity_level: ActivityLevel,
    avg_walking_km: f64,
    exercise_freq_per_week: u8,
) -> f64 {
    let base = bmr * activity_level.multiplier();
    // Add modest non-overlapping walking/exercise bonus only when activity_level is sedentary/light
    // so we don't double-count activity already reflected in higher multipliers.
    let extra_walk_bonus = match activity_level {
        ActivityLevel::Sedentary | ActivityLevel::Light => {
            (avg_walking_km.clamp(0.0, 20.0) * 35.0)
                + ((exercise_freq_per_week.min(7) as f64) * 25.0)
        }
        ActivityLevel::Moderate => (avg_walking_km.saturating_sub_compat(5.0) * 30.0).max(0.0),
        ActivityLevel::Active | ActivityLevel::VeryActive => 0.0,
    };
    round1(base + extra_walk_bonus)
}

trait SubCompat {
    fn saturating_sub_compat(self, rhs: f64) -> f64;
}

impl SubCompat for f64 {
    fn saturating_sub_compat(self, rhs: f64) -> f64 {
        (self - rhs).max(0.0)
    }
}

/// Computes sustainable calorie and macro goals. Never prescribes extreme deficits.
pub fn calculate_nutrition_goals(profile: &UserProfile) -> NutritionGoals {
    let bmr = calculate_bmr(
        profile.current_weight_kg,
        profile.height_cm,
        profile.age,
        profile.biological_sex,
    );
    let tdee = calculate_tdee(
        bmr,
        profile.activity_level,
        profile.avg_walking_km,
        profile.exercise_freq_per_week,
    );

    let floor = safe_calorie_floor(profile.biological_sex);
    let desired_loss_kg = (profile.current_weight_kg - profile.target_weight_kg).max(0.0);

    // Choose a gentle-to-moderate sustainable deficit (300..550 kcal), capped at 25% of TDEE and 750 kcal max.
    let raw_deficit: f64 = if desired_loss_kg < 0.5 {
        0.0
    } else if desired_loss_kg <= 4.0 {
        350.0
    } else if desired_loss_kg <= 12.0 {
        450.0
    } else {
        550.0
    };
    let max_safe_deficit = (tdee * 0.25).min(750.0);
    let uncapped_target = (tdee - raw_deficit.min(max_safe_deficit)).max(floor);
    let calorie_target = uncapped_target.round();
    let actual_deficit = (tdee - calorie_target).max(0.0);

    // 7700 kcal ≈ 1 kg adipose tissue.
    let estimated_weekly_loss_kg = round1((actual_deficit * 7.0) / 7700.0);

    // Muscle-preserving protein target: ~1.6 g/kg of target/reference weight (clamped to sensible range).
    let ref_weight = profile
        .target_weight_kg
        .max(45.0)
        .min(profile.current_weight_kg);
    let strength_bonus = if profile.strength_freq_per_week >= 2 {
        0.15
    } else {
        0.0
    };
    let protein_target_g = ((ref_weight * (1.55 + strength_bonus)).clamp(60.0, 180.0)).round();
    let protein_kcal = protein_target_g * 4.0;

    // Healthy fat floor ~25% of calories, at least 40g.
    let fat_target_g = (((calorie_target * 0.25) / 9.0).max(40.0)).round();
    let fat_kcal = fat_target_g * 9.0;

    let remaining_kcal = (calorie_target - protein_kcal - fat_kcal).max(120.0);
    let carbs_target_g = (remaining_kcal / 4.0).round();
    let fiber_target_g = (((calorie_target / 1000.0) * 14.0).max(25.0)).round();

    NutritionGoals {
        id: format!("goals-{}", profile.id),
        user_id: profile.id.clone(),
        bmr,
        tdee,
        calorie_target,
        protein_target_g,
        carbs_target_g,
        fat_target_g,
        fiber_target_g,
        daily_deficit_kcal: round1(actual_deficit),
        estimated_weekly_loss_kg,
        custom_override: false,
        updated_at: now_iso(),
    }
}

/// Validates and applies a user-edited calorie target without allowing unsafe extremes.
pub fn apply_custom_calorie_target(
    mut goals: NutritionGoals,
    requested_calories: f64,
    sex: BiologicalSex,
) -> NutritionGoals {
    let floor = safe_calorie_floor(sex);
    let clamped = requested_calories.clamp(floor, 4500.0).round();
    goals.calorie_target = clamped;
    goals.daily_deficit_kcal = round1((goals.tdee - clamped).max(0.0));
    goals.estimated_weekly_loss_kg = round1((goals.daily_deficit_kcal * 7.0) / 7700.0);

    let protein_kcal = goals.protein_target_g * 4.0;
    let fat_kcal = goals.fat_target_g * 9.0;
    let remaining_kcal = (clamped - protein_kcal - fat_kcal).max(100.0);
    goals.carbs_target_g = (remaining_kcal / 4.0).round();
    goals.custom_override = true;
    goals.updated_at = now_iso();
    goals
}

pub fn aggregate_daily_nutrition(
    date: &str,
    target_calories: f64,
    activity_expenditure_kcal: f64,
    meals: &[MealWithItems],
) -> DailyNutritionSummary {
    let mut consumed = MacroNutrients::default();
    let mut breakdown = MealBreakdown::default();
    let mut total_cost_inr = 0.0;

    for m in meals {
        consumed.calories += m.meal.total_calories;
        consumed.protein_g += m.meal.total_protein_g;
        consumed.carbs_g += m.meal.total_carbs_g;
        consumed.fat_g += m.meal.total_fat_g;
        consumed.fiber_g += m.meal.total_fiber_g;
        total_cost_inr += m.meal.total_cost_inr;

        match m.meal.meal_type {
            MealType::Breakfast => breakdown.breakfast_kcal += m.meal.total_calories,
            MealType::Lunch => breakdown.lunch_kcal += m.meal.total_calories,
            MealType::EveningSnack => breakdown.evening_snack_kcal += m.meal.total_calories,
            MealType::Dinner => breakdown.dinner_kcal += m.meal.total_calories,
        }
    }

    DailyNutritionSummary {
        date: date.to_string(),
        target_calories,
        consumed,
        remaining_calories: (target_calories - consumed.calories).round(),
        activity_expenditure_kcal,
        meals: breakdown,
        total_cost_inr: round1(total_cost_inr),
    }
}
