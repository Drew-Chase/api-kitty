use std::path::Path;
use std::rc::Rc;

use gpui_kit::{
    App, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Role, StatefulInteractiveElement, Styled,
    Window, div, prelude::FluentBuilder, px,
};
use kitten_storage::Timestamp;
use kitten_ui::layout::column;
use kitten_ui::pixel::{FocusRing, PixelStyled};
use kitten_ui::prelude::*;

use super::path::shorten_path;
use super::when::{describe_age, describe_endpoints};
use crate::state::RecentSpec;

const PATH_CHARS: usize = 46;
const ROW_HEIGHT: f32 = 66.;

pub fn recent_item(
    index: usize,
    spec: &RecentSpec,
    now: Timestamp,
    open: impl Fn(&mut Window, &mut App) + 'static,
    forget: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let colors = cx.colors();
    let focus = window
        .use_keyed_state(("recent-focus", index), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let file_name = file_name_of(&spec.path);
    let path = shorten_path(&spec.path.to_string_lossy(), PATH_CHARS);
    let missing = spec.is_missing;
    let open = Rc::new(open);
    let open_on_key = open.clone();
    let details = if missing {
        note("Missing").color(colors.delete)
    } else {
        note(describe_endpoints(spec.endpoint_count).unwrap_or_default()).color(colors.text)
    };
    let age = note(describe_age(spec.opened_at, now)).color(colors.muted);
    let forget_button = missing.then(|| {
        IconButton::new(("forget", index), Icon::Close, "Remove from recent list")
            .on_click(move |_, window, cx| forget(window, cx))
    });
    let body = column()
        .flex_1()
        .min_w_0()
        .child(code(file_name.clone()).bold().truncate())
        .child(note(path).color(colors.muted));
    let meta = column().flex_none().items_end().child(details).child(age);
    div()
        .id(("recent", index))
        .role(Role::Button)
        .aria_label(format!("Open {file_name}"))
        .relative()
        .flex()
        .items_center()
        .gap(px(12.))
        .h(px(ROW_HEIGHT))
        .px(px(14.))
        .line_below(cx)
        .track_focus(&focus)
        .tab_index(0)
        .tab_stop(!missing)
        .when(!missing, |row| {
            row.cursor_pointer()
                .hover(|row| row.bg(colors.hover))
                .on_click(move |_, window, cx| open(window, cx))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter" {
                        open_on_key(window, cx);
                    }
                })
        })
        .child(icon(Icon::File).color(if missing { colors.muted } else { colors.primary }))
        .child(body)
        .child(meta)
        .children(forget_button)
        .children(FocusRing::Inside.when(focus.is_focused(window), cx))
}

fn file_name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}
