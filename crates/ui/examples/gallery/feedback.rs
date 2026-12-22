use gpui_kit::{Context, IntoElement, ParentElement, Render, Styled, Window, div, prelude::FluentBuilder, px};
use kitten_ui::{
    prelude::*,
    toast::{self, Toast},
};

#[derive(Default)]
pub struct Feedback {
    dialog_open: bool,
    palette_open: bool,
}

impl Feedback {
    fn openers(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        line()
            .gap(px(16.))
            .child(
                Button::new("open-dialog", "Open dialog").on_click(cx.listener(|view, _, _, cx| {
                    view.dialog_open = true;
                    cx.notify();
                })),
            )
            .child(
                Button::new("open-palette", "Open palette").on_click(cx.listener(|view, _, _, cx| {
                    view.palette_open = true;
                    cx.notify();
                })),
            )
            .child(Button::new("toast-ok", "Success toast").on_click(|_, _, cx| {
                toast::show(Toast::success("Saved whisker-cafe.yaml"), cx);
            }))
            .child(Button::new("toast-error", "Error toast").on_click(|_, _, cx| {
                toast::show(
                    Toast::error("Could not save the file. It was changed by another program."),
                    cx,
                );
            }))
    }

    fn dialog(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let close = cx.listener(|view, _: &(), _, cx| {
            view.dialog_open = false;
            cx.notify();
        });
        Dialog::new("discard", "Unsaved changes")
            .width(480.)
            .on_close(close)
            .child(
                div()
                    .p(px(12.))
                    .child(code("whisker-cafe.yaml has changes that are not saved yet.").wrap()),
            )
            .footer(spacer())
            .footer(Button::new("discard-changes", "Discard").danger())
            .footer(Button::new("save-changes", "Save").primary())
    }

    fn palette(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let close = cx.listener(|view, _: &(), _, cx| {
            view.palette_open = false;
            cx.notify();
        });
        let commands = ["Send request", "Copy as curl", "Open spec", "Toggle theme"];
        Dialog::new("palette", "Commands")
            .without_header()
            .width(620.)
            .on_close(close)
            .children(commands.into_iter().enumerate().map(|(index, name)| {
                Row::new(("command", index))
                    .highlighted(index == 0)
                    .child(icon(Icon::Right))
                    .child(code(name))
                    .trailing(note("Ctrl+K").color(cx.colors().muted))
                    .on_click(|_, _, _| ())
            }))
    }
}

impl Render for Feedback {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let moods = Mascot::ALL.map(|state| {
            column()
                .items_center()
                .child(mascot(state).scale(5))
                .child(note(state.name()))
        });
        div()
            .flex()
            .flex_col()
            .child(section("Dialogs and toasts", cx).child(self.openers(cx)))
            .child(
                section("Progress", cx).child(
                    line()
                        .gap(px(24.))
                        .child(StepProgress::new("walking"))
                        .child(StepProgress::new("part").fraction(0.4)),
                ),
            )
            .child(section("Mascot", cx).child(div().flex().gap(px(20.)).children(moods)))
            .child(
                div().h(px(330.)).child(
                    EmptyState::new(Mascot::Idle, "No endpoint open")
                        .message("Pick an endpoint on the left, or add one to the spec.")
                        .action(Button::new("add", "Add endpoint").primary().icon(Icon::Plus))
                        .action(Button::new("find", "Search").shortcut("Ctrl+K")),
                ),
            )
            .when(self.dialog_open, |page| page.child(self.dialog(cx)))
            .when(self.palette_open, |page| page.child(self.palette(cx)))
    }
}
