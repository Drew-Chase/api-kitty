use std::time::Duration;

use gpui_kit::{Context, EventEmitter};
use kitten_http::RequestOptions;
use kitten_storage::Settings;

use super::appearance;
use crate::services::Services;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsEvent {
    Changed,
    Failed(String),
}

pub struct AppSettings {
    services: Services,
    current: Settings,
}

impl EventEmitter<SettingsEvent> for AppSettings {}

impl AppSettings {
    pub(super) fn new(services: Services, current: Settings, cx: &mut Context<Self>) -> Self {
        appearance::apply(&current, cx);
        Self { services, current }
    }

    pub fn current(&self) -> &Settings {
        &self.current
    }

    pub fn update(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        let mut wanted = self.current.clone();
        change(&mut wanted);
        if wanted == self.current {
            return;
        }
        self.show(wanted.clone(), cx);
        let saved = self.services.files.run(move |storage| storage.save_settings(&wanted));
        cx.spawn(async move |settings, cx| {
            if let Some(Err(error)) = saved.wait().await {
                let failed = SettingsEvent::Failed(format!("Settings were not saved: {error}"));
                let _ = settings.update(cx, |_, cx| cx.emit(failed));
            }
        })
        .detach();
    }

    pub fn follow_system_appearance(&self, cx: &mut Context<Self>) {
        appearance::apply(&self.current, cx);
    }

    pub(crate) fn request_options(&self) -> RequestOptions {
        RequestOptions {
            timeout: Duration::from_secs(self.current.request_timeout_seconds.max(1)),
            follow_redirects: self.current.follow_redirects,
            verify_tls: self.current.verify_tls,
            ..RequestOptions::default()
        }
    }

    fn show(&mut self, settings: Settings, cx: &mut Context<Self>) {
        self.current = settings;
        appearance::apply(&self.current, cx);
        cx.emit(SettingsEvent::Changed);
        cx.notify();
    }
}

#[cfg(test)]
#[path = "../../tests/state/settings.rs"]
mod tests;
