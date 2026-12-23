mod address;
mod body;
mod endpoint;
mod json_text;
mod path;
mod schema;
mod secrets;
mod security;
mod variables;

use std::collections::{HashMap, HashSet};

use kitten_spec::{Document, Format, Method, NAME_KEY};
use percent_encoding::percent_decode_str;
use serde_json::{Map, Value, json};

use crate::{
    ImportError, NoteKind, Report,
    collection::{Auth, AuthKind, Collection, Field, Folder, Item, KeyPlace, Request, Variable},
};
use address::Server;
use body::Findings;
use endpoint::{Endpoint, Parameter, Response, kind_of};
use secrets::{Secrets, is_encrypted, is_secret_name, is_secret_variable};
use security::{Requirement, Schemes};
use variables::{Lookup, Scope};

pub(crate) use body::is_json;

pub struct Imported {
    pub name: String,
    pub document: Document,
    pub report: Report,
}

pub(crate) fn convert(collection: &Collection, format: Format) -> Result<Imported, ImportError> {
    let secrets = Secrets::gather(collection);
    let mut converter = Converter::new(collection, &secrets);
    converter.collection();
    let (content, mut report) = converter.finish();
    report.tidy();
    Ok(Imported {
        name: secrets.clean_name(&collection.name),
        document: Document::imported(content, format)?,
        report,
    })
}

struct Converter<'a> {
    collection: &'a Collection,
    secrets: &'a Secrets,
    schemes: Schemes,
    report: Report,
    endpoints: Vec<Endpoint>,
    paths: HashMap<String, String>,
    positions: HashMap<(String, String), usize>,
}

#[derive(Clone)]
struct Context<'a> {
    without_environment: Scope<'a>,
    scope: Scope<'a>,
    auth: &'a Auth,
    auth_scope: Scope<'a>,
    headers: Vec<&'a Field>,
    folders: Vec<String>,
}

impl<'a> Context<'a> {
    fn place(&self, name: &str) -> String {
        let mut names = self.folders.clone();
        names.push(name.to_owned());
        names.join(" / ")
    }

    fn inside(&self, variables: &'a [Variable], auth: &'a Auth) -> Self {
        let mut inner = self.clone();
        inner.without_environment = self.without_environment.with(variables);
        inner.scope = self.scope.with(variables);
        if auth.kind != AuthKind::Inherit {
            inner.auth = auth;
            inner.auth_scope = inner.scope.clone();
        }
        inner
    }
}

impl<'a> Converter<'a> {
    fn new(collection: &'a Collection, secrets: &'a Secrets) -> Self {
        Self {
            collection,
            secrets,
            schemes: Schemes::default(),
            report: Report::default(),
            endpoints: Vec::new(),
            paths: HashMap::new(),
            positions: HashMap::new(),
        }
    }

    fn collection(&mut self) {
        let collection = self.collection;
        let without_environment = Scope::new(&self.secrets.names).with(&collection.variables);
        let scope = match collection.environments.first() {
            Some(environment) => without_environment.with(&environment.variables),
            None => without_environment.clone(),
        };
        let context = Context {
            without_environment,
            auth: &collection.auth,
            auth_scope: scope.clone(),
            scope,
            headers: collection.headers.iter().collect(),
            folders: Vec::new(),
        };
        self.note_owner("Collection", &collection.auth, &collection.variables);
        for environment in &collection.environments {
            let name = self.secrets.clean_name(&environment.name);
            self.note_variables(&format!("Environment {name}"), &environment.variables);
        }
        for skipped in &collection.skipped {
            let place = self.secrets.clean_name(&skipped.place);
            self.report.add(NoteKind::NotImported, place, &skipped.what);
        }
        self.items(&collection.items, &context);
    }

    fn note_owner(&mut self, place: &str, auth: &Auth, variables: &[Variable]) {
        if !auth.secrets.is_empty() {
            self.report.add(NoteKind::SecretLeftOut, place, "sign-in details");
        }
        self.note_variables(place, variables);
    }

    fn note_variables(&mut self, place: &str, variables: &[Variable]) {
        let secret = |variable: &&Variable| is_secret_variable(variable) || self.secrets.names.contains(&variable.name);
        for variable in variables.iter().filter(secret) {
            if !variable.value.is_empty() {
                let detail = format!("the variable {}", variable.name);
                self.report.add(NoteKind::SecretLeftOut, place, detail);
            }
        }
    }

    fn items(&mut self, items: &'a [Item], context: &Context<'a>) {
        for item in items {
            match item {
                Item::Folder(folder) => self.folder(folder, context),
                Item::Request(request) => self.request(request, context),
            }
        }
    }

    fn folder(&mut self, folder: &'a Folder, context: &Context<'a>) {
        let mut inner = context.inside(&folder.variables, &folder.auth);
        let name = self.secrets.clean_name(&folder.name);
        self.note_owner(&context.place(&name), &folder.auth, &folder.variables);
        inner.folders.push(name);
        inner.headers.extend(&folder.headers);
        self.items(&folder.items, &inner);
    }

    fn request(&mut self, request: &'a Request, context: &Context<'a>) {
        let name = self.secrets.clean_name(&request.name);
        let place = context.place(&name);
        let method = request.method.trim().to_ascii_uppercase();
        if !is_known_method(&method) {
            let detail = format!("The method {method}, which OpenAPI can't describe");
            self.report.add(NoteKind::NotImported, place, detail);
            return;
        }
        self.report.requests += 1;
        self.note_owner(&place, &request.auth, &request.variables);
        let context = context.inside(&request.variables, &request.auth);
        let mut endpoint = self.endpoint(request, &context, method, name, &place);
        let shape = path::shape(&endpoint.path);
        let template = self.paths.entry(shape).or_insert_with(|| endpoint.path.clone()).clone();
        use_names_of(&mut endpoint, template);
        let key = (endpoint.path.clone(), endpoint.method.clone());
        match self.positions.get(&key) {
            Some(position) => {
                let known = &mut self.endpoints[*position];
                let first = known.names.first().cloned().unwrap_or_default();
                known.absorb(endpoint);
                let detail = format!("Joined with \"{first}\", which has the same method and path");
                self.report.add(NoteKind::Combined, place, detail);
            }
            None => {
                self.positions.insert(key, self.endpoints.len());
                self.endpoints.push(endpoint);
            }
        }
    }

    fn endpoint(
        &mut self,
        request: &'a Request,
        context: &Context<'a>,
        method: String,
        name: String,
        place: &str,
    ) -> Endpoint {
        let environments = &self.collection.environments;
        let target = address::split(&request.url, &context.without_environment, environments, self.secrets);
        if address_has_password(&request.url) {
            self.report
                .add(NoteKind::SecretLeftOut, place, "the password in the address");
        }
        for variable in target.servers.iter().flat_map(|server| &server.variables) {
            let detail = format!(
                "The address uses {}, which has no value. Set it under Servers",
                variable.0
            );
            self.report.add(NoteKind::NeedsAttention, "Collection", detail);
        }
        let mut endpoint = Endpoint {
            method,
            names: vec![name.clone()],
            servers: target.servers,
            ..Endpoint::default()
        };
        if !context.folders.is_empty() {
            endpoint.tags.push(context.folders.join(" / "));
        }
        let description = request
            .description
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty());
        endpoint
            .descriptions
            .extend(description.map(|text| self.secrets.clean(text)));
        self.path(&mut endpoint, &target.path, request, context, place);
        self.query(&mut endpoint, &target.query, request, context, place);
        let (content_type, header_auth) = self.headers(&mut endpoint, request, context, place);
        self.sign_in(&mut endpoint, header_auth, context, place);

        let mut findings = Findings::default();
        let sample = body::of_request(
            &request.body,
            content_type.as_deref(),
            &context.scope,
            self.secrets,
            &mut findings,
        );
        endpoint.bodies.extend(sample.map(|sample| (name, sample)));
        self.add_findings(findings, "the request body", place);
        for response in &request.responses {
            let name = self.secrets.clean_name(&response.name);
            let mut findings = Findings::default();
            let sample = body::of_response(response, &context.scope, self.secrets, &mut findings);
            self.add_findings(findings, &format!("the saved response \"{name}\""), place);
            endpoint.responses.push(Response {
                status: response
                    .status
                    .filter(|status| (100..600).contains(status))
                    .unwrap_or(200),
                sample,
                name,
            });
        }
        endpoint
    }

    fn add_findings(&mut self, findings: Findings, body: &str, place: &str) {
        for secret in findings.secrets {
            let detail = format!("{} in {body}", self.secrets.clean_name(&secret));
            self.report.add(NoteKind::SecretLeftOut, place, detail);
        }
        for problem in findings.problems {
            self.report.add(
                NoteKind::NeedsAttention,
                place,
                format!("No example was made from {body}. {problem}"),
            );
        }
    }

    fn path(&mut self, endpoint: &mut Endpoint, raw: &str, request: &Request, context: &Context, place: &str) {
        let path = path::read(raw, self.secrets);
        endpoint.path = path.template;
        for parameter in path.parameters {
            let given = request.path_values.iter().find(|field| field.name == parameter.source);
            let mut field = given.cloned().unwrap_or_else(|| Field::new(&parameter.source, ""));
            if parameter.is_variable {
                field.value = format!("{{{{{}}}}}", parameter.source);
            }
            field.enabled = true;
            let mut read = self.parameter(&field, "path", context, place);
            read.name = parameter.name;
            endpoint.parameters.push(read);
        }
    }

    fn query(&mut self, endpoint: &mut Endpoint, raw: &str, request: &Request, context: &Context, place: &str) {
        let written = raw.split('&').filter(|pair| !pair.is_empty()).map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            Field::new(decoded(name), decoded(value))
        });
        let listed = |field: &Field| request.query.iter().any(|known| known.name == field.name);
        let written: Vec<Field> = written.filter(|field| !listed(field)).collect();
        for field in request.query.iter().chain(&written) {
            let parameter = self.parameter(field, "query", context, place);
            let is_repeated = endpoint
                .parameters
                .iter()
                .any(|known| known.place == "query" && known.name == parameter.name);
            if is_repeated && field.enabled {
                let detail = format!(
                    "The query has more than one {}. OpenAPI allows one, so only the first is kept",
                    parameter.name
                );
                self.report.add(NoteKind::NeedsAttention, place, detail);
            }
            if !is_repeated && !parameter.name.is_empty() {
                endpoint.parameters.push(parameter);
            }
        }
    }

    fn headers(
        &mut self,
        endpoint: &mut Endpoint,
        request: &'a Request,
        context: &Context<'a>,
        place: &str,
    ) -> (Option<String>, Option<Auth>) {
        let mut content_type = None;
        let mut auth = None;
        let mut seen: HashSet<String> = HashSet::new();
        let nearest_first = request.headers.iter().chain(context.headers.iter().rev().copied());
        for header in nearest_first.filter(|header| !header.name.trim().is_empty()) {
            let lowercase = header.name.trim().to_ascii_lowercase();
            if !seen.insert(lowercase.clone()) {
                continue;
            }
            match lowercase.as_str() {
                "accept" => {}
                "content-type" if header.enabled => {
                    if let Lookup::Known(value) = context.scope.resolve(&header.value) {
                        content_type = Some(value);
                    }
                }
                "content-type" => {}
                "authorization" if header.enabled => auth = Some(auth_of_header(&header.value)),
                "authorization" => {}
                "cookie" => self.report.add(NoteKind::SecretLeftOut, place, "the Cookie header"),
                _ => {
                    let parameter = self.parameter(header, "header", context, place);
                    endpoint.add_parameter(parameter);
                }
            }
        }
        (content_type, auth)
    }

    fn sign_in(&mut self, endpoint: &mut Endpoint, header: Option<Auth>, context: &Context, place: &str) {
        let is_open = matches!(context.auth.kind, AuthKind::Inherit | AuthKind::None);
        if header.is_some() {
            self.report
                .add(NoteKind::SecretLeftOut, place, "the Authorization header");
        }
        let (auth, scope) = match &header {
            Some(auth) if is_open => (auth, &context.scope),
            _ => (context.auth, &context.auth_scope),
        };
        let mut problems = Vec::new();
        let requirement = self.schemes.require(auth, scope, self.secrets, &mut problems);
        endpoint.security = vec![requirement];
        for problem in problems {
            self.report.add(NoteKind::NotImported, place, problem);
        }
    }

    fn parameter(&mut self, field: &Field, location: &'static str, context: &Context, place: &str) -> Parameter {
        let hides_secret = body::hides_secret(field, &context.scope, self.secrets);
        let name = self
            .secrets
            .clean_name(body::filled(&field.name, &context.scope).trim());
        if hides_secret && location != "path" {
            let detail = format!("{name} in the {location}");
            self.report.add(NoteKind::SecretLeftOut, place, detail);
        }
        let example = body::public_value(field, &context.scope, self.secrets).filter(|value| !is_encrypted(value));
        let description = field
            .description
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty());
        Parameter {
            name,
            place: location,
            description: description.map(|text| self.secrets.clean(text)),
            required: field.enabled,
            kinds: example.iter().map(|value| kind_of(value)).collect(),
            example,
            is_secret: hides_secret || is_secret_name(&field.name),
        }
    }

    fn finish(mut self) -> (Value, Report) {
        let collection = self.collection;
        self.report.endpoints = self.endpoints.len();
        let usual_servers = most_common(self.endpoints.iter().map(|endpoint| &endpoint.servers));
        let usual_security = self.usual_security();

        let title = self.secrets.clean_name(collection.name.trim());
        let title = if title.is_empty() {
            "Imported collection".to_owned()
        } else {
            title
        };
        let mut info = Map::new();
        info.insert("title".into(), json!(title));
        let version = collection
            .version
            .as_deref()
            .map(str::trim)
            .filter(|version| !version.is_empty());
        info.insert("version".into(), json!(version.unwrap_or("0.1.0")));
        let description = collection.description.as_deref().map(str::trim);
        if let Some(description) = description.filter(|text| !text.is_empty()) {
            info.insert("description".into(), json!(self.secrets.clean(description)));
        }

        let mut root = Map::new();
        root.insert("openapi".into(), json!("3.1.0"));
        root.insert(NAME_KEY.into(), json!(title));
        root.insert("info".into(), Value::Object(info));
        let servers = self.servers(&usual_servers);
        if !servers.is_empty() {
            root.insert("servers".into(), json!(servers));
        }
        let mut tags = Vec::new();
        for tag in self.endpoints.iter().flat_map(|endpoint| &endpoint.tags) {
            endpoint::push_new(&mut tags, tag.as_str());
        }
        if !tags.is_empty() {
            let tags: Vec<Value> = tags.into_iter().map(|name| json!({ "name": name })).collect();
            root.insert("tags".into(), json!(tags));
        }
        if usual_security != [Requirement::Open] {
            root.insert("security".into(), endpoint::security_value(&usual_security));
        }
        root.insert("paths".into(), self.paths(&usual_servers, &usual_security));
        if let Some(schemes) = self.schemes.into_value() {
            root.insert("components".into(), json!({ "securitySchemes": schemes }));
        }
        (Value::Object(root), self.report)
    }

    fn usual_security(&self) -> Vec<Requirement> {
        let open = [Requirement::Open];
        let (without, with): (Vec<_>, Vec<_>) = self
            .endpoints
            .iter()
            .map(|endpoint| &endpoint.security)
            .partition(|security| security.contains(&Requirement::Open));
        let usual = most_common(with.iter().copied());
        let uses = with.iter().filter(|security| ***security == usual).count();
        if uses == 0 || uses < without.len() {
            return open.to_vec();
        }
        usual
    }

    fn servers(&self, usual: &[Server]) -> Vec<Value> {
        let mut servers: Vec<&Server> = usual.iter().collect();
        let mut known: HashSet<&str> = usual.iter().map(|server| server.url.as_str()).collect();
        for server in self.endpoints.iter().flat_map(|endpoint| &endpoint.servers) {
            if known.insert(&server.url) {
                servers.push(server);
            }
        }
        servers.into_iter().map(Server::to_value).collect()
    }

    fn paths(&mut self, usual_servers: &[Server], usual_security: &[Requirement]) -> Value {
        let mut ids = OperationIds::default();
        let mut paths = Map::new();
        for endpoint in &self.endpoints {
            let is_elsewhere = !endpoint.servers.is_empty() && endpoint.servers != usual_servers;
            if is_elsewhere {
                let url = endpoint.servers.first().map_or("", |server| server.url.as_str());
                let detail = format!("Uses the address {url}, unlike most requests. Choose that server before sending");
                let name = endpoint.names.first().cloned().unwrap_or_default();
                self.report.add(NoteKind::NeedsAttention, name, detail);
            }
            let operation = endpoint.to_value(ids.next(endpoint), usual_security, is_elsewhere);
            let item = paths.entry(endpoint.path.clone()).or_insert_with(|| json!({}));
            if let Some(item) = item.as_object_mut() {
                item.insert(endpoint.method.to_ascii_lowercase(), operation);
            }
        }
        Value::Object(paths)
    }
}

fn is_known_method(method: &str) -> bool {
    Method::from_key(&method.to_ascii_lowercase()).is_some()
}

fn use_names_of(endpoint: &mut Endpoint, template: String) {
    if endpoint.path == template {
        return;
    }
    let names = path::names(&template);
    let parameters = endpoint
        .parameters
        .iter_mut()
        .filter(|parameter| parameter.place == "path");
    for (parameter, name) in parameters.zip(names) {
        parameter.name = name;
    }
    endpoint.path = template;
}

fn address_has_password(url: &str) -> bool {
    secrets::split_credentials(url).is_some()
}

fn decoded(text: &str) -> String {
    percent_decode_str(&text.replace('+', " "))
        .decode_utf8_lossy()
        .into_owned()
}

fn auth_of_header(value: &str) -> Auth {
    let value = value.trim();
    let scheme = value.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    let kind = match scheme.as_str() {
        "basic" => AuthKind::Basic,
        "digest" => AuthKind::Digest,
        "bearer" => AuthKind::Bearer,
        _ if value.starts_with("{{") => AuthKind::Bearer,
        _ => AuthKind::ApiKey {
            name: "Authorization".to_owned(),
            place: KeyPlace::Header,
        },
    };
    Auth::new(kind, [])
}

fn most_common<'a, T: PartialEq + Clone + 'a>(lists: impl Iterator<Item = &'a Vec<T>>) -> Vec<T> {
    let mut counted: Vec<(&Vec<T>, usize)> = Vec::new();
    for list in lists.filter(|list| !list.is_empty()) {
        match counted.iter_mut().find(|(known, _)| *known == list) {
            Some((_, count)) => *count += 1,
            None => counted.push((list, 1)),
        }
    }
    let most = counted.iter().map(|(_, count)| *count).max().unwrap_or(0);
    let found = counted.into_iter().find(|(_, count)| *count == most);
    found.map(|(list, _)| list.clone()).unwrap_or_default()
}

#[derive(Default)]
struct OperationIds {
    taken: HashSet<String>,
    next_numbers: HashMap<String, usize>,
}

impl OperationIds {
    fn next(&mut self, endpoint: &Endpoint) -> String {
        let name = endpoint.names.first().map(String::as_str).unwrap_or_default();
        let mut base = camel_case(name);
        if base.is_empty() {
            base = camel_case(&format!("{} {}", endpoint.method.to_ascii_lowercase(), endpoint.path));
        }
        if self.taken.insert(base.clone()) {
            return base;
        }
        let number = self.next_numbers.entry(base.clone()).or_insert(2);
        loop {
            let id = format!("{base}{number}");
            *number += 1;
            if self.taken.insert(id.clone()) {
                return id;
            }
        }
    }
}

fn camel_case(text: &str) -> String {
    let words = text.split(|character: char| !character.is_ascii_alphanumeric());
    let mut joined = String::new();
    for word in words.filter(|word| !word.is_empty()) {
        let (first, rest) = word.split_at(1);
        if joined.is_empty() {
            joined.push_str(&first.to_ascii_lowercase());
        } else {
            joined.push_str(&first.to_ascii_uppercase());
        }
        joined.push_str(rest);
    }
    joined
}

#[cfg(test)]
#[path = "../../tests/convert/mod.rs"]
mod tests;
