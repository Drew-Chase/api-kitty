use std::path::PathBuf;

use kitten_spec::ParameterLocation;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RequestDraft {
    pub parameters: Vec<ParameterDraft>,
    pub extra_query: Vec<FieldDraft>,
    pub headers: Vec<FieldDraft>,
    pub body: BodyDraft,
    pub security_choice: usize,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct ParameterDraft {
    pub name: String,
    #[serde(with = "location_key")]
    pub location: ParameterLocation,
    pub value: String,
    pub enabled: bool,
    #[serde(default)]
    pub sensitive: bool,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldDraft {
    pub name: String,
    pub value: String,
    pub enabled: bool,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BodyDraft {
    pub content_type: Option<String>,
    pub left_out: bool,
    pub text: String,
    pub fields: Vec<FormFieldDraft>,
    pub file: Option<PathBuf>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct FormFieldDraft {
    pub name: String,
    pub value: FormValue,
    pub enabled: bool,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormValue {
    Text(String),
    File(PathBuf),
}

impl FieldDraft {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            enabled: true,
        }
    }
}

impl RequestDraft {
    pub fn parameter(&self, location: ParameterLocation, name: &str) -> Option<&ParameterDraft> {
        self.parameters.iter().find(|parameter| parameter.is(location, name))
    }

    pub fn parameter_mut(&mut self, location: ParameterLocation, name: &str) -> Option<&mut ParameterDraft> {
        self.parameters
            .iter_mut()
            .find(|parameter| parameter.is(location, name))
    }

    pub(crate) fn following_spec(self, fresh: RequestDraft) -> Self {
        let parameters = fresh.parameters.into_iter();
        let parameters = parameters.map(|parameter| self.keep_value(parameter)).collect();
        let was_chosen = self.body.left_out || self.body.content_type.is_some();
        let body = if was_chosen { self.body } else { fresh.body };
        Self {
            parameters,
            body,
            ..self
        }
    }

    fn keep_value(&self, fresh: ParameterDraft) -> ParameterDraft {
        match self.parameter(fresh.location, &fresh.name) {
            Some(known) => ParameterDraft {
                sensitive: fresh.sensitive,
                ..known.clone()
            },
            None => fresh,
        }
    }
}

impl ParameterDraft {
    fn is(&self, location: ParameterLocation, name: &str) -> bool {
        self.location == location && self.name == name
    }
}

impl BodyDraft {
    pub fn left_out() -> Self {
        Self {
            left_out: true,
            ..Self::default()
        }
    }

    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty() && self.fields.is_empty() && self.file.is_none()
    }
}

mod location_key {
    use kitten_spec::ParameterLocation;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(location: &ParameterLocation, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(location.key())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ParameterLocation, D::Error> {
        let key = String::deserialize(deserializer)?;
        ParameterLocation::from_key(&key).ok_or_else(|| D::Error::custom("unknown parameter location"))
    }
}

#[cfg(test)]
#[path = "../../tests/request/draft.rs"]
mod tests;
