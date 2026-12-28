use dioxus::prelude::*;

use crate::models::{WeightLog, WeeklyWeightAverage};
use crate::services::DayStatPoint;

#[component]
pub fn CalorieProgressRing(
    consumed: f64,
    target: f64,
    remaining: f64,
    activity_kcal: f64,
) -> Element {
    let ratio = if target > 0.0 {
        (consumed / target).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let radius = 56.0_f64;
    let circumference = 2.0 * std::f64::consts::PI * radius;
    let dash_offset = circumference * (1.0 - ratio);
    let over_target = consumed > target + 50.0;
    let stroke_color = if over_target {
        "var(--cc-amber)"
    } else {
        "var(--cc-primary)"
    };
    let center_label = if remaining >= 0.0 {
        format!("{:.0}", remaining)
    } else {
        format!("+{:.0}", remaining.abs())
    };
    let center_sub = if remaining >= 0.0 {
        "kcal left"
    } else {
        "kcal over"
    };

    rsx! {
        div { style: "display: flex; align-items: center; gap: 18px;",
            svg {
                width: "136",
                height: "136",
                view_box: "0 0 136 136",
                circle {
                    cx: "68",
                    cy: "68",
                    r: "{radius}",
                    fill: "none",
                    stroke: "var(--cc-surface-muted)",
                    stroke_width: "12",
                }
                circle {
                    cx: "68",
                    cy: "68",
                    r: "{radius}",
                    fill: "none",
                    stroke: "{stroke_color}",
                    stroke_width: "12",
                    stroke_linecap: "round",
                    stroke_dasharray: "{circumference:.2}",
                    stroke_dashoffset: "{dash_offset:.2}",
                    transform: "rotate(-90 68 68)",
                }
                text {
                    x: "68",
                    y: "64",
                    text_anchor: "middle",
                    fill: "var(--cc-text)",
                    font_size: "22",
                    font_weight: "700",
                    "{center_label}"
                }
                text {
                    x: "68",
                    y: "82",
                    text_anchor: "middle",
                    fill: "var(--cc-text-muted)",
                    font_size: "11",
                    "{center_sub}"
                }
            }
            div { style: "flex: 1; display: flex; flex-direction: column; gap: 8px;",
                div { class: "cc-row",
                    span { style: "font-size: 13px; color: var(--cc-text-muted);", "Target" }
                    span { style: "font-size: 14px; font-weight: 700;", "{target:.0} kcal" }
                }
                div { class: "cc-row",
                    span { style: "font-size: 13px; color: var(--cc-text-muted);", "Consumed" }
                    span { style: "font-size: 14px; font-weight: 700;", "{consumed:.0} kcal" }
                }
                div { class: "cc-row",
                    span { style: "font-size: 13px; color: var(--cc-text-muted);", "Activity burn" }
                    span { style: "font-size: 14px; font-weight: 700; color: var(--cc-primary);", "+{activity_kcal:.0} kcal" }
                }
            }
        }
    }
}

#[component]
pub fn WeightTrendChart(
    logs: Vec<WeightLog>,
    weekly_averages: Vec<WeeklyWeightAverage>,
    target_kg: f64,
) -> Element {
    if logs.is_empty() && weekly_averages.is_empty() {
        return rsx! {
            div { style: "padding: 20px; text-align: center; color: var(--cc-text-muted); font-size: 13px;",
                "Log your weight to see your daily & weekly average trend."
            }
        };
    }

    let points: Vec<(String, f64)> = if !logs.is_empty() {
        logs.iter()
            .rev()
            .take(28)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|l| (l.recorded_date.clone(), l.weight_kg))
            .collect()
    } else {
        weekly_averages
            .iter()
            .map(|w| (w.week_start.clone(), w.average_weight_kg))
            .collect()
    };

    let min_w = points
        .iter()
        .map(|(_, w)| *w)
        .chain(std::iter::once(target_kg))
        .fold(f64::INFINITY, f64::min)
        - 1.0;
    let max_w = points
        .iter()
        .map(|(_, w)| *w)
        .chain(std::iter::once(target_kg))
        .fold(f64::NEG_INFINITY, f64::max)
        + 1.0;
    let span = (max_w - min_w).max(2.0);

    let width = 320.0_f64;
    let height = 140.0_f64;
    let pad_x = 16.0_f64;
    let pad_y = 14.0_f64;
    let inner_w = width - 2.0 * pad_x;
    let inner_h = height - 2.0 * pad_y;

    let map_y = |w: f64| -> f64 { pad_y + ((max_w - w) / span) * inner_h };

    let coords: Vec<(f64, f64, f64)> = points
        .iter()
        .enumerate()
        .map(|(i, (_, w))| {
            let x = if points.len() <= 1 {
                width / 2.0
            } else {
                pad_x + (i as f64 / (points.len() - 1) as f64) * inner_w
            };
            (x, map_y(*w), *w)
        })
        .collect();

    let polyline_str = coords
        .iter()
        .map(|(x, y, _)| format!("{:.1},{:.1}", x, y))
        .collect::<Vec<_>>()
        .join(" ");

    let target_y = map_y(target_kg);

    rsx! {
        div {
            svg {
                width: "100%",
                view_box: "0 0 320 140",
                line {
                    x1: "{pad_x}",
                    y1: "{target_y:.1}",
                    x2: "{width - pad_x}",
                    y2: "{target_y:.1}",
                    stroke: "var(--cc-amber)",
                    stroke_width: "1.5",
                    stroke_dasharray: "4 4",
                }
                text {
                    x: "{width - pad_x}",
                    y: "{(target_y - 4.0).max(12.0):.1}",
                    text_anchor: "end",
                    fill: "var(--cc-amber)",
                    font_size: "10",
                    "Target {target_kg:.1} kg"
                }
                if coords.len() >= 2 {
                    polyline {
                        fill: "none",
                        stroke: "var(--cc-primary)",
                        stroke_width: "2.5",
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                        points: "{polyline_str}",
                    }
                }
                for (x, y, w) in coords {
                    circle {
                        cx: "{x:.1}",
                        cy: "{y:.1}",
                        r: "3.5",
                        fill: "var(--cc-primary)",
                    }
                    title { "{w:.1} kg" }
                }
            }
        }
    }
}

#[component]
pub fn DailyMetricBarChart(points: Vec<DayStatPoint>, metric: String, goal: f64) -> Element {
    if points.is_empty() {
        return rsx! { div {} };
    }
    let slice: Vec<DayStatPoint> = if points.len() > 14 {
        points[points.len() - 14..].to_vec()
    } else {
        points
    };

    let values: Vec<(&str, f64)> = slice
        .iter()
        .map(|p| {
            let v = match metric.as_str() {
                "protein" => p.protein_g,
                "distance" => p.distance_km,
                _ => p.calories,
            };
            (p.label.as_str(), v)
        })
        .collect();

    let max_val = values
        .iter()
        .map(|(_, v)| *v)
        .chain(std::iter::once(goal))
        .fold(1.0_f64, f64::max);

    let width = 320.0_f64;
    let bar_slot = (width - 16.0) / slice.len().max(1) as f64;
    let bar_w = (bar_slot * 0.58).clamp(6.0, 22.0);
    let goal_y = 12.0 + (1.0 - (goal / max_val).clamp(0.0, 1.0)) * 84.0;

    rsx! {
        svg {
            width: "100%",
            view_box: "0 0 320 120",
            line {
                x1: "8",
                y1: "{goal_y:.1}",
                x2: "312",
                y2: "{goal_y:.1}",
                stroke: "var(--cc-border)",
                stroke_width: "1.2",
                stroke_dasharray: "3 3",
            }
            for (idx, (lbl, val)) in values.iter().enumerate() {
                {
                    let h = ((*val / max_val).clamp(0.0, 1.0)) * 84.0;
                    let x = 8.0 + (idx as f64) * bar_slot + (bar_slot - bar_w) / 2.0;
                    let y = 96.0 - h;
                    let short_lbl = if slice.len() <= 7 {
                        lbl.chars().take(2).collect::<String>()
                    } else if idx % 3 == 0 {
                        lbl.chars().take(2).collect::<String>()
                    } else {
                        String::new()
                    };
                    rsx! {
                        rect {
                            x: "{x:.1}",
                            y: "{y:.1}",
                            width: "{bar_w:.1}",
                            height: "{h.max(2.0):.1}",
                            rx: "4",
                            fill: if *val >= goal * 0.85 { "var(--cc-primary)" } else { "var(--cc-primary-soft)" },
                        }
                        if !short_lbl.is_empty() {
                            text {
                                x: "{(x + bar_w / 2.0):.1}",
                                y: "112",
                                text_anchor: "middle",
                                fill: "var(--cc-text-muted)",
                                font_size: "9",
                                "{short_lbl}"
                            }
                        }
                    }
                }
            }
        }
    }
}
