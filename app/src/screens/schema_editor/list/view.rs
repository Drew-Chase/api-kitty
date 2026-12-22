use std::ops::Range;

use gpui_kit::{
    AnyElement, App, Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Role,
    SharedString, StatefulInteractiveElement, Styled, Window,
    component::scroll::{ScrollableElement, ScrollbarAxis},
    div,
    prelude::FluentBuilder,
    px, uniform_list,
};
use kitten_ui::pixel::FocusRing;
use kitten_ui::prelude::*;

use crate::screens::schema_editor::dialogs::Purpose;
use crate::screens::schema_editor::edit::schema_pointer;
use crate::screens::schema_editor::model::clip;

use super::{ListDialog, SchemaListPanel};

impl Render for SchemaListPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let filter = TextField::new(&self.filter)
            .accessible_label("Filter schemas")
            .icon(Icon::Search);
        let add = IconButton::new("add-schema", Icon::Plus, "Add schema")
            .disabled(!self.can_edit())
            .on_click(cx.listener(|panel, _, window, cx| {
                panel.open_name_dialog(Purpose::AddSchema, window, cx);
            }));
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .text_color(cx.colors().text)
            .when(self.shown.is_empty(), |panel| panel.track_focus(&self.focus))
            .child(
                toolbar()
                    .px(px(10.))
                    .child(div().flex_1().min_w_0().child(filter))
                    .child(add),
            )
            .child(self.content(window, cx))
            .children(self.open_dialog(cx))
    }
}

impl SchemaListPanel {
    fn row(&self, row: usize, cx: &Context<Self>) -> AnyElement {
        let name = self.name_at(row).unwrap_or_default();
        let is_selected = self.selected(cx) == Some(name);
        let uses = is_selected.then(|| self.usages.read(cx).of(name)).flatten();
        let uses = uses.map(|found| note(count_uses(found.len())).color(cx.colors().muted));
        let item = Row::tree(("schema", row), 0)
            .accessible_label(SharedString::from(clip(name)))
            .selected(is_selected)
            .tab_stop(false)
            .child(div().w(px(0.)).mr(px(-4.)))
            .child(icon(Icon::Braces))
            .child(div().flex_1().min_w_0().child(code(clip(name)).truncate()))
            .on_click(cx.listener(move |panel, _, window, cx| {
                panel.focus.focus(window, cx);
                panel.select_row(row, cx);
            }));
        let item = match uses {
            Some(uses) => item.trailing(uses),
            None => item,
        };
        div()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |panel, _, window, cx| {
                    panel.focus.focus(window, cx);
                    panel.select_row(row, cx);
                }),
            )
            .child(item)
            .into_any_element()
    }

    fn menu(panel: &Entity<Self>, cx: &App) -> Menu {
        let view = panel.read(cx);
        let Some(name) = view.selected(cx).map(str::to_owned) else {
            return Menu::new().item(MenuItem::new("Choose a schema first"));
        };
        let is_locked = !view.can_edit();
        let (rename, reveal, delete) = (panel.clone(), panel.clone(), panel.clone());
        let revealed = schema_pointer(&name);
        Menu::new()
            .item(
                MenuItem::new("Rename")
                    .icon(Icon::Pencil)
                    .shortcut("F2")
                    .disabled(is_locked)
                    .on_select(move |_, window, cx| {
                        rename.update(cx, |panel, cx| panel.rename_selected(window, cx));
                    }),
            )
            .item(
                MenuItem::new("Show in source")
                    .icon(Icon::Code)
                    .on_select(move |_, _, cx| {
                        let at = revealed.clone();
                        reveal.update(cx, |panel, cx| {
                            if let Some(document) = &panel.document {
                                document.update(cx, |document, cx| document.reveal(at, cx));
                            }
                        });
                    }),
            )
            .separator()
            .item(
                MenuItem::new("Delete")
                    .icon(Icon::Trash)
                    .danger()
                    .disabled(is_locked)
                    .on_select(move |_, _, cx| {
                        delete.update(cx, |panel, cx| panel.delete(name.clone(), false, cx));
                    }),
            )
    }

    fn list(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let rows = uniform_list(
            "schemas",
            self.shown.len(),
            cx.processor(|panel, rows: Range<usize>, _, cx| rows.map(|row| panel.row(row, cx)).collect::<Vec<_>>()),
        )
        .size_full()
        .track_scroll(&self.scroll);
        let panel = cx.entity();
        let shows_focus = self.focus.is_focused(window) && window.last_input_was_keyboard();
        div()
            .id("schema-list")
            .role(Role::List)
            .aria_label("Schemas")
            .relative()
            .grid()
            .grid_cols(1)
            .grid_rows(1)
            .flex_1()
            .min_h_0()
            .track_focus(&self.focus.clone().tab_index(0).tab_stop(true))
            .on_key_down(cx.listener(Self::on_key))
            .child(ContextMenu::new("schema-menu", move |_, cx| Self::menu(&panel, cx)).child(rows))
            .scrollbar(&self.scroll, ScrollbarAxis::Vertical)
            .children(FocusRing::Inside.when(shows_focus, cx))
            .into_any_element()
    }

    fn content(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some(snapshot) = &self.snapshot else {
            return EmptyState::plain()
                .message("Open a spec to see its schemas.")
                .into_any_element();
        };
        if snapshot.outline.schemas.is_empty() && !self.can_edit() {
            return EmptyState::plain()
                .message("This spec has a syntax error. Fix it to see its schemas.")
                .into_any_element();
        }
        if snapshot.outline.schemas.is_empty() {
            return EmptyState::new(Mascot::Idle, "No schemas yet")
                .message("A schema describes data once, so several endpoints can share it.")
                .action(self.add_button(cx))
                .into_any_element();
        }
        if self.shown.is_empty() {
            return EmptyState::plain()
                .message("No schema has that name.")
                .into_any_element();
        }
        self.list(window, cx)
    }

    fn add_button(&self, cx: &Context<Self>) -> Button {
        Button::new("add-first-schema", "Add schema")
            .icon(Icon::Plus)
            .disabled(!self.can_edit())
            .on_click(cx.listener(|panel, _, window, cx| panel.open_name_dialog(Purpose::AddSchema, window, cx)))
    }

    fn open_dialog(&self, cx: &Context<Self>) -> Option<AnyElement> {
        match self.dialog.as_ref()? {
            ListDialog::Name { view, .. } => Some(view.clone().into_any_element()),
            ListDialog::Delete { name, uses } => Some(delete_dialog(name, *uses, cx).into_any_element()),
        }
    }
}

fn delete_dialog(name: &str, uses: usize, cx: &Context<SchemaListPanel>) -> Dialog {
    let deleted = name.to_owned();
    let name = clip(name);
    let places = if uses == 1 {
        "1 place"
    } else {
        &format!("{uses} places")
    };
    let verb = if uses == 1 { "uses" } else { "use" };
    let text = format!("{places} still {verb} {name}. Their links will stop working until you change them.");
    Dialog::new("delete-schema", format!("Delete {name}?"))
        .width(440.)
        .on_close(cx.listener(|panel, (), _, cx| panel.close_dialog(cx)))
        .child(div().p(px(14.)).child(Notice::new(Icon::Warn, text)))
        .footer(spacer())
        .footer(Button::new("keep", "Keep it").on_click(cx.listener(|panel, _, _, cx| panel.close_dialog(cx))))
        .footer(
            Button::new("delete-anyway", "Delete anyway")
                .danger()
                .on_click(cx.listener(move |panel, _, _, cx| panel.delete(deleted.clone(), true, cx))),
        )
}

fn count_uses(count: usize) -> String {
    if count == 1 {
        "1 use".to_owned()
    } else {
        format!("{count} uses")
    }
}
