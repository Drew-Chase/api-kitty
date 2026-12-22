use gpui_kit::{Context, IntoElement, ParentElement, Styled, div, px};
use kitten_ui::prelude::*;

use super::SettingsDialog;
use super::row::setting_row;

const CODE_SIZES: [u16; 9] = [10, 11, 12, 13, 14, 15, 16, 18, 20];
const SAMPLE: &str = "{ \"name\": \"Mochi\", \"mood\": \"playful\", \"treats\": 3 }";

pub fn code_sizes(current: u16) -> Vec<u16> {
    let mut sizes = CODE_SIZES.to_vec();
    if !sizes.contains(&current) {
        sizes.push(current);
        sizes.sort_unstable();
    }
    sizes
}

pub(super) fn code_size_row(
    dialog: &SettingsDialog,
    id: &'static str,
    cx: &mut Context<SettingsDialog>,
) -> impl IntoElement + use<> {
    let current = dialog.state.settings.read(cx).current().code_font_size;
    let sizes = code_sizes(current);
    let selected = sizes.iter().position(|size| *size == current);
    let labels: Vec<_> = sizes.iter().map(|size| format!("{size} px")).collect();
    let select = Select::new(id, "Code size", selected)
        .options(labels)
        .width(px(112.))
        .on_select(cx.listener(move |dialog, index: &usize, _, cx| {
            if let Some(size) = sizes.get(*index).copied() {
                dialog.change(move |settings| settings.code_font_size = size, cx);
            }
        }));
    setting_row("Code size", "JSON, YAML and tables", select, cx)
}

impl SettingsDialog {
    pub(super) fn editor_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let size = self.state.settings.read(cx).current().code_font_size;
        let sample = div().p(px(12.)).child(
            div()
                .p(px(12.))
                .pixel_box(PixelBox::sunken(cx))
                .child(code(SAMPLE).size(f32::from(size.clamp(8, 32))).wrap()),
        );
        div()
            .flex()
            .flex_col()
            .child(code_size_row(self, "editor-code-size", cx))
            .child(sample)
    }
}
