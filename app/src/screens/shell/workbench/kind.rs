use serde::{Deserialize, Serialize};

use super::arrangement::Side;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelKind {
    Explorer,
    Requests,
    Response,
    Docs,
    History,
    Problems,
    EndpointEditor,
    SpecPreview,
    Schemas,
    Schema,
    Example,
    Source,
    Form,
    Servers,
    Auth,
}

impl PanelKind {
    pub const TOOLS: [Self; 5] = [
        Self::Explorer,
        Self::Response,
        Self::Docs,
        Self::History,
        Self::Problems,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Explorer => "Endpoints",
            Self::Requests => "Request",
            Self::Response => "Response",
            Self::Docs => "Docs",
            Self::History => "History",
            Self::Problems => "Problems",
            Self::EndpointEditor => "Endpoint",
            Self::SpecPreview => "Spec preview",
            Self::Schemas => "Schemas",
            Self::Schema => "Schema",
            Self::Example => "Example",
            Self::Source => "Source",
            Self::Form => "Form",
            Self::Servers => "Servers",
            Self::Auth => "Auth",
        }
    }

    pub fn is_tool(self) -> bool {
        Self::TOOLS.contains(&self)
    }

    pub fn can_hide(self) -> bool {
        self.is_tool() || matches!(self, Self::SpecPreview | Self::Example | Self::Form | Self::Auth)
    }

    pub fn side(self) -> Side {
        match self {
            Self::Explorer | Self::Schemas => Side::Left,
            Self::History | Self::Problems => Side::Bottom,
            _ => Side::Right,
        }
    }
}
