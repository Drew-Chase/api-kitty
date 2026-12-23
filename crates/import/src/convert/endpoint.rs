use serde_json::{Map, Value, json};

use super::{address::Server, body::Sample, schema, security::Requirement};

#[derive(Default)]
pub(crate) struct Endpoint {
    pub method: String,
    pub path: String,
    pub names: Vec<String>,
    pub descriptions: Vec<String>,
    pub tags: Vec<String>,
    pub parameters: Vec<Parameter>,
    pub bodies: Vec<(String, Sample)>,
    pub responses: Vec<Response>,
    pub security: Vec<Requirement>,
    pub servers: Vec<Server>,
}

pub(crate) struct Parameter {
    pub name: String,
    pub place: &'static str,
    pub description: Option<String>,
    pub required: bool,
    pub example: Option<String>,
    pub kinds: Vec<&'static str>,
    pub is_secret: bool,
}

impl Parameter {
    fn is_same(&self, other: &Self) -> bool {
        let same_name = if self.place == "header" {
            self.name.eq_ignore_ascii_case(&other.name)
        } else {
            self.name == other.name
        };
        same_name && self.place == other.place
    }

    fn absorb(&mut self, other: Self) {
        self.required &= other.required;
        self.is_secret |= other.is_secret;
        self.kinds.extend(other.kinds);
        self.description = self.description.take().or(other.description);
        self.example = self.example.take().or(other.example);
    }

    fn to_value(&self) -> Value {
        let mut parameter = Map::new();
        parameter.insert("name".into(), json!(self.name));
        parameter.insert("in".into(), json!(self.place));
        if let Some(description) = &self.description {
            parameter.insert("description".into(), json!(description));
        }
        if self.required || self.place == "path" {
            parameter.insert("required".into(), json!(true));
        }
        let kind = match self.kinds.split_first() {
            Some((first, rest)) if rest.iter().all(|kind| kind == first) => first,
            _ => "string",
        };
        parameter.insert(
            "schema".into(),
            if self.is_secret {
                json!({ "type": "string", "format": "password" })
            } else {
                json!({ "type": kind })
            },
        );
        if let Some(example) = self.example.as_ref().filter(|_| !self.is_secret) {
            let read = match kind {
                "string" => json!(example),
                _ => serde_json::from_str(example).unwrap_or_else(|_| json!(example)),
            };
            parameter.insert("example".into(), read);
        }
        Value::Object(parameter)
    }
}

pub(crate) fn kind_of(text: &str) -> &'static str {
    const MOST_DIGITS: usize = 15;
    if text == "true" || text == "false" {
        return "boolean";
    }
    let digits = text.strip_prefix('-').unwrap_or(text);
    let is_number =
        !digits.is_empty() && digits.len() <= MOST_DIGITS && digits.bytes().all(|byte| byte.is_ascii_digit());
    let is_plain = text == "0" || !digits.starts_with('0');
    if is_number && is_plain { "integer" } else { "string" }
}

pub(crate) struct Response {
    pub status: u16,
    pub name: String,
    pub sample: Option<Sample>,
}

impl Endpoint {
    pub fn add_parameter(&mut self, parameter: Parameter) {
        match self.parameters.iter_mut().find(|known| known.is_same(&parameter)) {
            Some(known) => known.absorb(parameter),
            None => self.parameters.push(parameter),
        }
    }

    pub fn absorb(&mut self, other: Self) {
        for known in &mut self.parameters {
            if !other.parameters.iter().any(|parameter| parameter.is_same(known)) {
                known.required = false;
            }
        }
        for mut parameter in other.parameters {
            if !self.parameters.iter().any(|known| known.is_same(&parameter)) {
                parameter.required = false;
            }
            self.add_parameter(parameter);
        }
        self.names.extend(other.names);
        self.bodies.extend(other.bodies);
        self.responses.extend(other.responses);
        for description in other.descriptions {
            push_new(&mut self.descriptions, description);
        }
        for tag in other.tags {
            push_new(&mut self.tags, tag);
        }
        for requirement in other.security {
            push_new(&mut self.security, requirement);
        }
        for server in other.servers {
            push_new(&mut self.servers, server);
        }
    }

    pub fn to_value(&self, id: String, usual: &[Requirement], needs_servers: bool) -> Value {
        let mut operation = Map::new();
        if !self.tags.is_empty() {
            operation.insert("tags".into(), json!(self.tags));
        }
        if let Some(name) = self.names.first().filter(|name| !name.is_empty()) {
            operation.insert("summary".into(), json!(name));
        }
        if !self.descriptions.is_empty() {
            operation.insert("description".into(), json!(self.descriptions.join("\n\n")));
        }
        operation.insert("operationId".into(), json!(id));
        if needs_servers && !self.servers.is_empty() {
            let servers: Vec<Value> = self.servers.iter().map(Server::to_value).collect();
            operation.insert("servers".into(), json!(servers));
        }
        if self.security != usual {
            operation.insert("security".into(), security_value(&self.security));
        }
        if !self.parameters.is_empty() {
            let parameters: Vec<Value> = self.parameters.iter().map(Parameter::to_value).collect();
            operation.insert("parameters".into(), json!(parameters));
        }
        if !self.bodies.is_empty() {
            let samples: Vec<(&str, &Sample)> = self.bodies.iter().map(|(name, body)| (name.as_str(), body)).collect();
            operation.insert("requestBody".into(), json!({ "content": content(&samples) }));
        }
        operation.insert("responses".into(), self.responses_value());
        Value::Object(operation)
    }

    fn responses_value(&self) -> Value {
        let mut statuses: Vec<u16> = self.responses.iter().map(|response| response.status).collect();
        statuses.sort_unstable();
        statuses.dedup();
        let mut responses = Map::new();
        for status in statuses {
            let saved: Vec<&Response> = self
                .responses
                .iter()
                .filter(|response| response.status == status)
                .collect();
            let mut response = Map::new();
            let name = saved
                .iter()
                .map(|response| response.name.as_str())
                .find(|name| !name.is_empty());
            response.insert("description".into(), json!(name.unwrap_or("Saved response")));
            let samples: Vec<(&str, &Sample)> = saved
                .iter()
                .filter_map(|response| Some((response.name.as_str(), response.sample.as_ref()?)))
                .collect();
            if !samples.is_empty() {
                response.insert("content".into(), content(&samples));
            }
            responses.insert(status.to_string(), Value::Object(response));
        }
        if responses.is_empty() {
            responses.insert("200".into(), json!({ "description": "Successful response" }));
        }
        if self.path.contains('{') && !responses.contains_key("404") {
            responses.insert("default".into(), json!({ "description": "Any other response" }));
        }
        Value::Object(responses)
    }
}

pub(crate) fn security_value(requirements: &[Requirement]) -> Value {
    match requirements {
        [Requirement::Open] => json!([]),
        several => several.iter().map(Requirement::to_value).collect(),
    }
}

pub(crate) fn push_new<T: PartialEq>(list: &mut Vec<T>, item: T) {
    if !list.contains(&item) {
        list.push(item);
    }
}

fn content(samples: &[(&str, &Sample)]) -> Value {
    let mut media_types: Vec<&str> = Vec::new();
    for (_, sample) in samples {
        push_new(&mut media_types, sample.media_type.as_str());
    }
    let content = media_types.into_iter().map(|media_type| {
        let alike = samples.iter().filter(|(_, sample)| sample.media_type == media_type);
        let alike: Vec<(&str, &Sample)> = alike.copied().collect();
        (media_type.to_owned(), media_type_value(&alike))
    });
    Value::Object(content.collect())
}

fn media_type_value(samples: &[(&str, &Sample)]) -> Value {
    let mut media_type = Map::new();
    let values: Vec<&Value> = samples.iter().filter_map(|(_, sample)| sample.value.as_ref()).collect();
    let mut schema = schema::infer(&values);
    if samples.iter().any(|(_, sample)| sample.is_file) {
        schema = json!({ "type": "string", "format": "binary" });
    }
    describe_fields(&mut schema, samples);
    if schema != json!({}) {
        media_type.insert("schema".into(), schema);
    }
    let examples: Vec<(&str, &Value)> = samples
        .iter()
        .filter(|(_, sample)| sample.keeps_example)
        .filter_map(|(name, sample)| Some((*name, sample.value.as_ref()?)))
        .collect();
    match examples.as_slice() {
        [] => {}
        [(_, only)] => {
            media_type.insert("example".into(), (*only).clone());
        }
        several => {
            let mut named = Map::new();
            for (name, value) in several {
                let name = if name.is_empty() { "Example" } else { name };
                named.insert(
                    unused_name(name, " ", |name| named.contains_key(name)),
                    json!({ "value": value }),
                );
            }
            media_type.insert("examples".into(), Value::Object(named));
        }
    }
    Value::Object(media_type)
}

fn describe_fields(schema: &mut Value, samples: &[(&str, &Sample)]) {
    let fields = samples.iter().flat_map(|(_, sample)| &sample.fields);
    let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) else {
        return;
    };
    for field in fields {
        let mut property = Map::new();
        property.insert("type".into(), json!("string"));
        if field.is_file {
            property.insert("format".into(), json!("binary"));
        } else if field.is_secret {
            property.insert("format".into(), json!("password"));
        }
        if let Some(description) = &field.description {
            property.insert("description".into(), json!(description));
        }
        properties.insert(field.name.clone(), Value::Object(property));
    }
}

pub(crate) fn unused_name(wanted: &str, separator: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let mut name = wanted.to_owned();
    let mut number = 2;
    while is_taken(&name) {
        name = format!("{wanted}{separator}{number}");
        number += 1;
    }
    name
}

#[cfg(test)]
#[path = "../../tests/convert/endpoint.rs"]
mod tests;
