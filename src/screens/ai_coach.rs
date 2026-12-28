use dioxus::prelude::*;

use crate::components::common::SectionHeader;
use crate::database::repositories::ai_repo::AiRepository;
use crate::models::AiChatRole;
use crate::state::AppState;

#[component]
pub fn AiCoachScreen(on_open_ai_settings: EventHandler<()>) -> Element {
    let mut state = use_context::<AppState>();
    let mut prompt_input = use_signal(String::new);
    let mut sending = use_signal(|| false);
    let mut reload_tick = use_signal(|| 0usize);

    let _ = *reload_tick.read();
    let svc = state.svc();
    let ai_repo = AiRepository::new(&svc.db);
    let settings = ai_repo.get_ai_settings().unwrap_or_default();
    let messages = ai_repo
        .list_messages(crate::services::DEFAULT_USER_ID, 40)
        .unwrap_or_default();

    let quick_prompts = [
        "What should I eat tonight?",
        "I skipped breakfast. What should I do?",
        "I have only ₹40. What can I eat?",
        "How can I increase protein?",
        "Why is my weight not changing?",
        "Suggest tomorrow's meals.",
    ];

    let has_credentials = match settings.provider {
        crate::models::AiProviderKind::Gemini => !settings.gemini_api_key.trim().is_empty(),
        crate::models::AiProviderKind::Groq => !settings.groq_api_key.trim().is_empty(),
        crate::models::AiProviderKind::CustomProxy => !settings.proxy_url.trim().is_empty(),
    };

    rsx! {
        SectionHeader {
            title: "AI Nutrition Coach".to_string(),
            subtitle: Some(format!("Provider: {}", settings.provider.label())),
        }

        div { class: "cc-content",
            if !has_credentials {
                div { class: "cc-card-soft",
                    div { style: "font-size: 13px; font-weight: 700; margin-bottom: 4px;",
                        "Connect Gemini, Groq, or a Serverless Proxy"
                    }
                    p { style: "font-size: 12px; color: var(--cc-text-muted); margin: 0 0 10px 0;",
                        "Add your API key or proxy URL in AI Settings to chat with your personal nutrition coach using live SQLite context."
                    }
                    button {
                        class: "cc-btn cc-btn-primary",
                        onclick: move |_| on_open_ai_settings.call(()),
                        "Open AI Settings"
                    }
                }
            }

            div { class: "cc-card",
                div { class: "cc-row", style: "margin-bottom: 8px;",
                    span { style: "font-size: 13px; font-weight: 700;", "Quick Questions" }
                    button {
                        class: "cc-btn cc-btn-outline",
                        style: "padding: 4px 10px; font-size: 11px;",
                        onclick: move |_| on_open_ai_settings.call(()),
                        "AI Settings"
                    }
                }
                div { style: "display: flex; flex-wrap: wrap; gap: 6px;",
                    for q in quick_prompts {
                        button {
                            class: "cc-chip",
                            style: "cursor: pointer;",
                            onclick: move |_| prompt_input.set(q.to_string()),
                            "{q}"
                        }
                    }
                }
            }

            div { class: "cc-card", style: "display: flex; flex-direction: column; gap: 10px;",
                div { class: "cc-row",
                    span { style: "font-size: 14px; font-weight: 700;", "Conversation" }
                    if !messages.is_empty() {
                        button {
                            class: "cc-btn cc-btn-outline",
                            style: "padding: 4px 10px; font-size: 11px;",
                            onclick: move |_| {
                                let svc = state.svc();
                                let _ = AiRepository::new(&svc.db)
                                    .clear_messages(crate::services::DEFAULT_USER_ID);
                                let next = *reload_tick.read() + 1;
                                reload_tick.set(next);
                            },
                            "Clear"
                        }
                    }
                }

                if messages.is_empty() {
                    p { style: "font-size: 13px; color: var(--cc-text-muted); margin: 8px 0;",
                        "Ask anything about your meals, budget, protein, walking, or weight trend. Calorie Cup injects your actual daily SQLite context automatically."
                    }
                } else {
                    div { style: "display: flex; flex-direction: column; gap: 8px; max-height: 360px; overflow-y: auto;",
                        for msg in messages {
                            div {
                                style: if msg.role == AiChatRole::User {
                                    "align-self: flex-end; max-width: 85%; background: var(--cc-primary); color: #fff; padding: 10px 14px; border-radius: 16px 16px 4px 16px; font-size: 13px;"
                                } else {
                                    "align-self: flex-start; max-width: 90%; background: var(--cc-surface-muted); padding: 10px 14px; border-radius: 16px 16px 16px 4px; font-size: 13px; white-space: pre-wrap;"
                                },
                                "{msg.content}"
                            }
                        }
                    }
                }

                div { style: "display: flex; gap: 8px; margin-top: 6px;",
                    input {
                        class: "cc-input",
                        placeholder: "Ask your nutrition coach...",
                        value: "{prompt_input}",
                        oninput: move |e| prompt_input.set(e.value()),
                    }
                    button {
                        class: "cc-btn cc-btn-primary",
                        disabled: *sending.read() || prompt_input.read().trim().is_empty(),
                        onclick: move |_| {
                            let q = prompt_input.read().trim().to_string();
                            if q.is_empty() {
                                return;
                            }
                            sending.set(true);
                            prompt_input.set(String::new());
                            let svc = state.svc();
                            spawn(async move {
                                match svc.ask_ai_coach(&q).await {
                                    Ok(_) => {
                                        let next = *reload_tick.read() + 1;
                                        reload_tick.set(next);
                                    }
                                    Err(e) => {
                                        state.notify(format!("AI Coach error: {}", e));
                                    }
                                }
                                sending.set(false);
                            });
                        },
                        if *sending.read() { "..." } else { "Send" }
                    }
                }
            }
        }
    }
}
