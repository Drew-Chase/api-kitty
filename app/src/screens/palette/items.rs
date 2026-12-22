use std::collections::HashMap;

use kitten_spec::Method;
use kitten_ui::prelude::Icon;

use crate::commands::Command;
use crate::state::{OperationKey, Outline};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Endpoints,
    Schemas,
    Commands,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Self::Endpoints => "Endpoints",
            Self::Schemas => "Schemas",
            Self::Commands => "Commands",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Endpoint(OperationKey),
    Schema(String),
    Command(usize),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub group: Group,
    pub target: Target,
    pub method: Option<Method>,
    pub label: String,
    pub detail: String,
    pub icon: Option<Icon>,
    pub search: String,
}

pub fn endpoint_items(outline: &Outline) -> Vec<Item> {
    outline
        .operations
        .iter()
        .map(|operation| {
            let detail = operation.summary.clone().unwrap_or_default();
            Item {
                group: Group::Endpoints,
                target: Target::Endpoint(OperationKey::new(operation.method, operation.path.clone())),
                method: Some(operation.method),
                label: operation.path.clone(),
                search: format!("{} {} {}", operation.method, operation.path, detail),
                detail,
                icon: None,
            }
        })
        .collect()
}

pub fn schema_items(outline: &Outline, uses: &HashMap<String, usize>) -> Vec<Item> {
    outline
        .schemas
        .iter()
        .map(|schema| {
            let count = uses.get(&schema.name).copied().unwrap_or(0);
            Item {
                group: Group::Schemas,
                target: Target::Schema(schema.name.clone()),
                method: None,
                label: schema.name.clone(),
                detail: uses_text(count),
                icon: Some(Icon::Braces),
                search: schema.name.clone(),
            }
        })
        .collect()
}

pub fn command_items(commands: &[Command]) -> Vec<Item> {
    commands
        .iter()
        .enumerate()
        .map(|(index, command)| {
            let detail = command.keystroke().map(|keys| shortcut_text(&keys)).unwrap_or_default();
            Item {
                group: Group::Commands,
                target: Target::Command(index),
                method: None,
                label: command.title.to_owned(),
                search: format!("{} {}", command.title, detail),
                detail,
                icon: Some(command_icon(command.action.name())),
            }
        })
        .collect()
}

pub fn uses_text(count: usize) -> String {
    match count {
        0 => "Not used".to_owned(),
        1 => "1 use".to_owned(),
        count => format!("{count} uses"),
    }
}

pub fn shortcut_text(keys: &str) -> String {
    keys.split('-').map(capitalize).collect::<Vec<_>>().join("+")
}

fn capitalize(word: &str) -> String {
    let mut characters = word.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

fn command_icon(action_name: &str) -> Icon {
    match action_name.rsplit("::").next().unwrap_or_default() {
        "NewSpec" | "NewEndpoint" => Icon::Plus,
        "OpenSettings" => Icon::Gear,
        "ResetLayout" | "ToggleEndpoints" | "ToggleResponse" | "ToggleDocs" | "ToggleHistory" | "ToggleProblems" => {
            Icon::Layout
        }
        "SaveSpec" | "SaveSpecAs" => Icon::Save,
        _ => Icon::Code,
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/palette/items.rs"]
mod tests;
