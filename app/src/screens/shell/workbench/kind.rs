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
    pub fn can_hide(self) -> bool {
        matches!(
            self,
            Self::Explorer | Self::Response | Self::Docs | Self::History | Self::Problems
        )
    }

    pub fn side(self) -> Side {
        match self {
            Self::Explorer | Self::Schemas => Side::Left,
            Self::History | Self::Problems => Side::Bottom,
            _ => Side::Right,
        }
    }
}
