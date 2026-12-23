#[cfg(target_os = "linux")]
mod x11;

#[cfg(target_os = "linux")]
use gpui_kit::AppContext;
use gpui_kit::{App, Decorations, Task, Window, WindowControls, WindowDecorations};

pub const CHANGES_WHILE_OPEN: bool = cfg!(target_os = "linux");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Platform {
    Linux,
    MacOs,
    Windows,
}

const PLATFORM: Platform = if cfg!(target_os = "macos") {
    Platform::MacOs
} else if cfg!(windows) {
    Platform::Windows
} else {
    Platform::Linux
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupportedButtons {
    pub minimize: bool,
    pub maximize: bool,
}

pub struct WindowFrame {
    is_system: bool,
    supported: Option<SupportedButtons>,
}

impl WindowFrame {
    pub fn of_new_window(is_system: bool) -> Self {
        Self {
            is_system,
            supported: None,
        }
    }

    pub fn change(&mut self, is_system: bool) -> bool {
        let changes = CHANGES_WHILE_OPEN && self.is_system != is_system;
        if changes {
            self.is_system = is_system;
        }
        changes
    }

    pub fn set_supported(&mut self, supported: SupportedButtons) {
        self.supported = Some(supported);
    }

    pub fn supported(&self, window: &Window) -> SupportedButtons {
        self.supported.unwrap_or_else(|| {
            let WindowControls { minimize, maximize, .. } = window.window_controls();
            SupportedButtons { minimize, maximize }
        })
    }

    pub fn has_app_buttons(&self, window: &Window) -> bool {
        let is_drawn_by_system = window.window_decorations() == Decorations::Server;
        needs_app_buttons(PLATFORM, self.is_system, is_drawn_by_system)
    }

    pub fn has_traffic_lights(&self, window: &Window) -> bool {
        shares_bar_with_traffic_lights(PLATFORM, self.is_system, window.is_fullscreen())
    }
}

pub fn wanted_decorations(is_system: bool) -> WindowDecorations {
    match is_system {
        true => WindowDecorations::Server,
        false => WindowDecorations::Client,
    }
}

#[cfg(target_os = "linux")]
pub fn ask_window_manager(cx: &App) -> Option<Task<Option<SupportedButtons>>> {
    let is_x11 = cx.compositor_name() == "X11";
    is_x11.then(|| cx.background_spawn(async { x11::supported_buttons() }))
}

#[cfg(not(target_os = "linux"))]
pub fn ask_window_manager(_: &App) -> Option<Task<Option<SupportedButtons>>> {
    None
}

fn needs_app_buttons(platform: Platform, is_system: bool, is_drawn_by_system: bool) -> bool {
    match platform {
        Platform::MacOs => false,
        Platform::Windows => !is_system,
        Platform::Linux => !is_system || !is_drawn_by_system,
    }
}

fn shares_bar_with_traffic_lights(platform: Platform, is_system: bool, is_fullscreen: bool) -> bool {
    platform == Platform::MacOs && !is_system && !is_fullscreen
}

#[cfg(test)]
#[path = "../tests/window_frame.rs"]
mod tests;
