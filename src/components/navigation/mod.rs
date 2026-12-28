use dioxus::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabRoute {
    Home,
    Food,
    AiCoach,
    Progress,
    Profile,
}

#[component]
pub fn BottomNavBar(active: TabRoute, on_select: EventHandler<TabRoute>) -> Element {
    let tabs = [
        (TabRoute::Home, "Home", "🏠"),
        (TabRoute::Food, "Food", "🍽️"),
        (TabRoute::AiCoach, "AI Coach", "🍵"),
        (TabRoute::Progress, "Progress", "📈"),
        (TabRoute::Profile, "Profile", "👤"),
    ];

    rsx! {
        nav { class: "cc-bottom-nav",
            for (route, label, icon) in tabs {
                button {
                    class: if active == route { "cc-nav-item cc-nav-item-active" } else { "cc-nav-item" },
                    onclick: move |_| on_select.call(route),
                    span { style: "font-size: 16px; line-height: 1;", "{icon}" }
                    span { "{label}" }
                }
            }
        }
    }
}
