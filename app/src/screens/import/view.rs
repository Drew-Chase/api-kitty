use gpui_kit::{
    AnyElement, Context, DismissEvent, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window,
    component::scroll::ScrollableElement, div, list, px,
};
use kitten_ui::prelude::*;

use super::{
    ImportDialog,
    report::{Line, title},
};
use crate::state::{Import, ImportStep};

const WIDTH: f32 = 780.;
const HEIGHT: f32 = 440.;
const CHECK_FIRST: &str = "The specs are open. Values that look like secrets were left out, but \
                           one with an ordinary name can't be recognized, so look through each spec before you share it.";
const NOTHING_IMPORTED: &str = "Nothing was imported.";

impl ImportDialog {
    fn working(&self, what: &str, done: usize, total: usize) -> AnyElement {
        let place = (done + 1).min(total);
        EmptyState::new(Mascot::Sending, format!("{what} {place} of {total}"))
            .detail(StepProgress::new("importing").fraction(done as f32 / total.max(1) as f32))
            .into_any_element()
    }

    fn finished(&self, cx: &mut Context<Self>) -> AnyElement {
        let any_opened = self
            .import
            .read(cx)
            .results()
            .iter()
            .any(|result| result.outcome.is_ok());
        let notice = if any_opened { CHECK_FIRST } else { NOTHING_IMPORTED };
        let render = cx.processor(|dialog, index: usize, _, cx| dialog.line(index, cx));
        column()
            .size_full()
            .child(
                div()
                    .flex_none()
                    .p(px(12.))
                    .line_below(cx)
                    .child(Notice::new(Icon::Lock, notice)),
            )
            .child(
                div()
                    .id("import-report")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(list(self.report.clone(), render).size_full())
                    .vertical_scrollbar(&self.report),
            )
            .into_any_element()
    }

    fn line(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.colors();
        let (muted, failure) = (colors.muted, colors.server);
        match self.lines.get(index) {
            None => div().into_any_element(),
            Some(Line::Collection {
                name,
                summary,
                file,
                failed,
            }) => column()
                .w_full()
                .gap(px(4.))
                .px(px(14.))
                .pt(px(14.))
                .pb(px(6.))
                .child(subheading(name.clone()).truncate())
                .child(
                    code(summary.clone())
                        .wrap()
                        .color(if *failed { failure } else { muted }),
                )
                .children(file.as_ref().map(|file| match file {
                    Ok(saved) => note(saved.clone()).wrap().color(muted),
                    Err(problem) => note(problem.clone()).wrap().color(failure),
                }))
                .into_any_element(),
            Some(&Line::Group {
                result,
                kind,
                count,
                expanded,
            }) => BranchRow::new(("import-notes", index), title(kind), expanded)
                .count(count)
                .on_toggle(cx.listener(move |dialog, _, _, cx| dialog.toggle_group(result, kind, cx)))
                .into_any_element(),
            Some(Line::Note { place, detail }) => column()
                .w_full()
                .gap(px(2.))
                .pl(px(32.))
                .pr(px(14.))
                .py(px(5.))
                .child(note(place.clone()).color(muted).wrap())
                .child(code(detail.clone()).wrap())
                .into_any_element(),
        }
    }

    fn footer(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        match self.import.read(cx).step() {
            ImportStep::Choosing => self.choosing_footer(cx),
            ImportStep::Placing => self.placing_footer(cx),
            ImportStep::Saving { .. } => Vec::new(),
            ImportStep::Reading { .. } => {
                let cancel = Button::new("cancel-import", "Cancel")
                    .on_click(cx.listener(|dialog, _, _, cx| dialog.import.update(cx, Import::cancel)));
                vec![spacer().into_any_element(), cancel.into_any_element()]
            }
            ImportStep::Finished => {
                let more = Button::new("import-more", "Import more")
                    .on_click(cx.listener(|dialog, _, _, cx| dialog.start_again(cx)));
                let done = Button::new("import-done", "Done")
                    .primary()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
                vec![
                    spacer().into_any_element(),
                    more.into_any_element(),
                    done.into_any_element(),
                ]
            }
        }
    }
}

impl Render for ImportDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.import.read(cx).step() {
            ImportStep::Choosing => self.choosing(cx),
            ImportStep::Reading { done, total } => self.working("Reading", done, total),
            ImportStep::Placing => self.placing(cx),
            ImportStep::Saving { done, total } => self.working("Saving", done, total),
            ImportStep::Finished => self.finished(cx),
        };
        let dialog = Dialog::new("import", "Import collections")
            .width(WIDTH)
            .on_close(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(div().flex_none().h(px(HEIGHT)).child(body));
        self.footer(cx).into_iter().fold(dialog, Dialog::footer)
    }
}
