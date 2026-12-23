use std::ops::Range;

use gpui_kit::{
    AnyElement, Context, DismissEvent, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window,
    component::scroll::ScrollableElement, div, list, px, uniform_list,
};
use jiff::{Timestamp, tz::TimeZone};
use kitten_ui::{pixel::STROKE, prelude::*};
use kitten_update::Release;

use super::ReleasesDialog;
use crate::state::{UpdateStep, Updates};

const WIDTH: f32 = 860.;
const HEIGHT: f32 = 520.;
const NAVIGATION_WIDTH: f32 = 190.;

impl ReleasesDialog {
    fn versions(&mut self, rows: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Row> {
        rows.filter_map(|index| {
            let release = self.releases.all().get(index)?;
            let is_selected = index == self.selected;
            let row = Row::tree(("release-version", index), 0)
                .accessible_label(format!("Version {}", release.version))
                .selected(is_selected)
                .tab_stop(is_selected)
                .child(code(release.version.to_string()).truncate())
                .on_click(cx.listener(move |dialog, _, _, cx| dialog.select(index, cx)));
            Some(match self.mark_of(release, cx) {
                Some(mark) => row.trailing(note(mark).color(cx.colors().accent)),
                None => row,
            })
        })
        .collect()
    }

    fn mark_of(&self, release: &Release, cx: &Context<Self>) -> Option<&'static str> {
        let updates = self.state.updates.read(cx);
        if release.version == *updates.current() {
            Some("Installed")
        } else if updates
            .available()
            .is_some_and(|update| update.version == release.version)
        {
            Some("Update")
        } else if !release.version.pre.is_empty() {
            Some("Preview")
        } else {
            None
        }
    }

    fn release(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(release) = self.releases.all().get(index) else {
            return div().into_any_element();
        };
        let muted = cx.colors().muted;
        let title = line()
            .gap(px(10.))
            .child(heading(release.version.to_string()))
            .children(self.mark_of(release, cx).map(|mark| Chip::new(mark).highlighted()))
            .child(spacer())
            .children(
                release
                    .published_at
                    .map(|date| note(day(date, &TimeZone::system())).color(muted)),
            );
        let notes = if release.notes.is_empty() {
            code("This release has no notes.").color(muted).into_any_element()
        } else {
            markdown(("release-notes", index), release.notes.clone(), cx).into_any_element()
        };
        let page = release.page.clone().map(|page| {
            line().child(
                Chip::new("Open on GitHub").on_click(("release-page", index), move |_, _, cx| cx.open_url(&page)),
            )
        });
        column()
            .w_full()
            .gap(px(10.))
            .p(px(16.))
            .line_below(cx)
            .child(title)
            .child(notes)
            .children(page)
            .into_any_element()
    }

    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        let updates = self.state.updates.read(cx);
        if self.releases.all().is_empty() {
            return nothing_to_show(updates, cx).into_any_element();
        }
        let count = self.releases.all().len();
        let navigation = div()
            .id("release-versions")
            .on_key_down(cx.listener(Self::on_key))
            .relative()
            .flex_none()
            .w(px(NAVIGATION_WIDTH))
            .h_full()
            .py(px(8.))
            .child(
                uniform_list("release-version-rows", count, cx.processor(Self::versions))
                    .track_scroll(&self.versions)
                    .size_full(),
            )
            .vertical_scrollbar(&self.versions);
        let render = cx.processor(|dialog, index: usize, _, cx| dialog.release(index, cx));
        let notes = div()
            .id("release-list")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(list(self.notes.clone(), render).size_full())
            .vertical_scrollbar(&self.notes);
        div()
            .flex()
            .size_full()
            .child(navigation)
            .child(div().flex_none().w(STROKE).bg(cx.colors().border))
            .child(notes)
            .into_any_element()
    }

    fn footer(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let checks = self.state.settings.read(cx).current().check_for_updates;
        let switch = Switch::new("check-for-updates", checks)
            .accessible_label("Check for updates automatically")
            .on_change(cx.listener(|dialog, on: &bool, _, cx| {
                let on = *on;
                let settings = dialog.state.settings.clone();
                settings.update(cx, |settings, cx| {
                    settings.update(|settings| settings.check_for_updates = on, cx);
                });
            }));
        let updates = self.state.updates.read(cx);
        let state = match (updates.is_checking(), updates.list_error()) {
            (true, _) => Some("Checking for updates"),
            (false, Some(_)) => Some("The last check failed"),
            (false, None) if updates.step() == UpdateStep::UpToDate => Some("You have the newest version"),
            _ => None,
        };
        let is_empty = self.releases.all().is_empty();
        let state = state.filter(|_| !is_empty);
        let check = Button::new("check-now", "Check now")
            .icon(Icon::Reset)
            .disabled(updates.is_checking())
            .on_click(cx.listener(|dialog, _, _, cx| {
                dialog.state.updates.update(cx, Updates::check);
            }));
        let install = install_button(updates).map(|button| {
            button.on_click(cx.listener(|dialog, _, _, cx| {
                cx.emit(DismissEvent);
                dialog.state.updates.update(cx, Updates::install);
            }))
        });
        let mut footer = vec![
            switch.into_any_element(),
            code("Check automatically").into_any_element(),
            spacer().into_any_element(),
        ];
        footer.extend(state.map(|state| note(state).color(cx.colors().muted).into_any_element()));
        footer.push(check.into_any_element());
        footer.extend(install.map(IntoElement::into_any_element));
        footer
    }
}

fn install_button(updates: &Updates) -> Option<Button> {
    let button = |label: String| Button::new("install-update", label).primary();
    match updates.step() {
        UpdateStep::UpToDate => None,
        UpdateStep::Installing(share) => Some(button(installing(share)).disabled(true)),
        UpdateStep::ReadyToRestart => Some(button("Restart to update".to_owned())),
        UpdateStep::Available => {
            let version = &updates.available()?.version;
            Some(if updates.can_install() {
                button(format!("Install {version}"))
            } else {
                button(format!("Get {version}"))
            })
        }
    }
}

pub fn installing(share: f32) -> String {
    format!("Updating {}%", (share * 100.) as u32)
}

fn nothing_to_show(updates: &Updates, cx: &Context<ReleasesDialog>) -> EmptyState {
    if updates.is_checking() {
        return EmptyState::new(Mascot::Sending, "Looking for releases");
    }
    let Some(error) = updates.list_error() else {
        return EmptyState::new(Mascot::Idle, "No releases yet").message("New versions will be listed here.");
    };
    let page = updates.page();
    let open = Button::new("open-releases-page", "Open the releases page")
        .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&page)));
    EmptyState::new(Mascot::Client, "Releases could not be loaded")
        .message(error.to_owned())
        .action(open)
}

fn day(date: Timestamp, zone: &TimeZone) -> String {
    date.to_zoned_datetime(zone.clone()).strftime("%B %-d, %Y").to_string()
}

impl Render for ReleasesDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.notes.is_scrollbar_dragging() {
            self.follow_scrolling(cx);
        }
        let body = self.body(cx);
        let dialog = Dialog::new("releases", "Releases")
            .width(WIDTH)
            .on_close(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(div().flex_none().h(px(HEIGHT)).child(body));
        self.footer(cx).into_iter().fold(dialog, Dialog::footer)
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/releases/view.rs"]
mod tests;
