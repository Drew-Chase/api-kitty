use gpui_kit::{Context, ElementId, IntoElement, ParentElement, Styled, div, px};
use kitten_ui::prelude::*;

use super::{EndpointEditorPanel, Section};
use crate::screens::endpoint_editor::edits::content::set_schema;
use crate::screens::endpoint_editor::model::SchemaRow;
use crate::screens::endpoint_editor::place::is_3_0;
use crate::screens::endpoint_editor::schema::with_null;

impl EndpointEditorPanel {
    pub(super) fn schema_chip<I: Into<ElementId>>(
        &self,
        id: I,
        schema: &SchemaRow,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<I> {
        let chip = Chip::new(schema.label.clone());
        let chip = match &schema.referenced {
            Some(name) => {
                let name = name.clone();
                let open = cx.listener(move |panel: &mut Self, _, _, cx| panel.open_schema(name.clone(), cx));
                chip.icon(Icon::Link).on_click(id, open)
            }
            None => chip,
        };
        div().flex().min_w_0().overflow_hidden().p(px(2.)).child(chip)
    }

    pub(super) fn change_schema_button(
        &self,
        id: impl Into<ElementId>,
        section: Section,
        schema: &SchemaRow,
        cx: &mut Context<Self>,
    ) -> Button {
        let holder = schema.holder.clone();
        Button::new(id, "Change schema")
            .icon(Icon::Braces)
            .on_click(cx.listener(move |panel, _, window, cx| {
                panel.open_picker(section, holder.clone(), window, cx);
            }))
    }

    pub(super) fn null_checkbox<I: Into<ElementId>>(
        &self,
        id: I,
        section: Section,
        schema: &SchemaRow,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<I>> {
        let holder = schema.holder.clone();
        let checkbox = Checkbox::new(id, schema.may_be_null?).label("Can be null");
        Some(checkbox.on_change(cx.listener(move |panel, on: &bool, _, cx| {
            let (holder, on) = (holder.clone(), *on);
            let Some(snapshot) = panel.snapshot(cx) else { return };
            let Some(before) = holder.read(&snapshot.document).cloned() else {
                return;
            };
            let after = with_null(&before, on, is_3_0(&snapshot.document));
            panel.act(
                section,
                move |spec, _| set_schema(spec, &holder, Some(&before), after),
                cx,
            );
        })))
    }
}
