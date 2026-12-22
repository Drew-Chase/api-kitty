use kitten_spec::{Document, Pointer, Server, SpecError};
use serde_json::{Map, Value};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerForm {
    pub url: String,
    pub description: String,
    pub variables: Vec<VariableForm>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VariableForm {
    pub original: Option<String>,
    pub name: String,
    pub default: String,
    pub allowed: String,
}

impl ServerForm {
    pub fn of(server: &Server) -> Self {
        let variables = server.variables.iter().map(|variable| VariableForm {
            original: Some(variable.name.clone()),
            name: variable.name.clone(),
            default: variable.default.clone(),
            allowed: variable.allowed.join(", "),
        });
        Self {
            url: server.url.clone(),
            description: server.description.clone().unwrap_or_default(),
            variables: variables.collect(),
        }
    }

    pub fn check(&self, before: Option<&ServerForm>) -> Result<(), String> {
        if self.url.trim().is_empty() {
            return Err("Give the server a URL, such as https://api.example.com.".to_owned());
        }
        let mut names = Vec::new();
        for variable in &self.variables {
            if variable.name.is_empty() {
                return Err("Give every variable a name.".to_owned());
            }
            if names.contains(&&variable.name) {
                return Err(format!("There are two variables called {}.", variable.name));
            }
            names.push(&variable.name);
            let is_untouched = before.is_some_and(|before| before.variables.contains(variable));
            if !is_untouched {
                variable.check()?;
            }
        }
        Ok(())
    }

    pub fn add(&self, document: &mut Document) -> Result<(), SpecError> {
        let mut server = Map::new();
        server.insert("url".to_owned(), self.url.clone().into());
        if !self.description.is_empty() {
            server.insert("description".to_owned(), self.description.clone().into());
        }
        if !self.variables.is_empty() {
            let variables = self
                .variables
                .iter()
                .map(|variable| (variable.name.clone(), variable.value()));
            server.insert("variables".to_owned(), Value::Object(variables.collect()));
        }
        document.set(&servers().child("-"), Value::Object(server))
    }

    pub fn save(&self, document: &mut Document, index: usize, before: &ServerForm) -> Result<(), SpecError> {
        let at = expect_server(document, index, &before.url)?;
        if self.url != before.url {
            document.set(&at.child("url"), self.url.clone().into())?;
        }
        if self.description != before.description {
            set_or_remove(document, &at.child("description"), text_value(&self.description))?;
        }
        self.save_variables(document, &at.child("variables"), before)
    }

    fn save_variables(&self, document: &mut Document, at: &Pointer, before: &ServerForm) -> Result<(), SpecError> {
        let kept = |name: &String| {
            let mut variables = self.variables.iter();
            variables.any(|variable| variable.original.as_ref() == Some(name))
        };
        let removed: Vec<_> = before
            .variables
            .iter()
            .filter(|variable| !kept(&variable.name))
            .collect();
        for variable in &removed {
            document.remove(&at.child(&variable.name))?;
        }
        for variable in &self.variables {
            let original = before
                .variables
                .iter()
                .find(|old| old.original.is_some() && old.original == variable.original);
            match original {
                Some(original) => variable.save(document, at, original)?,
                None => variable.add(document, at)?,
            }
        }
        let is_empty = document.get(at).and_then(Value::as_object).is_some_and(Map::is_empty);
        if is_empty && !removed.is_empty() {
            document.remove(at)?;
        }
        Ok(())
    }
}

impl VariableForm {
    pub fn allowed_values(&self) -> Vec<String> {
        let values = self.allowed.split(',').map(str::trim);
        values.filter(|value| !value.is_empty()).map(str::to_owned).collect()
    }

    fn check(&self) -> Result<(), String> {
        if self.default.is_empty() {
            return Err(format!("Give {} a default value.", self.name));
        }
        let allowed = self.allowed_values();
        if allowed.is_empty() || allowed.contains(&self.default) {
            return Ok(());
        }
        Err(format!(
            "The default of {} has to be one of its allowed values.",
            self.name
        ))
    }

    fn value(&self) -> Value {
        let mut variable = Map::new();
        variable.insert("default".to_owned(), self.default.clone().into());
        if let Some(allowed) = self.allowed_list() {
            variable.insert("enum".to_owned(), allowed);
        }
        Value::Object(variable)
    }

    fn allowed_list(&self) -> Option<Value> {
        let allowed = self.allowed_values();
        (!allowed.is_empty()).then(|| allowed.into())
    }

    fn add(&self, document: &mut Document, variables: &Pointer) -> Result<(), SpecError> {
        let at = variables.child(&self.name);
        if document.get(&at).is_some() {
            return Err(SpecError::AlreadyExists(at));
        }
        document.set(&at, self.value())
    }

    fn save(&self, document: &mut Document, variables: &Pointer, before: &VariableForm) -> Result<(), SpecError> {
        let mut at = variables.child(&before.name);
        if self.name != before.name {
            document.rename(&at, &self.name)?;
            at = variables.child(&self.name);
        }
        if self.default != before.default {
            document.set(&at.child("default"), self.default.clone().into())?;
        }
        if self.allowed != before.allowed {
            set_or_remove(document, &at.child("enum"), self.allowed_list())?;
        }
        Ok(())
    }
}

pub fn remove_server(document: &mut Document, index: usize, url: &str) -> Result<(), SpecError> {
    let at = expect_server(document, index, url)?;
    document.remove(&at)
}

fn servers() -> Pointer {
    Pointer::root().child("servers")
}

fn expect_server(document: &Document, index: usize, url: &str) -> Result<Pointer, SpecError> {
    let at = servers().child(index);
    let found = document.get(&at.child("url")).and_then(Value::as_str);
    if found == Some(url) {
        Ok(at)
    } else {
        Err(SpecError::NotFound(at))
    }
}

pub(super) fn text_value(text: &str) -> Option<Value> {
    (!text.is_empty()).then(|| text.into())
}

pub(super) fn set_or_remove(document: &mut Document, at: &Pointer, value: Option<Value>) -> Result<(), SpecError> {
    match value {
        Some(value) => document.set(at, value),
        None if document.get(at).is_some() => document.remove(at),
        None => Ok(()),
    }
}

pub fn template_names(url: &str) -> impl Iterator<Item = &str> {
    url.split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}'))
        .map(|(name, _)| name)
        .filter(|name| !name.is_empty())
}

#[cfg(test)]
#[path = "../../../tests/screens/servers/server_form.rs"]
mod tests;
