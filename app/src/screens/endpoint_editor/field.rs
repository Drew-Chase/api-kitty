use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, SharedString, Styled,
    Subscription, Task, Window,
    component::input::{InputEvent, InputState, Textarea, TextareaState},
    div, px,
};
use kitten_spec::Document;
use kitten_ui::{pixel::FocusRing, prelude::*, text_field::text_state};
use serde_json::Value;

use super::edits::{EditResult, parameters, responses, text::write_text};
use super::place::{ParameterId, Place};
use super::sync::{Refresh, Sync, text_of};
use crate::state::OperationKey;

const MOST_LINES: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FieldId {
    Summary,
    OperationId,
    Description,
    ParameterDescription,
    ParameterName,
    ResponseDescription,
    ResponseStatus,
    Path,
}

impl FieldId {
    pub const ALL: [Self; 8] = [
        Self::Summary,
        Self::OperationId,
        Self::Description,
        Self::ParameterDescription,
        Self::ParameterName,
        Self::ResponseDescription,
        Self::ResponseStatus,
        Self::Path,
    ];

    pub fn is_name(self) -> bool {
        matches!(self, Self::Path | Self::ParameterName | Self::ResponseStatus)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Path => "Path",
            Self::Summary => "Summary",
            Self::OperationId => "Operation ID",
            Self::Description | Self::ParameterDescription | Self::ResponseDescription => "Description",
            Self::ParameterName => "Name",
            Self::ResponseStatus => "Status",
        }
    }

    pub fn when_empty(self) -> Option<&'static str> {
        match self {
            Self::Path => Some("An endpoint needs a path, such as /cats."),
            Self::ParameterName => Some("A parameter needs a name."),
            Self::ResponseStatus => Some("A response needs a status, such as 200."),
            Self::ResponseDescription => Some("A response needs a description."),
            Self::Summary | Self::OperationId | Self::Description | Self::ParameterDescription => None,
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Path => "/path",
            Self::Summary => "What this endpoint does",
            Self::OperationId => "A unique name for code",
            Self::Description | Self::ParameterDescription => "Optional",
            Self::ParameterName => "Name",
            Self::ResponseStatus => "200",
            Self::ResponseDescription => "What this response means",
        }
    }

    pub fn has_lines(self) -> bool {
        matches!(
            self,
            Self::Description | Self::ParameterDescription | Self::ResponseDescription
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Path(OperationKey),
    Entry(Entry),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Text { place: Place, field: &'static str },
    ParameterName(OperationKey, ParameterId),
    Status(OperationKey, String),
}

impl Target {
    fn read(&self, spec: &Document) -> Option<Value> {
        match self {
            Self::Path(key) => Some(key.path.clone().into()),
            Self::Entry(entry) => entry.read(spec),
        }
    }
}

impl Entry {
    fn read(&self, spec: &Document) -> Option<Value> {
        match self {
            Self::Text { place, field } => place.read(spec, field),
            Self::ParameterName(_, id) => Some(id.name.clone().into()),
            Self::Status(_, status) => Some(status.clone().into()),
        }
    }

    pub fn write(&self, spec: &mut Document, before: Option<&Value>, after: Option<String>) -> EditResult {
        match self {
            Self::Text { place, field } => write_text(spec, place, field, before, after),
            Self::ParameterName(key, id) => parameters::rename(spec, key, id, &after.unwrap_or_default()),
            Self::Status(key, status) => responses::set_status(spec, key, status, &after.unwrap_or_default()),
        }
    }
}

enum Input {
    Line(Entity<InputState>),
    Lines(Entity<TextareaState>),
}

pub struct SpecField {
    pub id: FieldId,
    pub target: Target,
    pub sync: Sync,
    pub problem: Option<String>,
    pub pause: Option<Task<()>>,
    pub is_waiting: bool,
    pub serial: u64,
    input: Input,
    _events: Subscription,
}

impl SpecField {
    pub fn new<V: 'static>(
        id: FieldId,
        target: Target,
        spec: &Document,
        on_event: fn(&mut V, FieldId, &InputEvent, &mut Window, &mut Context<V>),
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let written = target.read(spec);
        let shown = text_of(written.as_ref());
        let (input, events) = if id.has_lines() {
            let state = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(1, MOST_LINES)
                    .placeholder(id.placeholder())
                    .default_value(shown)
            });
            let events = cx.subscribe_in(&state, window, move |view, _, event: &InputEvent, window, cx| {
                on_event(view, id, event, window, cx);
            });
            (Input::Lines(state), events)
        } else {
            let state = text_state(on_one_line(&shown), id.placeholder(), window, cx);
            let events = cx.subscribe_in(&state, window, move |view, _, event: &InputEvent, window, cx| {
                on_event(view, id, event, window, cx);
            });
            (Input::Line(state), events)
        };
        let mut field = Self {
            id,
            target,
            sync: Sync::new(written, String::new()),
            problem: None,
            pause: None,
            is_waiting: false,
            serial: 0,
            input,
            _events: events,
        };
        let shown = field.typed(cx);
        field.sync.shown_as(shown);
        field
    }

    pub fn typed(&self, cx: &App) -> String {
        match &self.input {
            Input::Line(state) => state.read(cx).value().to_string(),
            Input::Lines(state) => state.read(cx).value().to_string(),
        }
    }

    pub fn refresh(&mut self, spec: &Document, window: &mut Window, cx: &mut App) {
        let now = self.target.read(spec);
        let typed = self.typed(cx);
        let refresh = self.sync.refresh(now, &typed);
        self.follow(refresh, window, cx);
    }

    pub fn take_theirs(&mut self, window: &mut Window, cx: &mut App) {
        let refresh = self.sync.take_theirs();
        self.follow(refresh, window, cx);
    }

    fn follow(&mut self, refresh: Refresh, window: &mut Window, cx: &mut App) {
        let Refresh::Show(text) = refresh else { return };
        self.problem = None;
        self.pause = None;
        match &self.input {
            Input::Line(state) => state.update(cx, |state, cx| state.set_value(on_one_line(&text), window, cx)),
            Input::Lines(state) => state.update(cx, |state, cx| state.set_value(text, window, cx)),
        }
        let shown = self.typed(cx);
        self.sync.shown_as(shown);
    }

    #[cfg(test)]
    pub fn type_text(&self, text: &str, window: &mut Window, cx: &mut App) {
        let text = text.to_owned();
        match &self.input {
            Input::Line(state) => state.update(cx, |state, cx| state.replace_all(text, window, cx)),
            Input::Lines(state) => state.update(cx, |state, cx| state.replace_all(text, window, cx)),
        }
    }

    pub fn element(&self, label: &'static str, is_disabled: bool, window: &Window, cx: &App) -> AnyElement {
        let is_read_only = !self.sync.is_lossless();
        let is_invalid = self.problem.is_some() || self.sync.has_conflict();
        match &self.input {
            Input::Line(state) => TextField::new(state)
                .accessible_label(label)
                .invalid(is_invalid)
                .disabled(is_disabled)
                .read_only(is_read_only)
                .into_any_element(),
            Input::Lines(state) => {
                let is_read_only = is_read_only || is_disabled;
                text_area(state, label.into(), is_invalid, is_read_only, window, cx).into_any_element()
            }
        }
    }
}

fn on_one_line(text: &str) -> String {
    text.lines().collect::<Vec<_>>().join(" ")
}

fn text_area(
    state: &Entity<TextareaState>,
    label: SharedString,
    is_invalid: bool,
    is_read_only: bool,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let colors = cx.colors();
    let is_focused = state.focus_handle(cx).is_focused(window);
    let border = match (is_invalid, is_focused) {
        (true, _) => colors.server,
        (false, true) => colors.accent,
        (false, false) => colors.control,
    };
    div()
        .w_full()
        .min_w_0()
        .min_h(kitten_ui::pixel::CONTROL_HEIGHT)
        .pixel_box(PixelBox::new(colors.sunken, border))
        .children(FocusRing::Outside.when(is_focused, cx))
        .child(
            Textarea::new(state)
                .appearance(false)
                .bordered(false)
                .readonly(is_read_only)
                .aria_label(label)
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(colors.text)
                .p_0(),
        )
}
