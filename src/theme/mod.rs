use crate::models::ThemeMode;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeTokens {
    pub bg: &'static str,
    pub surface: &'static str,
    pub surface_muted: &'static str,
    pub primary: &'static str,
    pub primary_soft: &'static str,
    pub text_primary: &'static str,
    pub text_secondary: &'static str,
    pub border: &'static str,
    pub accent_amber: &'static str,
    pub danger: &'static str,
    pub shadow: &'static str,
}

pub const LIGHT_THEME: ThemeTokens = ThemeTokens {
    bg: "#F7F5F0",
    surface: "#FFFFFF",
    surface_muted: "#EFECE4",
    primary: "#5F8670",
    primary_soft: "#DCEBE1",
    text_primary: "#1F2933",
    text_secondary: "#616E7C",
    border: "#E5E0D5",
    accent_amber: "#C98A4B",
    danger: "#B85C5C",
    shadow: "0 4px 16px rgba(31, 41, 51, 0.05)",
};

pub const DARK_THEME: ThemeTokens = ThemeTokens {
    bg: "#121714",
    surface: "#1B221E",
    surface_muted: "#242D28",
    primary: "#7DA88E",
    primary_soft: "#263B2F",
    text_primary: "#ECEFE9",
    text_secondary: "#A4B0A8",
    border: "#2D3832",
    accent_amber: "#D99B5E",
    danger: "#D67A7A",
    shadow: "0 6px 20px rgba(0, 0, 0, 0.28)",
};

pub fn tokens_for(mode: ThemeMode) -> ThemeTokens {
    match mode {
        ThemeMode::Light => LIGHT_THEME,
        ThemeMode::Dark => DARK_THEME,
    }
}

pub fn app_stylesheet(mode: ThemeMode) -> String {
    let t = tokens_for(mode);
    format!(
        r#"
:root {{
  --cc-bg: {bg};
  --cc-surface: {surface};
  --cc-surface-muted: {surface_muted};
  --cc-primary: {primary};
  --cc-primary-soft: {primary_soft};
  --cc-text: {text};
  --cc-text-muted: {text_muted};
  --cc-border: {border};
  --cc-amber: {amber};
  --cc-danger: {danger};
  --cc-shadow: {shadow};
}}

* {{
  box-sizing: border-box;
  -webkit-tap-highlight-color: transparent;
}}

html, body {{
  margin: 0;
  padding: 0;
  background: var(--cc-bg);
  color: var(--cc-text);
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Inter, sans-serif;
  line-height: 1.45;
  overscroll-behavior-y: contain;
}}

.cc-shell {{
  max-width: 520px;
  margin: 0 auto;
  min-height: 100vh;
  background: var(--cc-bg);
  padding-bottom: 88px;
}}

.cc-header {{
  padding: 20px 18px 10px 18px;
  display: flex;
  align-items: center;
  justify-content: space-between;
}}

.cc-title {{
  font-size: 22px;
  font-weight: 700;
  letter-spacing: -0.02em;
  margin: 0;
}}

.cc-subtitle {{
  font-size: 13px;
  color: var(--cc-text-muted);
  margin: 2px 0 0 0;
}}

.cc-content {{
  padding: 6px 16px 24px 16px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}}

.cc-card {{
  background: var(--cc-surface);
  border: 1px solid var(--cc-border);
  border-radius: 20px;
  padding: 16px;
  box-shadow: var(--cc-shadow);
  transition: transform 0.18s ease, box-shadow 0.18s ease;
}}

.cc-card-soft {{
  background: var(--cc-primary-soft);
  border: 1px solid transparent;
  border-radius: 18px;
  padding: 14px 16px;
}}

.cc-row {{
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}}

.cc-grid-2 {{
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}}

.cc-grid-4 {{
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}}

.cc-btn {{
  border: none;
  border-radius: 14px;
  padding: 11px 16px;
  font-size: 14px;
  font-weight: 600;
  cursor: pointer;
  transition: opacity 0.15s ease, transform 0.12s ease;
}}

.cc-btn:active {{
  transform: scale(0.98);
}}

.cc-btn-primary {{
  background: var(--cc-primary);
  color: #FFFFFF;
}}

.cc-btn-soft {{
  background: var(--cc-primary-soft);
  color: var(--cc-text);
}}

.cc-btn-outline {{
  background: transparent;
  color: var(--cc-text);
  border: 1px solid var(--cc-border);
}}

.cc-btn-danger {{
  background: transparent;
  color: var(--cc-danger);
  border: 1px solid var(--cc-danger);
}}

.cc-input, .cc-select, .cc-textarea {{
  width: 100%;
  background: var(--cc-surface-muted);
  color: var(--cc-text);
  border: 1px solid var(--cc-border);
  border-radius: 14px;
  padding: 11px 14px;
  font-size: 14px;
  font-family: inherit;
  outline: none;
}}

.cc-input:focus, .cc-select:focus, .cc-textarea:focus {{
  border-color: var(--cc-primary);
}}

.cc-label {{
  display: block;
  font-size: 12px;
  font-weight: 600;
  color: var(--cc-text-muted);
  margin-bottom: 6px;
}}

.cc-chip {{
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 6px 11px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 600;
  background: var(--cc-surface-muted);
  color: var(--cc-text);
  border: 1px solid var(--cc-border);
}}

.cc-chip-active {{
  background: var(--cc-primary);
  color: #FFFFFF;
  border-color: var(--cc-primary);
}}

.cc-progress-track {{
  width: 100%;
  height: 8px;
  border-radius: 999px;
  background: var(--cc-surface-muted);
  overflow: hidden;
}}

.cc-progress-fill {{
  height: 100%;
  border-radius: 999px;
  background: var(--cc-primary);
  transition: width 0.3s ease;
}}

.cc-bottom-nav {{
  position: fixed;
  bottom: 0;
  left: 50%;
  transform: translateX(-50%);
  width: 100%;
  max-width: 520px;
  background: var(--cc-surface);
  border-top: 1px solid var(--cc-border);
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  padding: 8px 6px 12px 6px;
  z-index: 40;
}}

.cc-nav-item {{
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  text-decoration: none;
  color: var(--cc-text-muted);
  font-size: 11px;
  font-weight: 600;
  padding: 4px 2px;
  border-radius: 12px;
  border: none;
  background: transparent;
  cursor: pointer;
}}

.cc-nav-item-active {{
  color: var(--cc-primary);
  background: var(--cc-primary-soft);
}}

.cc-banner {{
  padding: 10px 14px;
  border-radius: 14px;
  background: var(--cc-primary-soft);
  color: var(--cc-text);
  font-size: 13px;
}}

.cc-error {{
  padding: 10px 14px;
  border-radius: 14px;
  background: rgba(184, 92, 92, 0.14);
  color: var(--cc-danger);
  font-size: 13px;
}}

@keyframes ccFloat {{
  0%, 100% {{ transform: translateY(0px); }}
  50% {{ transform: translateY(-4px); }}
}}

@keyframes ccFadeUp {{
  from {{ opacity: 0; transform: translateY(6px); }}
  to {{ opacity: 1; transform: translateY(0px); }}
}}

@keyframes ccPulseSoft {{
  0%, 100% {{ transform: scale(1); }}
  50% {{ transform: scale(1.03); }}
}}

.cc-sticker {{
  width: 56px;
  height: 56px;
  object-fit: contain;
  border-radius: 14px;
  flex-shrink: 0;
}}

.cc-sticker-float {{
  animation: ccFloat 4.2s ease-in-out infinite;
}}

.cc-sticker-pulse {{
  animation: ccPulseSoft 3.6s ease-in-out infinite;
}}

.cc-card {{
  animation: ccFadeUp 0.28s ease-out;
}}
"#,
        bg = t.bg,
        surface = t.surface,
        surface_muted = t.surface_muted,
        primary = t.primary,
        primary_soft = t.primary_soft,
        text = t.text_primary,
        text_muted = t.text_secondary,
        border = t.border,
        amber = t.accent_amber,
        danger = t.danger,
        shadow = t.shadow,
    )
}
