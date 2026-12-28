use dioxus::prelude::*;

#[component]
pub fn SectionHeader(title: String, subtitle: Option<String>) -> Element {
    rsx! {
        div { class: "cc-header",
            div {
                h1 { class: "cc-title", "{title}" }
                if let Some(sub) = subtitle {
                    p { class: "cc-subtitle", "{sub}" }
                }
            }
        }
    }
}

#[component]
pub fn MacroBar(label: String, current: f64, target: f64, unit: String) -> Element {
    let pct = if target > 0.0 {
        ((current / target) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    rsx! {
        div { style: "display: flex; flex-direction: column; gap: 4px;",
            div { class: "cc-row",
                span { style: "font-size: 13px; font-weight: 600;", "{label}" }
                span { style: "font-size: 12px; color: var(--cc-text-muted);",
                    "{current:.0}{unit} / {target:.0}{unit}"
                }
            }
            div { class: "cc-progress-track",
                div {
                    class: "cc-progress-fill",
                    style: "width: {pct:.1}%;",
                }
            }
        }
    }
}

#[component]
pub fn MetricTile(label: String, value: String, hint: Option<String>) -> Element {
    rsx! {
        div {
            style: "background: var(--cc-surface-muted); border-radius: 14px; padding: 10px 12px;",
            div { style: "font-size: 11px; color: var(--cc-text-muted); font-weight: 600;", "{label}" }
            div { style: "font-size: 17px; font-weight: 700; margin-top: 2px;", "{value}" }
            if let Some(h) = hint {
                div { style: "font-size: 11px; color: var(--cc-text-muted); margin-top: 2px;", "{h}" }
            }
        }
    }
}
