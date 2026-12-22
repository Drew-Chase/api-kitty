use gpui_kit::{Context, IntoElement, ParentElement, Styled, Window, div, px};
use kitten_ui::prelude::*;

use super::adding::Adding;
use super::{EndpointEditorPanel, Section, shared_notice};
use crate::screens::endpoint_editor::edits::{content, text::write_flag};
use crate::screens::endpoint_editor::model::{BodyRow, FormModel, shorten};
use crate::screens::endpoint_editor::place::{Part, Place};

impl EndpointEditorPanel {
    pub(super) fn body(&self, model: &FormModel, _: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let content = match &model.body {
            Some(body) => self.written_body(body, cx).into_any_element(),
            None => {
                let add = Button::new("add-body", "Add request body")
                    .icon(Icon::Plus)
                    .on_click(cx.listener(|panel, _, _, cx| panel.act(Section::Body, content::add_body, cx)));
                line()
                    .child(subheading("Request body"))
                    .child(spacer())
                    .child(add)
                    .into_any_element()
            }
        };
        div()
            .flex_none()
            .child(div().p(px(10.)).line_below(cx).child(content))
            .children(self.failure_in(Section::Body, cx))
            .children(self.add_form(Adding::is_body_type, cx))
    }

    fn written_body(&self, body: &BodyRow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let required = Checkbox::new("body-required", body.required)
            .accessible_label("The request body is required")
            .disabled(body.problem.is_some())
            .on_change(cx.listener(|panel, on: &bool, _, cx| {
                let on = *on;
                panel.act(
                    Section::Body,
                    move |spec, key| write_flag(spec, &Place::new(key, Part::Body), "required", on),
                    cx,
                );
            }));
        let title = line()
            .child(subheading("Request body"))
            .child(required)
            .child(note("required").color(cx.colors().muted));
        let problem = body.problem.map(|problem| {
            let text = format!("{problem} Fix it in the source view, or remove the request body.");
            Notice::new(Icon::Warn, text)
        });
        column()
            .gap(px(10.))
            .child(title)
            .children(body.shared.as_ref().map(|name| shared_notice(name, "request body")))
            .children(problem)
            .child(self.body_content(body, cx))
    }

    fn body_content(&self, body: &BodyRow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = self.body_type.as_ref();
        let chosen = chosen.and_then(|name| body.content.iter().position(|content| content.name == *name));
        let index = chosen.unwrap_or(0);
        let shown = body.content.get(index);
        let names: Vec<_> = body.content.iter().map(|content| content.name.clone()).collect();
        let options: Vec<_> = names.iter().map(|name| shorten(name)).collect();
        let select = Select::new("body-type", "Content type", shown.map(|_| index))
            .options(options)
            .placeholder("No content type")
            .disabled(names.is_empty())
            .on_select(cx.listener(move |panel, index: &usize, _, cx| {
                panel.body_type = names.get(*index).cloned();
                cx.notify();
            }));
        let schema = shown.map(|content| self.schema_chip("body-schema", &content.schema, cx));
        let change =
            shown.map(|content| self.change_schema_button("change-body-schema", Section::Body, &content.schema, cx));
        let menu = MenuButton::icon("body-menu", Icon::More, "More for the request body")
            .align_right()
            .menu(self.body_menu(shown.map(|content| content.name.clone()), body.problem.is_none(), cx));
        line()
            .flex_wrap()
            .child(select)
            .children(schema)
            .child(spacer())
            .children(change)
            .child(menu)
    }

    fn body_menu(&self, shown: Option<String>, is_readable: bool, cx: &mut Context<Self>) -> Menu {
        let mut menu = Menu::new();
        if is_readable {
            menu = menu.item(
                MenuItem::new("Add content type")
                    .icon(Icon::Plus)
                    .on_select(cx.listener(|panel, _, window, cx| panel.start_adding(Adding::BodyType, window, cx))),
            );
        }
        if let Some(name) = shown {
            let title = format!("Remove {}", shorten(&name));
            menu = menu.item(
                MenuItem::new(title)
                    .icon(Icon::Trash)
                    .on_select(cx.listener(move |panel, _, _, cx| {
                        let name = name.clone();
                        let remove = move |spec: &mut _, key: &_| {
                            content::remove_type(spec, &Place::new(key, Part::Body), &name)
                        };
                        panel.act(Section::Body, remove, cx);
                    })),
            );
        }
        menu.separator().item(
            MenuItem::new("Remove request body")
                .icon(Icon::Trash)
                .danger()
                .on_select(cx.listener(|panel, _, _, cx| panel.act(Section::Body, content::remove_body, cx))),
        )
    }
}
