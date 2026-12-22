use std::time::Duration;

use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Task, Window,
    component::input::{InputEvent, InputState, Textarea, TextareaState},
    div, px,
};
use kitten_spec::SpecError;
use kitten_ui::{prelude::*, text_field::text_state};

use super::model::{FieldKind, FieldSpec, Write};
use crate::state::OpenDocument;

const PAUSE: Duration = Duration::from_millis(700);

enum Control {
    Line(Entity<InputState>),
    Paragraph(Entity<TextareaState>),
    Flag(bool),
}

pub struct FieldEditor {
    document: Entity<OpenDocument>,
    spec: FieldSpec,
    control: Control,
    in_flight: usize,
    is_disabled: bool,
    error: Option<SharedString>,
    pause: Option<Task<()>>,
    _subscription: Option<Subscription>,
}

impl FieldEditor {
    pub fn new(document: Entity<OpenDocument>, spec: FieldSpec, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (control, subscription) = match spec.kind {
            FieldKind::Flag => (Control::Flag(spec.value == "true"), None),
            FieldKind::Line => {
                let input = text_state(spec.value.clone(), "", window, cx);
                let subscription = cx.subscribe(&input, |field, _, event, cx| field.on_input(event, cx));
                (Control::Line(input), Some(subscription))
            }
            FieldKind::Paragraph => {
                let value = spec.value.clone();
                let area = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 8).default_value(value));
                let subscription = cx.subscribe(&area, |field, _, event, cx| field.on_input(event, cx));
                (Control::Paragraph(area), Some(subscription))
            }
        };
        Self {
            document,
            spec,
            control,
            in_flight: 0,
            is_disabled: false,
            error: None,
            pause: None,
            _subscription: subscription,
        }
    }

    pub fn spec(&self) -> &FieldSpec {
        &self.spec
    }

    pub fn typed(&self, cx: &App) -> String {
        match &self.control {
            Control::Line(input) => input.read(cx).value().to_string(),
            Control::Paragraph(area) => area.read(cx).value().to_string(),
            Control::Flag(on) => on.to_string(),
        }
    }

    fn is_focused(&self, window: &Window, cx: &App) -> bool {
        match &self.control {
            Control::Line(input) => input.focus_handle(cx).is_focused(window),
            Control::Paragraph(area) => area.focus_handle(cx).is_focused(window),
            Control::Flag(_) => false,
        }
    }

    pub fn set_disabled(&mut self, is_disabled: bool, cx: &mut Context<Self>) {
        if self.is_disabled != is_disabled {
            self.is_disabled = is_disabled;
            cx.notify();
        }
    }

    pub fn show(&mut self, spec: FieldSpec, window: &mut Window, cx: &mut Context<Self>) {
        let is_behind = self.in_flight > 0;
        let is_mid_edit = self.is_focused(window, cx) && self.typed(cx) != self.spec.value;
        if spec.value == self.spec.value || is_behind || is_mid_edit {
            return;
        }
        self.spec = spec;
        self.error = None;
        let value = self.spec.value.clone();
        match &mut self.control {
            Control::Line(input) => input.update(cx, |input, cx| input.set_value(value, window, cx)),
            Control::Paragraph(area) => area.update(cx, |area, cx| area.set_value(value, window, cx)),
            Control::Flag(on) => *on = value == "true",
        }
        cx.notify();
    }

    fn on_input(&mut self, event: &InputEvent, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => self.commit_after_a_pause(cx),
            InputEvent::Blur | InputEvent::PressEnter { .. } => self.commit(cx),
            InputEvent::Focus => {}
        }
    }

    fn commit_after_a_pause(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        let pause = cx.background_executor().timer(PAUSE);
        self.pause = Some(cx.spawn(async move |field, cx| {
            pause.await;
            let _ = field.update(cx, |field, cx| field.commit(cx));
        }));
    }

    pub fn commit(&mut self, cx: &mut Context<Self>) {
        if let Some(pause) = self.pause.take() {
            pause.detach();
        }
        let typed = self.typed(cx);
        let Some(write) = self.spec.write_for(&typed) else {
            return;
        };
        self.spec.present = write != Write::Remove;
        self.spec.value = typed;
        let at = self.spec.pointer.clone();
        let edited = self.document.update(cx, |document, cx| {
            document.try_edit(
                move |spec| {
                    let owner = at.parent().unwrap_or_default();
                    if spec.get(&owner).is_none() {
                        return Err(SpecError::NotFound(owner));
                    }
                    match write {
                        Write::Set(value) => spec.set(&at, value),
                        Write::Remove => spec.remove(&at),
                    }
                },
                cx,
            )
        });
        self.in_flight += 1;
        cx.spawn(async move |field, cx| {
            let outcome = edited.await;
            let _ = field.update(cx, |field, cx| {
                field.in_flight -= 1;
                field.error = outcome.err().map(|error| error.to_string().into());
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle(&mut self, on: bool, cx: &mut Context<Self>) {
        self.control = Control::Flag(on);
        self.commit(cx);
        cx.notify();
    }

    fn paragraph(&self, area: &Entity<TextareaState>, window: &Window, cx: &App) -> AnyElement {
        let colors = cx.colors();
        let is_focused = area.focus_handle(cx).is_focused(window);
        let border = if is_focused { colors.accent } else { colors.control };
        div()
            .w_full()
            .px(px(2.))
            .py(px(2.))
            .pixel_box(PixelBox::new(colors.sunken, border))
            .child(
                Textarea::new(area)
                    .appearance(false)
                    .bordered(false)
                    .disabled(self.is_disabled)
                    .aria_label(self.spec.label),
            )
            .into_any_element()
    }
}

impl Render for FieldEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let control = match &self.control {
            Control::Line(input) => TextField::new(input)
                .accessible_label(self.spec.label)
                .disabled(self.is_disabled)
                .into_any_element(),
            Control::Paragraph(area) => self.paragraph(area, window, cx),
            Control::Flag(on) => {
                return Checkbox::new("flag", *on)
                    .label(self.spec.label)
                    .disabled(self.is_disabled)
                    .on_change(cx.listener(|field, on: &bool, _, cx| field.toggle(*on, cx)))
                    .into_any_element();
            }
        };
        Field::new(self.spec.label, control)
            .error(self.error.clone())
            .into_any_element()
    }
}

#[cfg(test)]
impl FieldEditor {
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Control::Line(input) = &self.control {
            input.update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
        }
        self.commit_after_a_pause(cx);
    }
}
