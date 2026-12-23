use std::ops::Range;

use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window,
    component::scroll::ScrollableElement, div, px, uniform_list,
};
use kitten_ui::prelude::*;

use super::{ImportDialog, report::counted};
use crate::screens::welcome::path::end_of_path;
use crate::state::{Import, Placement};

const NAME_WIDTH: f32 = 220.;
const PATH_CHARS: usize = 58;

impl ImportDialog {
    pub(super) fn placing(&self, cx: &mut Context<Self>) -> AnyElement {
        let import = self.import.read(cx);
        let count = import.placements().len();
        let failed = import.results().len();
        let muted = cx.colors().muted;
        let one_folder = Button::new("one-folder", "Put all in one folder")
            .icon(Icon::Folder)
            .on_click(cx.listener(|dialog, _, _, cx| dialog.import.update(cx, Import::choose_folder_for_all)));
        let bar = line()
            .flex_none()
            .gap(px(12.))
            .p(px(12.))
            .line_below(cx)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(code("Choose where each spec is saved.").wrap()),
            )
            .children((count > 1).then_some(one_folder));
        let failed = (failed > 0).then(|| {
            let text = format!(
                "{} couldn't be read. You'll see why after the import.",
                counted(failed, "collection")
            );
            div()
                .flex_none()
                .px(px(14.))
                .py(px(8.))
                .line_above(cx)
                .child(note(text).color(muted))
        });
        column()
            .size_full()
            .child(bar)
            .child(
                div()
                    .id("import-places-area")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        uniform_list("import-places", count, cx.processor(Self::places))
                            .track_scroll(&self.places)
                            .size_full(),
                    )
                    .vertical_scrollbar(&self.places),
            )
            .children(failed)
            .into_any_element()
    }

    fn places(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Row> {
        let import = self.import.clone();
        let placements = import.read(cx).placements();
        let shown: Vec<_> = range
            .filter_map(|index| Some((index, describe(placements.get(index)?))))
            .collect();
        shown
            .into_iter()
            .map(|(index, (name, path, replaces_file))| place(index, name, &path, replaces_file, cx))
            .collect()
    }

    pub(super) fn placing_footer(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let count = self.import.read(cx).placements().len();
        let back = Button::new("import-back", "Back").on_click(cx.listener(|dialog, _, _, cx| dialog.start_again(cx)));
        let save = Button::new("import-save", format!("Import {count}"))
            .primary()
            .icon(Icon::Inbox)
            .on_click(cx.listener(|dialog, _, _, cx| dialog.import.update(cx, Import::save_all)));
        vec![
            back.into_any_element(),
            spacer().into_any_element(),
            save.into_any_element(),
        ]
    }
}

fn describe(placement: &Placement) -> (String, String, bool) {
    let path = placement.path.to_string_lossy().into_owned();
    (placement.name.clone(), path, placement.replaces_file)
}

fn place(index: usize, name: String, path: &str, replaces_file: bool, cx: &mut Context<ImportDialog>) -> Row {
    let colors = cx.colors();
    let (muted, warning) = (colors.muted, colors.delete);
    let change = Button::new(("change-place", index), "Change")
        .tooltip(path.to_owned())
        .on_click(cx.listener(move |dialog, _, _, cx| {
            dialog.import.update(cx, |import, cx| import.choose_place(index, cx));
        }));
    Row::new(("import-place", index))
        .accessible_label(format!("{name}, saved to {path}"))
        .child(div().flex_none().w(px(NAME_WIDTH)).child(code(name).truncate()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(note(end_of_path(path, PATH_CHARS)).color(muted).truncate()),
        )
        .children(replaces_file.then(|| note("Replaces the file").color(warning)))
        .trailing(change)
}
