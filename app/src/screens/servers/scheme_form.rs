use kitten_spec::{Document, Method, ParameterLocation, Pointer, SecurityKind, SecurityScheme, SpecError};
use serde_json::{Map, Value};

use super::server_form::{set_or_remove, text_value};

pub const LOCATIONS: [ParameterLocation; 3] = [
    ParameterLocation::Header,
    ParameterLocation::Query,
    ParameterLocation::Cookie,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SchemeType {
    #[default]
    ApiKey,
    Basic,
    Bearer,
}

impl SchemeType {
    pub const ALL: [Self; 3] = [Self::ApiKey, Self::Basic, Self::Bearer];

    pub fn title(self) -> &'static str {
        match self {
            Self::ApiKey => "API key",
            Self::Basic => "Basic",
            Self::Bearer => "Bearer",
        }
    }

    fn of(kind: &SecurityKind) -> Option<Self> {
        match kind {
            SecurityKind::ApiKey { .. } => Some(Self::ApiKey),
            SecurityKind::Basic => Some(Self::Basic),
            SecurityKind::Bearer { .. } => Some(Self::Bearer),
            _ => None,
        }
    }

    fn openapi_type(self) -> &'static str {
        match self {
            Self::ApiKey => "apiKey",
            Self::Basic | Self::Bearer => "http",
        }
    }

    fn http_scheme(self) -> Option<&'static str> {
        match self {
            Self::ApiKey => None,
            Self::Basic => Some("basic"),
            Self::Bearer => Some("bearer"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemeForm {
    pub name: String,
    pub kind: SchemeType,
    pub location: ParameterLocation,
    pub parameter: String,
    pub format: String,
    pub description: String,
}

impl Default for SchemeForm {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: SchemeType::default(),
            location: ParameterLocation::Header,
            parameter: String::new(),
            format: String::new(),
            description: String::new(),
        }
    }
}

impl SchemeForm {
    pub fn of(scheme: &SecurityScheme) -> Option<Self> {
        let mut form = Self {
            name: scheme.name.clone(),
            kind: SchemeType::of(&scheme.kind)?,
            description: scheme.description.clone().unwrap_or_default(),
            ..Self::default()
        };
        match &scheme.kind {
            SecurityKind::ApiKey { location, name } => {
                form.location = *location;
                form.parameter = name.clone();
            }
            SecurityKind::Bearer { format } => form.format = format.clone().unwrap_or_default(),
            _ => {}
        }
        Some(form)
    }

    pub fn check(&self) -> Result<(), String> {
        let is_name = !self.name.is_empty()
            && self
                .name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character));
        if !is_name {
            return Err("Name the scheme with letters, numbers, dots, dashes and underscores.".to_owned());
        }
        if self.kind == SchemeType::ApiKey && self.parameter.is_empty() {
            return Err("Name the header, query parameter or cookie that carries the key.".to_owned());
        }
        Ok(())
    }

    pub fn add(&self, document: &mut Document) -> Result<(), SpecError> {
        let at = scheme_pointer(&self.name);
        if document.get(&at).is_some() {
            return Err(SpecError::AlreadyExists(at));
        }
        document.set(&at, Value::Object(self.fields().collect()))
    }

    pub fn save(&self, document: &mut Document, before: &SchemeForm) -> Result<(), SpecError> {
        let mut at = scheme_pointer(&before.name);
        if document.get(&at).is_none() {
            return Err(SpecError::NotFound(at));
        }
        if self.name != before.name {
            document.rename(&at, &self.name)?;
            rename_requirements(document, &before.name, &self.name)?;
            at = scheme_pointer(&self.name);
        }
        let resolved = document.resolve(&at).map(|(pointer, _)| pointer);
        let at = resolved.ok_or(SpecError::NotFound(at))?;
        self.save_fields(document, &at, before)
    }

    fn save_fields(&self, document: &mut Document, at: &Pointer, before: &SchemeForm) -> Result<(), SpecError> {
        let old: Map<String, Value> = before.fields().collect();
        let new: Map<String, Value> = self.fields().collect();
        for key in old.keys().filter(|key| !new.contains_key(*key)) {
            set_or_remove(document, &at.child(key), None)?;
        }
        for (key, value) in new {
            if old.get(&key) != Some(&value) {
                document.set(&at.child(key), value)?;
            }
        }
        Ok(())
    }

    fn fields(&self) -> impl Iterator<Item = (String, Value)> {
        let is_api_key = self.kind == SchemeType::ApiKey;
        let is_bearer = self.kind == SchemeType::Bearer;
        let fields = [
            ("type", Some(self.kind.openapi_type().into())),
            ("scheme", self.kind.http_scheme().map(Value::from)),
            ("bearerFormat", text_value(&self.format).filter(|_| is_bearer)),
            ("in", is_api_key.then(|| self.location.key().into())),
            ("name", text_value(&self.parameter).filter(|_| is_api_key)),
            ("description", text_value(&self.description)),
        ];
        fields
            .into_iter()
            .filter_map(|(key, value)| Some((key.to_owned(), value?)))
    }
}

pub fn remove_scheme(document: &mut Document, name: &str) -> Result<(), SpecError> {
    document.remove(&scheme_pointer(name))
}

fn scheme_pointer(name: &str) -> Pointer {
    Pointer::root().child("components").child("securitySchemes").child(name)
}

fn rename_requirements(document: &mut Document, from: &str, to: &str) -> Result<(), SpecError> {
    for at in requirements_naming(document.value(), from) {
        document.rename(&at, to)?;
    }
    Ok(())
}

fn requirements_naming(root: &Value, name: &str) -> Vec<Pointer> {
    let mut owners = vec![(Pointer::root(), root)];
    let groups = [
        Pointer::root().child("paths"),
        Pointer::root().child("webhooks"),
        Pointer::root().child("components").child("pathItems"),
    ];
    for group in groups {
        let path_items = entries_under(root, &group);
        for (path, item) in path_items {
            let at = group.child(path);
            let operations = item.as_object().into_iter().flatten();
            let operations = operations.filter(|(key, _)| Method::from_key(key).is_some());
            owners.extend(operations.map(|(key, operation)| (at.child(key), operation)));
        }
    }
    let mut found = Vec::new();
    for (at, owner) in owners {
        let requirements = owner.get("security").and_then(Value::as_array);
        for (index, requirement) in requirements.into_iter().flatten().enumerate() {
            if requirement.get(name).is_some() {
                found.push(at.child("security").child(index).child(name));
            }
        }
    }
    found
}

fn entries_under<'a>(root: &'a Value, at: &Pointer) -> impl Iterator<Item = (&'a String, &'a Value)> {
    let found = at.segments().iter().try_fold(root, |value, key| value.get(key));
    found.and_then(Value::as_object).into_iter().flatten()
}

#[cfg(test)]
#[path = "../../../tests/screens/servers/scheme_form.rs"]
mod tests;
