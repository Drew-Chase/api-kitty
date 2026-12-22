use gpui_kit::{Context, IntoElement, ParentElement, Styled, div, px};
use kitten_ui::prelude::*;

use super::Shell;
use crate::request::ActiveServer;
use crate::state::OpenDocument;

const WIDEST: f32 = 240.;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    InSpec(String),
    Custom(String),
}

#[derive(Debug, Default)]
pub struct Choices {
    pub labels: Vec<String>,
    pub choices: Vec<Choice>,
    pub selected: Option<usize>,
}

impl Choices {
    pub fn of(document: &OpenDocument) -> Self {
        let servers = document.servers();
        let active = document.active_server();
        let mut found = Self {
            labels: labels(&servers),
            choices: servers
                .into_iter()
                .map(|server| Choice::InSpec(server.template))
                .collect(),
            selected: None,
        };
        if let Some(url) = &document.server_selection().custom_url {
            found.labels.push(format!("Custom: {url}"));
            found.choices.push(Choice::Custom(url.clone()));
        }
        let current = active.map(|active| match active.is_custom {
            true => Choice::Custom(active.template),
            false => Choice::InSpec(active.template),
        });
        found.selected = found.choices.iter().position(|choice| Some(choice) == current.as_ref());
        found
    }
}

impl Shell {
    pub(super) fn server_choice(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let document = self.state.active_document(cx)?;
        let Choices {
            labels,
            choices,
            selected,
        } = Choices::of(document.read(cx));
        let select = Select::new("server", "Server", selected)
            .icon(Icon::Globe)
            .placeholder("No server")
            .disabled(choices.is_empty())
            .options(labels)
            .on_select(move |index, _, cx| {
                let Some(choice) = choices.get(*index).cloned() else {
                    return;
                };
                document.update(cx, |document, cx| match choice {
                    Choice::InSpec(template) => document.choose_server(template, cx),
                    Choice::Custom(url) => document.use_custom_server(url, cx),
                });
            });
        let area = div().flex().flex_none().max_w(px(WIDEST)).overflow_hidden().p(px(2.));
        Some(area.child(select))
    }
}

fn labels(servers: &[ActiveServer]) -> Vec<String> {
    let is_shared = |label: &str| servers.iter().filter(|server| server.label == label).count() > 1;
    let labels = servers.iter().map(|server| {
        if is_shared(&server.label) && server.label != server.address {
            format!("{} ({})", server.label, server.address)
        } else {
            server.label.clone()
        }
    });
    labels.collect()
}

#[cfg(test)]
#[path = "../../../tests/screens/shell/server_choice.rs"]
mod tests;
