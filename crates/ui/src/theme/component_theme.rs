use std::sync::Arc;

use gpui_kit::{
    App, Hsla,
    component::{Theme as ComponentTheme, ThemeColor, ThemeMode, highlighter::HighlightTheme},
    px,
};
use serde_json::json;

use super::{Appearance, Colors, Theme};
use crate::fonts;

pub(super) fn apply(theme: &Theme, cx: &mut App) {
    let mode = match theme.appearance {
        Appearance::Dark => ThemeMode::Dark,
        Appearance::Light => ThemeMode::Light,
    };
    ComponentTheme::change(mode, None, cx);
    ComponentTheme::update(cx, |component| {
        apply_colors(&mut component.colors, theme.colors());
        component.highlight_theme = Arc::new(highlight_theme(theme.colors(), mode));
        component.font_family = fonts::MONO.into();
        component.mono_font_family = fonts::MONO.into();
        component.mono_font_size = px(theme.code_size);
        component.radius = px(0.);
        component.radius_lg = px(0.);
        component.shadow = false;
        component.focus_ring = false;
    });
}

fn apply_colors(target: &mut ThemeColor, colors: &Colors) {
    apply_surfaces(target, colors);
    apply_buttons(target, colors);
    apply_lists(target, colors);
    apply_signals(target, colors);
}

fn apply_surfaces(target: &mut ThemeColor, colors: &Colors) {
    target.background = colors.panel;
    target.foreground = colors.text;
    target.muted = colors.raised;
    target.muted_foreground = colors.muted;
    target.border = colors.border;
    target.window_border = colors.border;
    target.input = colors.control;
    target.ring = colors.accent;
    target.caret = colors.text;
    target.selection = colors.accent.opacity(0.35);
    target.popover = colors.panel;
    target.popover_foreground = colors.text;
    target.overlay = colors.shadow.opacity(0.72);
    target.title_bar = colors.raised;
    target.title_bar_border = colors.border;
    target.status_bar = colors.raised;
    target.status_bar_border = colors.border;
    target.scrollbar = colors.panel.opacity(0.);
    target.scrollbar_thumb = colors.control.opacity(0.7);
    target.scrollbar_thumb_hover = colors.control;
    target.link = colors.primary;
    target.link_hover = colors.primary;
    target.link_active = colors.primary_shade;
    target.drag_border = colors.primary;
    target.drop_target = colors.primary.opacity(0.28);
}

fn apply_buttons(target: &mut ThemeColor, colors: &Colors) {
    target.primary = colors.primary;
    target.primary_hover = colors.primary;
    target.primary_active = colors.primary_shade;
    target.primary_foreground = colors.on_primary;
    target.secondary = colors.raised;
    target.secondary_hover = colors.hover;
    target.secondary_active = colors.selected;
    target.secondary_foreground = colors.text;
    target.accent = colors.hover;
    target.accent_foreground = colors.text;
    target.button = colors.raised;
    target.button_hover = colors.hover;
    target.button_active = colors.selected;
    target.button_foreground = colors.text;
    target.button_primary = colors.primary;
    target.button_primary_hover = colors.primary;
    target.button_primary_active = colors.primary_shade;
    target.button_primary_foreground = colors.on_primary;
}

fn apply_lists(target: &mut ThemeColor, colors: &Colors) {
    target.list = colors.panel;
    target.list_head = colors.raised;
    target.list_even = colors.panel;
    target.list_hover = colors.hover;
    target.list_active = colors.selected;
    target.list_active_border = colors.primary;
    target.list_highlight_foreground = colors.primary;
    target.table = colors.panel;
    target.table_head = colors.panel;
    target.table_head_foreground = colors.muted;
    target.table_hover = colors.hover;
    target.table_active = colors.selected;
    target.table_active_border = colors.primary;
    target.table_row_border = colors.border;
    target.tab_bar = colors.raised;
    target.tab = colors.raised;
    target.tab_foreground = colors.muted;
    target.tab_active = colors.panel;
    target.tab_active_foreground = colors.text;
}

fn apply_signals(target: &mut ThemeColor, colors: &Colors) {
    target.danger = colors.delete;
    target.danger_hover = colors.delete;
    target.danger_active = colors.delete;
    target.warning = colors.client;
    target.success = colors.ok;
    target.info = colors.redirect;
    target.red = colors.server;
    target.yellow = colors.client;
    target.green = colors.ok;
    target.blue = colors.redirect;
    target.cyan = colors.syn_key;
    target.magenta = colors.patch;
}

fn highlight_theme(colors: &Colors, mode: ThemeMode) -> HighlightTheme {
    let ink = |color: Hsla| json!({ "color": color });
    let definition = json!({
        "name": "API Kitten",
        "appearance": mode,
        "style": {
            "editor.background": colors.sunken,
            "editor.foreground": colors.text,
            "editor.active_line.background": colors.hover.opacity(0.4),
            "editor.line_number": colors.muted,
            "editor.active_line_number": colors.text,
            "editor.gutter.background": colors.sunken,
            "editor.invisible": colors.border,
            "error": colors.server,
            "warning": colors.client,
            "info": colors.redirect,
            "success": colors.ok,
            "hint": colors.muted,
            "syntax": {
                "property": ink(colors.syn_key),
                "string": ink(colors.syn_string),
                "string.escape": ink(colors.syn_string),
                "number": ink(colors.syn_number),
                "boolean": ink(colors.syn_bool),
                "constant": ink(colors.syn_bool),
                "comment": ink(colors.syn_comment),
                "punctuation": ink(colors.muted),
                "operator": ink(colors.muted),
                "type": ink(colors.syn_bool),
                "label": ink(colors.syn_number),
                "keyword": ink(colors.syn_bool),
                "attribute": ink(colors.syn_number),
            }
        }
    });
    serde_json::from_value(definition).expect("the highlight theme matches the library's format")
}

#[cfg(test)]
#[path = "../../tests/theme/component_theme.rs"]
mod tests;
