use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use kitten_ui::prelude::*;
use kitten_ui::scroll;
use serde_json::Value;

use super::{PanelDialog, SchemaPanel};
use crate::commands::{CloseSpec, Quit, SaveSpec, SaveSpecAs};
use crate::screens::schema_editor::model::clip;
use crate::screens::schema_editor::model::kind::{Shape, kind_of};
use crate::screens::schema_editor::model::label::type_label;
use crate::screens::schema_editor::usage_list::usage_section;

const DETAILS_HEIGHT: f32 = 240.;

impl Render for SchemaPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_list = !self.rows.is_empty();
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .text_color(cx.colors().text)
            .when(!has_list, |panel| panel.track_focus(&self.focus))
            .capture_action(cx.listener(|panel, _: &SaveSpec, _, cx| panel.commit_form(cx)))
            .capture_action(cx.listener(|panel, _: &SaveSpecAs, _, cx| panel.commit_form(cx)))
            .capture_action(cx.listener(|panel, _: &CloseSpec, _, cx| panel.commit_form(cx)))
            .capture_action(cx.listener(|panel, _: &Quit, _, cx| panel.commit_form(cx)))
            .child(self.content(window, cx))
            .children(self.open_dialog())
    }
}

impl SchemaPanel {
    fn content(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let root = self.root();
        let schema = root.as_ref().and_then(|root| self.value(root));
        let Some(schema) = schema else {
            return div()
                .flex()
                .flex_col()
                .size_full()
                .min_h_0()
                .children(self.syntax_notice(cx))
                .child(div().flex_1().min_h_0().child(self.nothing_to_show()))
                .into_any_element();
        };
        let usages = self.usages.read(cx);
        let found = self.schema.as_deref().and_then(|name| usages.of(name));
        let below = scroll::vertical("schema-details")
            .w_full()
            .flex_1()
            .min_h(px(DETAILS_HEIGHT))
            .children(self.form.as_ref().map(|form| form.view.clone()))
            .child(usage_section(found, self.shown_usages, !self.can_edit(), cx));
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .children(self.syntax_notice(cx))
            .child(self.header(schema, cx))
            .when(!self.rows.is_empty(), |panel| {
                panel.child(self.property_list(window, cx))
            })
            .child(below)
            .into_any_element()
    }

    fn nothing_to_show(&self) -> AnyElement {
        let empty = EmptyState::plain();
        let empty = match (&self.snapshot, &self.schema) {
            (None, _) => empty.message("Open a spec to edit its schemas."),
            (Some(_), Some(name)) => empty.message(format!("{} is no longer in the spec.", clip(name))),
            (Some(_), None) if !self.can_edit() => empty.message("Fix the spec to see its schemas."),
            (Some(snapshot), None) if snapshot.outline.schemas.is_empty() => {
                empty.message("Add a schema to describe your data.")
            }
            (Some(_), None) => EmptyState::new(Mascot::Idle, "No schema chosen")
                .message("Choose a schema from the list to see and edit it."),
        };
        empty.into_any_element()
    }

    fn syntax_notice(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let snapshot = self.snapshot.as_ref()?;
        let problem = snapshot.document.syntax_error()?;
        let at = problem.pointer.clone();
        let text = format!(
            "Line {} has a syntax error. Fix it in the source view to edit here. Until then you see the last good version.",
            problem.line
        );
        let show = Button::new("show-syntax-error", "Show in source")
            .on_click(cx.listener(move |panel, _, _, cx| panel.reveal(at.clone(), cx)));
        let notice = Notice::new(Icon::Warn, text).trailing(show);
        Some(div().flex_none().p(px(10.)).child(notice).into_any_element())
    }

    fn header(&self, schema: &Value, cx: &Context<Self>) -> AnyElement {
        let name = clip(self.schema.as_deref().unwrap_or_default());
        let description = schema.get("description").and_then(Value::as_str);
        let description = description.map(|text| clip(&text.replace(['\n', '\r'], " ")));
        let back = self.selected.is_some().then(|| {
            IconButton::new("edit-schema", Icon::Pencil, format!("Edit {name} itself"))
                .on_click(cx.listener(|panel, _, window, cx| panel.select(None, window, cx)))
        });
        let home = self.root().and_then(|root| self.home_of(&root));
        let add = home.map(|home| {
            Button::new("add-property", "Add property")
                .icon(Icon::Plus)
                .disabled(!self.can_edit())
                .on_click(cx.listener(move |panel, _, window, cx| panel.add_property(home.clone(), window, cx)))
        });
        let title = line()
            .h(px(28.))
            .child(div().min_w_0().child(heading(name).truncate()))
            .child(Chip::new(root_label(schema)))
            .children(back);
        div()
            .flex()
            .flex_none()
            .items_start()
            .gap(px(12.))
            .p(px(12.))
            .line_below(cx)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(title)
                    .children(description.map(|text| code(text).truncate().color(cx.colors().muted))),
            )
            .children(add)
            .into_any_element()
    }

    fn open_dialog(&self) -> Option<AnyElement> {
        Some(match self.dialog.as_ref()? {
            PanelDialog::Name { view, .. } => view.clone().into_any_element(),
            PanelDialog::Link { view, .. } => view.clone().into_any_element(),
        })
    }
}

fn root_label(schema: &Value) -> String {
    let kind = match Shape::of(schema) {
        Shape::Described(keywords) if !keywords.contains_key("enum") => kind_of(keywords),
        _ => None,
    };
    kind.map_or_else(|| type_label(schema), |kind| kind.name().to_owned())
}
