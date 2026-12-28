pub const MIGRATION_V1_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL DEFAULT '',
    age INTEGER NOT NULL DEFAULT 26,
    height_cm REAL NOT NULL DEFAULT 170.0,
    starting_weight_kg REAL NOT NULL DEFAULT 76.0,
    current_weight_kg REAL NOT NULL DEFAULT 76.0,
    target_weight_kg REAL NOT NULL DEFAULT 68.0,
    biological_sex TEXT NOT NULL DEFAULT 'male',
    activity_level TEXT NOT NULL DEFAULT 'light',
    avg_walking_km REAL NOT NULL DEFAULT 4.0,
    exercise_freq_per_week INTEGER NOT NULL DEFAULT 3,
    strength_freq_per_week INTEGER NOT NULL DEFAULT 2,
    daily_walking_goal_km REAL NOT NULL DEFAULT 5.0,
    daily_water_goal_ml INTEGER NOT NULL DEFAULT 2500,
    daily_food_budget_inr REAL NOT NULL DEFAULT 200.0,
    cooking_availability TEXT NOT NULL DEFAULT 'minimal',
    common_foods_json TEXT NOT NULL DEFAULT '[]',
    food_preferences_json TEXT NOT NULL DEFAULT '[]',
    dietary_restrictions_json TEXT NOT NULL DEFAULT '[]',
    wake_time TEXT NOT NULL DEFAULT '07:00',
    sleep_time TEXT NOT NULL DEFAULT '23:00',
    meal_timings_json TEXT NOT NULL DEFAULT '{}',
    theme_mode TEXT NOT NULL DEFAULT 'light',
    onboarding_completed INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS nutrition_goals (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    bmr REAL NOT NULL,
    tdee REAL NOT NULL,
    calorie_target REAL NOT NULL,
    protein_target_g REAL NOT NULL,
    carbs_target_g REAL NOT NULL,
    fat_target_g REAL NOT NULL,
    fiber_target_g REAL NOT NULL,
    daily_deficit_kcal REAL NOT NULL,
    estimated_weekly_loss_kg REAL NOT NULL,
    custom_override INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_nutrition_goals_user
    ON nutrition_goals(user_id);

CREATE TABLE IF NOT EXISTS weight_logs (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    weight_kg REAL NOT NULL,
    recorded_date TEXT NOT NULL,
    recorded_at TEXT NOT NULL,
    note TEXT,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_weight_logs_user_date
    ON weight_logs(user_id, recorded_date DESC, recorded_at DESC);

CREATE TABLE IF NOT EXISTS food_items (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    aliases_json TEXT NOT NULL DEFAULT '[]',
    category TEXT NOT NULL DEFAULT 'indian_staple',
    serving_unit TEXT NOT NULL DEFAULT 'serving',
    serving_grams REAL NOT NULL DEFAULT 100.0,
    calories REAL NOT NULL DEFAULT 0.0,
    protein_g REAL NOT NULL DEFAULT 0.0,
    carbs_g REAL NOT NULL DEFAULT 0.0,
    fat_g REAL NOT NULL DEFAULT 0.0,
    fiber_g REAL NOT NULL DEFAULT 0.0,
    estimated_price_inr REAL NOT NULL DEFAULT 0.0,
    is_indian_staple INTEGER NOT NULL DEFAULT 1,
    requires_cooking INTEGER NOT NULL DEFAULT 0,
    is_vegetarian INTEGER NOT NULL DEFAULT 1,
    source TEXT NOT NULL DEFAULT 'seed',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_food_items_name
    ON food_items(name COLLATE NOCASE);

CREATE TABLE IF NOT EXISTS meal_logs (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    date TEXT NOT NULL,
    meal_type TEXT NOT NULL,
    raw_input TEXT,
    total_calories REAL NOT NULL DEFAULT 0.0,
    total_protein_g REAL NOT NULL DEFAULT 0.0,
    total_carbs_g REAL NOT NULL DEFAULT 0.0,
    total_fat_g REAL NOT NULL DEFAULT 0.0,
    total_fiber_g REAL NOT NULL DEFAULT 0.0,
    total_cost_inr REAL NOT NULL DEFAULT 0.0,
    logged_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_meal_logs_user_date
    ON meal_logs(user_id, date DESC, logged_at DESC);

CREATE TABLE IF NOT EXISTS meal_food_items (
    id TEXT PRIMARY KEY,
    meal_log_id TEXT NOT NULL,
    food_item_id TEXT,
    name TEXT NOT NULL,
    quantity REAL NOT NULL DEFAULT 1.0,
    unit TEXT NOT NULL DEFAULT 'serving',
    calories REAL NOT NULL DEFAULT 0.0,
    protein_g REAL NOT NULL DEFAULT 0.0,
    carbs_g REAL NOT NULL DEFAULT 0.0,
    fat_g REAL NOT NULL DEFAULT 0.0,
    fiber_g REAL NOT NULL DEFAULT 0.0,
    cost_inr REAL NOT NULL DEFAULT 0.0,
    FOREIGN KEY (meal_log_id) REFERENCES meal_logs(id) ON DELETE CASCADE,
    FOREIGN KEY (food_item_id) REFERENCES food_items(id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_meal_food_items_meal
    ON meal_food_items(meal_log_id);

CREATE TABLE IF NOT EXISTS activity_logs (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    date TEXT NOT NULL,
    steps INTEGER NOT NULL DEFAULT 0,
    distance_km REAL NOT NULL DEFAULT 0.0,
    exercise_minutes INTEGER NOT NULL DEFAULT 0,
    active_calories_kcal REAL NOT NULL DEFAULT 0.0,
    source TEXT NOT NULL DEFAULT 'manual',
    external_id TEXT,
    synced_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_activity_logs_user_date
    ON activity_logs(user_id, date DESC, synced_at DESC);

CREATE TABLE IF NOT EXISTS water_logs (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    date TEXT NOT NULL,
    amount_ml INTEGER NOT NULL,
    logged_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_water_logs_user_date
    ON water_logs(user_id, date DESC, logged_at DESC);

CREATE TABLE IF NOT EXISTS habit_profiles (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    skips_breakfast_rate REAL NOT NULL DEFAULT 0.0,
    avg_breakfast_time TEXT,
    avg_lunch_time TEXT,
    avg_dinner_time TEXT,
    top_foods_json TEXT NOT NULL DEFAULT '[]',
    protein_consistency_pct REAL NOT NULL DEFAULT 0.0,
    walking_consistency_pct REAL NOT NULL DEFAULT 0.0,
    summary_text TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_habit_profiles_user
    ON habit_profiles(user_id);

CREATE TABLE IF NOT EXISTS notification_settings (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    category TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    time_hhmm TEXT NOT NULL,
    adaptive_enabled INTEGER NOT NULL DEFAULT 1,
    quiet_hours_start TEXT NOT NULL DEFAULT '22:30',
    quiet_hours_end TEXT NOT NULL DEFAULT '06:30',
    snooze_minutes INTEGER NOT NULL DEFAULT 20,
    snoozed_until TEXT,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_notification_settings_user_category
    ON notification_settings(user_id, category);

CREATE TABLE IF NOT EXISTS ai_conversations (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    role TEXT NOT NULL,
    content TEXT NOT NULL,
    provider TEXT,
    tokens_used INTEGER,
    created_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_ai_conversations_user_created
    ON ai_conversations(user_id, created_at ASC);

CREATE TABLE IF NOT EXISTS ai_food_estimates (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    raw_input TEXT NOT NULL,
    provider TEXT NOT NULL,
    response_json TEXT NOT NULL,
    confirmed INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_ai_food_estimates_user_created
    ON ai_food_estimates(user_id, created_at DESC);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#;
