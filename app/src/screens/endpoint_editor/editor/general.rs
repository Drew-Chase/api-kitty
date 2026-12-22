use gpui_kit::{Context, IntoElement, ParentElement, Styled, Window, div, px};
use kitten_ui::prelude::*;

use super::adding::Adding;
use super::{EndpointEditorPanel, Section};
use crate::screens::endpoint_editor::edits::{tags, text::write_flag};
use crate::screens::endpoint_editor::field::FieldId;
use crate::screens::endpoint_editor::model::{FormModel, shorten};
use crate::screens::endpoint_editor::place::{Part, Place};

const MOST_SUGGESTED_TAGS: usize = 40;
const HALF: f32 = 220.;

impl EndpointEditorPanel {
    pub(super) fn general(
        &self,
        model: &FormModel,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let half = || div().flex_1().min_w(px(HALF));
        let names = pair()
            .child(half().child(self.field(FieldId::Summary, window, cx)))
            .child(half().child(self.field(FieldId::OperationId, window, cx)));
        let deprecated = Switch::new("deprecated", model.deprecated)
            .accessible_label("Deprecated")
            .on_change(cx.listener(|panel, on: &bool, _, cx| {
                let on = *on;
                panel.act(
                    Section::General,
                    move |spec, key| write_flag(spec, &Place::new(key, Part::Endpoint), "deprecated", on),
                    cx,
                );
            }));
        let switches = pair()
            .child(half().child(Field::new("Tags", self.tags(model, cx))))
            .child(half().child(Field::new("Deprecated", line().h(px(24.)).child(deprecated))));
        let shared = model.shared_path.as_ref().map(|name| {
            let name = shorten(name);
            Notice::new(
                Icon::Link,
                format!(
                    "This whole path is the shared component {name}. Changes here apply everywhere it is used. \
                     Change the method or path in the source view."
                ),
            )
        });
        div()
            .flex_none()
            .child(
                column()
                    .p(px(12.))
                    .gap(px(12.))
                    .line_below(cx)
                    .children(shared)
                    .child(names)
                    .child(self.field(FieldId::Description, window, cx))
                    .child(switches)
                    .children(self.add_form(Adding::is_tag, cx)),
            )
            .children(self.failure_in(Section::General, cx))
    }

    fn tags(&self, model: &FormModel, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chips = model.tags.iter().enumerate().map(|(index, tag)| {
            let removed = tag.clone();
            let remove = cx.listener(move |panel: &mut Self, _, _, cx| {
                let tag = removed.clone();
                panel.act(Section::General, move |spec, key| tags::remove(spec, key, &tag), cx);
            });
            Chip::new(shorten(tag)).on_remove(("tag", index), remove)
        });
        line()
            .flex_wrap()
            .min_h(px(28.))
            .children(chips.collect::<Vec<_>>())
            .child(MenuButton::icon("add-tag", Icon::Plus, "Add tag").menu(self.tag_menu(model, cx)))
    }

    fn tag_menu(&self, model: &FormModel, cx: &mut Context<Self>) -> Menu {
        let known = match &self.document {
            Some(document) => document.read(cx).outline().tags.clone(),
            None => Vec::new(),
        };
        let unused = known.into_iter().filter(|tag| !model.tags.contains(tag));
        let items = unused.take(MOST_SUGGESTED_TAGS).map(|tag| {
            let title = shorten(&tag);
            MenuItem::new(title)
                .icon(Icon::Tag)
                .on_select(cx.listener(move |panel, _, _, cx| {
                    let tag = tag.clone();
                    panel.act(Section::General, move |spec, key| tags::add(spec, key, &tag), cx);
                }))
        });
        let items: Vec<_> = items.collect();
        let has_items = !items.is_empty();
        let menu = Menu::new().items(items);
        let menu = if has_items { menu.separator() } else { menu };
        menu.item(
            MenuItem::new("New tag")
                .icon(Icon::Plus)
                .on_select(cx.listener(|panel, _, window, cx| panel.start_adding(Adding::Tag, window, cx))),
        )
    }
}

fn pair() -> gpui_kit::Div {
    div().flex().flex_wrap().gap(px(12.)).min_w_0()
}
