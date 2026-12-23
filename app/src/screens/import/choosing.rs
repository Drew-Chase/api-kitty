use std::ops::Range;

use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window,
    component::scroll::ScrollableElement, div, px, uniform_list,
};
use kitten_import::Listed;
use kitten_ui::prelude::*;

use super::{FORMATS, ImportDialog, REGIONS, report::counted};
use crate::state::{Import, ImportSource, Search};

const KEYS_PAGE: &str = "https://go.postman.co/settings/me/api-keys";
const NAME_WIDTH: f32 = 260.;

impl ImportDialog {
    pub(super) fn choosing(&self, cx: &mut Context<Self>) -> AnyElement {
        let source = self.import.read(cx).source();
        let selected = ImportSource::ALL.iter().position(|known| *known == source);
        let sources = SegmentedControl::new("import-source", "Import from", selected);
        let sources = ImportSource::ALL
            .iter()
            .fold(sources, |control, source| control.choice(source.name()));
        let sources = sources.on_select(cx.listener(|dialog, index: &usize, _, cx| {
            let source = ImportSource::ALL[(*index).min(ImportSource::ALL.len() - 1)];
            dialog.import.update(cx, |import, cx| import.show(source, cx));
        }));
        column()
            .size_full()
            .child(line().flex_none().p(px(12.)).line_below(cx).child(sources))
            .child(div().flex_1().min_h_0().child(self.found(source, cx)))
            .into_any_element()
    }

    fn found(&self, source: ImportSource, cx: &mut Context<Self>) -> AnyElement {
        let name = source.name();
        match self.import.read(cx).search() {
            Search::NotStarted => self.key_form(None, cx),
            Search::Failed(error) if source == ImportSource::Postman => {
                let error = error.clone();
                self.key_form(Some(error), cx)
            }
            Search::Running => EmptyState::new(Mascot::Sending, format!("Looking for {name} collections"))
                .detail(StepProgress::new("looking"))
                .into_any_element(),
            Search::Unavailable => EmptyState::new(Mascot::Idle, "Choose a collection")
                .message(format!(
                    "This package of API Kitten can't see {name}'s files. Choose a collection yourself instead."
                ))
                .into_any_element(),
            Search::Failed(error) => {
                let again = Button::new("look-again", "Look again")
                    .icon(Icon::Reset)
                    .on_click(cx.listener(|dialog, _, _, cx| dialog.import.update(cx, Import::look)));
                EmptyState::new(Mascot::Client, format!("Couldn't read {name}'s collections"))
                    .message(error.clone())
                    .action(again)
                    .into_any_element()
            }
            Search::Found(listing) if listing.collections.is_empty() => {
                let title = if listing.is_installed {
                    format!("No {name} collections found")
                } else {
                    format!("{name} isn't on this computer")
                };
                let message = match source {
                    ImportSource::Postman => "This key can't see any collections. Try another key or an exported file.",
                    ImportSource::Bruno => "You can still choose a collection's folder or an exported file.",
                    ImportSource::Insomnia => "You can still choose a file exported from Insomnia.",
                };
                let state = EmptyState::new(Mascot::Idle, title).message(message);
                if source == ImportSource::Postman {
                    state.action(self.another_key(cx)).into_any_element()
                } else {
                    state.into_any_element()
                }
            }
            Search::Found(listing) => {
                let missing = listing.missing;
                self.collections(source, missing, cx)
            }
        }
    }

    fn key_form(&self, error: Option<String>, cx: &mut Context<Self>) -> AnyElement {
        let error = error.or_else(|| self.needs_key.then(|| "Enter an API key.".to_owned()));
        let key = TextField::new(&self.key)
            .password()
            .accessible_label("Postman API key")
            .invalid(error.is_some());
        let regions = SegmentedControl::new("postman-region", "Region", Some(self.region));
        let regions = REGIONS.iter().fold(regions, |control, (_, name)| control.choice(*name));
        let regions = regions.on_select(cx.listener(|dialog, index: &usize, _, cx| {
            dialog.region = (*index).min(REGIONS.len() - 1);
            cx.notify();
        }));
        let find = Button::new("find-postman", "Find collections")
            .primary()
            .icon(Icon::Search)
            .on_click(cx.listener(|dialog, _, _, cx| dialog.look_in_postman(cx)));
        let page = Chip::new("Create a key in Postman").on_click("postman-keys", |_, _, cx| cx.open_url(KEYS_PAGE));
        column()
            .gap(px(14.))
            .p(px(16.))
            .child(
                Field::new("API key", key)
                    .hint("Sent only to Postman, and forgotten when you close this window.")
                    .error(error),
            )
            .child(
                Field::new("Region", line().child(regions))
                    .hint("Choose EU if your Postman team keeps its data there."),
            )
            .child(line().gap(px(10.)).child(find).child(page))
            .child(note("No key? Export the collection from Postman and choose the file.").color(cx.colors().muted))
            .into_any_element()
    }

    fn another_key(&self, cx: &mut Context<Self>) -> Button {
        Button::new("another-key", "Use another key")
            .on_click(cx.listener(|dialog, _, _, cx| dialog.import.update(cx, Import::forget_search)))
    }

    fn collections(&self, source: ImportSource, missing: usize, cx: &mut Context<Self>) -> AnyElement {
        let shown = self.shown(cx);
        let import = self.import.read(cx);
        let all_chosen = !shown.is_empty() && shown.iter().all(|listed| import.is_chosen(&listed.origin));
        let everything = Checkbox::new("choose-all", all_chosen)
            .label("Select all")
            .disabled(shown.is_empty())
            .on_change(cx.listener(|dialog, chosen: &bool, _, cx| {
                let origins: Vec<_> = dialog.shown(cx).into_iter().map(|listed| listed.origin).collect();
                dialog
                    .import
                    .update(cx, |import, cx| import.choose(origins, *chosen, cx));
            }));
        let filter = TextField::new(&self.filter)
            .icon(Icon::Search)
            .accessible_label("Search collections");
        let bar = line()
            .flex_none()
            .gap(px(12.))
            .px(px(14.))
            .py(px(10.))
            .child(everything)
            .child(div().flex_1().min_w_0().child(filter))
            .children((source == ImportSource::Postman).then(|| self.another_key(cx)));
        let rows = if shown.is_empty() {
            EmptyState::plain()
                .message("No collection matches your search.")
                .into_any_element()
        } else {
            uniform_list("import-collections", shown.len(), cx.processor(Self::rows))
                .track_scroll(&self.rows)
                .size_full()
                .into_any_element()
        };
        let missing = (missing > 0).then(|| {
            let folders = counted(missing, "collection");
            let text = format!("{folders} in {}'s list can't be found on this computer.", source.name());
            div()
                .flex_none()
                .px(px(14.))
                .py(px(8.))
                .line_above(cx)
                .child(note(text).color(cx.colors().muted))
        });
        column()
            .size_full()
            .child(bar)
            .child(
                div()
                    .id("import-collections-area")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(rows)
                    .vertical_scrollbar(&self.rows),
            )
            .children(missing)
            .into_any_element()
    }

    fn rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Row> {
        let shown = self.shown(cx);
        range
            .filter_map(|index| Some(self.row(index, shown.get(index)?, cx)))
            .collect()
    }

    fn row(&self, index: usize, listed: &Listed, cx: &mut Context<Self>) -> Row {
        let is_chosen = self.import.read(cx).is_chosen(&listed.origin);
        let origin = listed.origin.clone();
        let toggle = move |dialog: &mut Self, cx: &mut Context<Self>| {
            let origin = origin.clone();
            dialog
                .import
                .update(cx, |import, cx| import.choose([origin], !is_chosen, cx));
        };
        let by_row = toggle.clone();
        let checkbox = Checkbox::new(("import-choice", index), is_chosen)
            .accessible_label(listed.name.clone())
            .on_change(cx.listener(move |dialog, _: &bool, _, cx| toggle(dialog, cx)));
        Row::new(("import-row", index))
            .tab_stop(false)
            .child(checkbox)
            .child(
                div()
                    .flex_none()
                    .w(px(NAME_WIDTH))
                    .child(code(listed.name.clone()).truncate()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(note(listed.detail.clone()).color(cx.colors().muted).truncate()),
            )
            .on_click(cx.listener(move |dialog, _, _, cx| by_row(dialog, cx)))
    }

    pub(super) fn choosing_footer(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let import = self.import.read(cx);
        let count = import.chosen_count();
        let is_bruno = import.source() == ImportSource::Bruno;
        let file = Button::new("choose-collection", "Choose file")
            .icon(Icon::File)
            .on_click(cx.listener(|dialog, _, _, cx| {
                let format = dialog.format();
                dialog.import.update(cx, |import, cx| import.choose_file(format, cx));
            }));
        let folder = is_bruno.then(|| {
            Button::new("choose-folder", "Choose folder")
                .icon(Icon::Folder)
                .on_click(cx.listener(|dialog, _, _, cx| {
                    let format = dialog.format();
                    dialog.import.update(cx, |import, cx| import.choose_folder(format, cx));
                }))
        });
        let formats = SegmentedControl::new("import-format", "File format", Some(self.format));
        let formats = FORMATS.iter().fold(formats, |control, (_, name)| control.choice(*name));
        let formats = formats.on_select(cx.listener(|dialog, index: &usize, _, cx| {
            dialog.format = (*index).min(FORMATS.len() - 1);
            cx.notify();
        }));
        let label = match count {
            0 => "Continue".to_owned(),
            count => format!("Continue with {count}"),
        };
        let start = Button::new("import-chosen", label)
            .primary()
            .icon(Icon::Right)
            .disabled(count == 0)
            .on_click(cx.listener(|dialog, _, _, cx| {
                let format = dialog.format();
                dialog.import.update(cx, |import, cx| import.import_chosen(format, cx));
            }));
        let mut footer = vec![file.into_any_element()];
        footer.extend(folder.map(IntoElement::into_any_element));
        footer.push(spacer().into_any_element());
        footer.push(formats.into_any_element());
        footer.push(start.into_any_element());
        footer
    }
}
