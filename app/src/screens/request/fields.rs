use std::collections::HashMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{Context, Entity, Focusable, Subscription, Window};
use kitten_spec::ParameterLocation;
use kitten_ui::text_field::{password_state, text_state};

use super::RequestPanel;
use crate::request::{FieldDraft, FormValue, RequestDraft};

const NOT_SET: &str = "Not set";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum PairList {
    Query,
    Headers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Side {
    Name,
    Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum FieldId {
    Parameter(ParameterLocation, String),
    Pair(PairList, usize, Side),
    Form(usize, Side),
    BodyFile,
}

impl PairList {
    pub fn of(self, draft: &RequestDraft) -> &Vec<FieldDraft> {
        match self {
            Self::Query => &draft.extra_query,
            Self::Headers => &draft.headers,
        }
    }

    pub fn of_mut(self, draft: &mut RequestDraft) -> &mut Vec<FieldDraft> {
        match self {
            Self::Query => &mut draft.extra_query,
            Self::Headers => &mut draft.headers,
        }
    }
}

impl FieldId {
    pub fn read(&self, draft: &RequestDraft) -> Option<String> {
        match self {
            Self::Parameter(location, name) => draft.parameter(*location, name).map(|found| found.value.clone()),
            Self::Pair(list, index, side) => list.of(draft).get(*index).map(|pair| match side {
                Side::Name => pair.name.clone(),
                Side::Value => pair.value.clone(),
            }),
            Self::Form(index, side) => draft.body.fields.get(*index).map(|field| match (side, &field.value) {
                (Side::Name, _) => field.name.clone(),
                (Side::Value, FormValue::Text(text)) => text.clone(),
                (Side::Value, FormValue::File(path)) => path_text(path),
            }),
            Self::BodyFile => Some(draft.body.file.as_deref().map(path_text).unwrap_or_default()),
        }
    }

    pub fn write(&self, draft: &mut RequestDraft, text: String) {
        match self {
            Self::Parameter(location, name) => {
                if let Some(parameter) = draft.parameter_mut(*location, name) {
                    parameter.enabled |= !text.is_empty();
                    parameter.value = text;
                }
            }
            Self::Pair(list, index, side) => {
                if let Some(pair) = list.of_mut(draft).get_mut(*index) {
                    match side {
                        Side::Name => pair.name = text,
                        Side::Value => pair.value = text,
                    }
                }
            }
            Self::Form(index, side) => {
                if let Some(field) = draft.body.fields.get_mut(*index) {
                    match (side, &mut field.value) {
                        (Side::Name, _) => field.name = text,
                        (Side::Value, FormValue::Text(value)) => *value = text,
                        (Side::Value, FormValue::File(path)) => *path = PathBuf::from(text),
                    }
                }
            }
            Self::BodyFile => draft.body.file = Some(PathBuf::from(text)).filter(|path| !path.as_os_str().is_empty()),
        }
    }

    pub fn write_path(&self, draft: &mut RequestDraft, chosen: PathBuf) {
        match self {
            Self::BodyFile => draft.body.file = Some(chosen),
            Self::Form(index, Side::Value) => {
                if let Some(field) = draft.body.fields.get_mut(*index)
                    && let FormValue::File(path) = &mut field.value
                {
                    *path = chosen;
                }
            }
            _ => {}
        }
    }
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

pub(super) struct Wanted<K> {
    pub key: K,
    pub text: String,
    pub masked: bool,
}

type OnType<K> = fn(&mut RequestPanel, &K, String, &mut Context<RequestPanel>);

pub(super) struct FieldSet<K> {
    fields: HashMap<K, BoundField>,
}

struct BoundField {
    input: Entity<InputState>,
    shown: String,
    masked: bool,
    _typing: Subscription,
}

impl<K> Default for FieldSet<K> {
    fn default() -> Self {
        Self { fields: HashMap::new() }
    }
}

impl<K: Clone + Eq + Hash + 'static> FieldSet<K> {
    pub fn input(&self, key: &K) -> Option<&Entity<InputState>> {
        self.fields.get(key).map(|field| &field.input)
    }

    pub fn typed(&mut self, key: &K, text: &str) {
        if let Some(field) = self.fields.get_mut(key) {
            text.clone_into(&mut field.shown);
        }
    }

    pub fn show(
        &mut self,
        wanted: Vec<Wanted<K>>,
        on_type: OnType<K>,
        window: &mut Window,
        cx: &mut Context<RequestPanel>,
    ) {
        let mut known = std::mem::take(&mut self.fields);
        for wanted in wanted {
            let key = wanted.key.clone();
            let field = match known.remove(&key).filter(|field| field.masked == wanted.masked) {
                Some(mut field) => {
                    field.follow(wanted.text, window, cx);
                    field
                }
                None => BoundField::new(wanted, on_type, window, cx),
            };
            self.fields.insert(key, field);
        }
    }
}

impl BoundField {
    fn new<K: 'static>(
        wanted: Wanted<K>,
        on_type: OnType<K>,
        window: &mut Window,
        cx: &mut Context<RequestPanel>,
    ) -> Self {
        let Wanted { key, text, masked } = wanted;
        let input = match masked {
            true => password_state(text.clone(), NOT_SET, window, cx),
            false => text_state(text.clone(), NOT_SET, window, cx),
        };
        let typing = cx.subscribe(&input, move |panel, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let text = input.read(cx).value().to_string();
                on_type(panel, &key, text, cx);
            }
        });
        Self {
            input,
            shown: text,
            masked,
            _typing: typing,
        }
    }

    fn follow(&mut self, text: String, window: &mut Window, cx: &mut Context<RequestPanel>) {
        if self.shown == text {
            return;
        }
        self.input.update(cx, |input, cx| {
            let cursor = text.floor_char_boundary(input.cursor());
            input.set_value(text.clone(), window, cx);
            if input.focus_handle(cx).is_focused(window) {
                input.set_selected_range(cursor..cursor, cx);
            }
        });
        self.shown = text;
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/request/fields.rs"]
mod tests;
