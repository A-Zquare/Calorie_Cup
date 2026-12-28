use std::sync::Arc;

use dioxus::prelude::*;

use crate::models::{PendingFoodEstimate, ThemeMode};
use crate::native::create_native_bridge;
use crate::services::{AppService, DashboardSnapshot};

#[derive(Clone, Copy)]
pub struct AppState {
    pub service: Signal<Arc<AppService>>,
    pub snapshot: Signal<DashboardSnapshot>,
    pub theme: Signal<ThemeMode>,
    pub pending_estimate: Signal<Option<PendingFoodEstimate>>,
    pub banner_message: Signal<Option<String>>,
}

impl AppState {
    pub fn svc(&self) -> Arc<AppService> {
        self.service.read().clone()
    }

    pub fn refresh(&mut self) {
        let svc = self.svc();
        match svc.load_dashboard_snapshot() {
            Ok(snap) => {
                let theme_mode = snap.user.theme_mode;
                self.snapshot.set(snap);
                self.theme.set(theme_mode);
            }
            Err(e) => {
                self.banner_message
                    .set(Some(format!("Failed to refresh dashboard: {}", e)));
            }
        }
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.banner_message.set(Some(msg.into()));
    }

    pub fn clear_banner(&mut self) {
        self.banner_message.set(None);
    }
}

pub fn init_app_state() -> Result<AppState, String> {
    let bridge = create_native_bridge();
    let service = Arc::new(AppService::initialize(bridge).map_err(|e| e.to_string())?);
    let snap = service
        .load_dashboard_snapshot()
        .map_err(|e| e.to_string())?;
    let theme_mode = snap.user.theme_mode;

    Ok(AppState {
        service: Signal::new(service),
        snapshot: Signal::new(snap),
        theme: Signal::new(theme_mode),
        pending_estimate: Signal::new(None),
        banner_message: Signal::new(None),
    })
}
