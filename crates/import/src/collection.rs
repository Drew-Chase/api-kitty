#[derive(Clone, Default)]
pub struct Collection {
    pub name: String,
    pub description: Option<String>,
    pub version: Option<String>,
    pub auth: Auth,
    pub headers: Vec<Field>,
    pub variables: Vec<Variable>,
    pub environments: Vec<Environment>,
    pub items: Vec<Item>,
    pub skipped: Vec<Skipped>,
}

#[derive(Clone)]
pub enum Item {
    Folder(Box<Folder>),
    Request(Box<Request>),
}

#[derive(Clone, Default)]
pub struct Folder {
    pub name: String,
    pub auth: Auth,
    pub headers: Vec<Field>,
    pub variables: Vec<Variable>,
    pub items: Vec<Item>,
}

#[derive(Clone, Default)]
pub struct Request {
    pub name: String,
    pub description: Option<String>,
    pub method: String,
    pub url: String,
    pub path_values: Vec<Field>,
    pub query: Vec<Field>,
    pub headers: Vec<Field>,
    pub body: Body,
    pub auth: Auth,
    pub variables: Vec<Variable>,
    pub responses: Vec<SavedResponse>,
}

#[derive(Clone, Default)]
pub struct Field {
    pub name: String,
    pub value: String,
    pub description: Option<String>,
    pub enabled: bool,
}

impl Field {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            description: None,
            enabled: true,
        }
    }
}

#[derive(Clone, Default)]
pub enum Body {
    #[default]
    None,
    Json(String),
    Text {
        media_type: String,
        text: String,
    },
    Form(Vec<Field>),
    Multipart(Vec<Part>),
    File {
        media_type: String,
    },
    GraphQl {
        query: String,
        variables: String,
    },
}

#[derive(Clone, Default)]
pub struct Part {
    pub field: Field,
    pub is_file: bool,
}

#[derive(Clone, Default)]
pub struct Auth {
    pub kind: AuthKind,
    pub secrets: Vec<String>,
    pub username: String,
}

impl Auth {
    pub fn new(kind: AuthKind, secrets: impl IntoIterator<Item = String>) -> Self {
        Self {
            kind,
            secrets: secrets.into_iter().filter(|secret| !secret.is_empty()).collect(),
            username: String::new(),
        }
    }

    pub fn basic(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            ..Self::new(AuthKind::Basic, [password.into()])
        }
    }

    pub fn none() -> Self {
        Self::new(AuthKind::None, [])
    }
}

#[derive(Clone, Default, PartialEq)]
pub enum AuthKind {
    #[default]
    Inherit,
    None,
    Basic,
    Bearer,
    Digest,
    ApiKey {
        name: String,
        place: KeyPlace,
    },
    OAuth2(OAuth2),
    Unsupported(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPlace {
    Header,
    Query,
    Cookie,
}

#[derive(Clone, Default, PartialEq)]
pub struct OAuth2 {
    pub flow: OAuth2Flow,
    pub authorization_url: String,
    pub token_url: String,
    pub scope: String,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum OAuth2Flow {
    #[default]
    AuthorizationCode,
    ClientCredentials,
    Password,
    Implicit,
}

#[derive(Clone, Default)]
pub struct Variable {
    pub name: String,
    pub value: String,
    pub secret: bool,
    pub enabled: bool,
}

impl Variable {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            secret: false,
            enabled: true,
        }
    }
}

#[derive(Clone, Default)]
pub struct Environment {
    pub name: String,
    pub variables: Vec<Variable>,
}

#[derive(Clone, Default)]
pub struct SavedResponse {
    pub name: String,
    pub status: Option<u16>,
    pub media_type: Option<String>,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub place: String,
    pub what: String,
}

impl Skipped {
    pub fn new(place: impl Into<String>, what: impl Into<String>) -> Self {
        Self {
            place: place.into(),
            what: what.into(),
        }
    }
}
