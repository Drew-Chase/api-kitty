use gpui_kit::{
    App, Context, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Styled, Window,
    WindowControlArea, div, prelude::FluentBuilder, px,
};
use kitten_ui::{
    frame::{self, WindowButtons},
    pixel::unsaved_marker,
    prelude::*,
};

use super::Shell;
use super::menus::shortcut_of;
use crate::commands::{self, OpenPalette, Quit};

const WORDMARK_SIZE: f32 = 20.;
const TRAFFIC_LIGHTS_WIDTH: f32 = 72.;

impl Shell {
    pub(super) fn title_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let menus = MenuBar::new("menus").menus(self.menus(cx));
        let brand = line()
            .flex_none()
            .h_full()
            .gap(px(14.))
            .pr(px(12.))
            .child(logo())
            .child(subheading("kitten").size(WORDMARK_SIZE));
        let supported = self.window_frame.supported(window);
        let buttons = self.window_frame.has_app_buttons(window).then(|| {
            WindowButtons::new(|_, window, cx| window.dispatch_action(Box::new(Quit), cx))
                .can_minimize(supported.minimize)
                .can_maximize(supported.maximize)
        });
        let name = file_name(self.state.active_document(cx).as_ref().map(|open| open.read(cx)), cx);
        frame::title_bar(cx)
            .when(self.window_frame.has_traffic_lights(window), |bar| {
                bar.pl(px(TRAFFIC_LIGHTS_WIDTH))
            })
            .when(buttons.is_none(), |bar| bar.pr(px(8.)))
            .child(moves_window(brand, cx))
            .child(menus)
            .child(moves_window(name, cx))
            .children(self.server_choice(cx))
            .child(search_button(cx))
            .children(buttons)
    }
}

fn search_button(cx: &App) -> Button {
    let button = Button::new("search-button", "Search")
        .icon(Icon::Search)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenPalette), cx));
    match shortcut_of(&commands::all(), &OpenPalette, cx) {
        Some(keys) => button.shortcut(keys),
        None => button,
    }
}

fn file_name(document: Option<&crate::state::OpenDocument>, cx: &App) -> Div {
    let name = document.map(|document| {
        let file = document.path().filter(|_| document.outline().name.is_some());
        let file = file.map(|_| note(document.file_name()).color(cx.colors().muted).truncate());
        line()
            .min_w_0()
            .gap(px(8.))
            .child(subheading(document.display_name()).truncate())
            .children(file)
            .when(document.is_dirty(), |name| name.child(unsaved_marker(cx)))
    });
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .children(name)
}

fn moves_window(area: Div, cx: &mut Context<Shell>) -> Div {
    let area = area.window_control_area(WindowControlArea::Drag);
    if cfg!(windows) {
        return area;
    }
    let pressed = cx.listener(|shell, event: &MouseDownEvent, window, _| {
        shell.may_drag_window = event.click_count == 1;
        if event.click_count == 2 {
            double_click(shell.window_frame.supported(window).maximize, window);
        }
    });
    let moved = cx.listener(|shell, _, window, _| {
        if std::mem::take(&mut shell.may_drag_window) {
            window.start_window_move();
        }
    });
    area.on_mouse_down(MouseButton::Left, pressed)
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|shell, _, _, _| shell.may_drag_window = false),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|shell, _, _, _| shell.may_drag_window = false),
        )
        .on_mouse_move(moved)
        .when(cfg!(target_os = "linux"), |area| {
            area.on_mouse_down(MouseButton::Right, |event, window, _| {
                if window.window_controls().window_menu {
                    window.show_window_menu(event.position);
                }
            })
        })
}

fn double_click(can_maximize: bool, window: &Window) {
    if cfg!(target_os = "macos") {
        window.titlebar_double_click();
    } else if can_maximize {
        window.zoom_window();
    }
}
