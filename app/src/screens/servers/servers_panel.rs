use std::collections::HashMap;

use gpui_kit::{
    AnyElement, App, AppContext, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ListAlignment, ListState, ParentElement, Render, SharedString, Styled,
    Subscription, Window,
    base::dock::{Panel, PanelEvent},
    component::input::{InputEvent, InputState},
    div, list, px,
};
use kitten_spec::{Server, ServerVariable};
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    prelude::*,
    text_field::text_state,
};
use url::Url;

use super::header::header;
use super::server_dialog::ServerDialog;
use super::server_form::remove_server;
use crate::state::{AppState, DocumentEvent, OpenDocument, WorkspaceEvent};

const OVERDRAW: f32 = 400.;
const MAX_SHOWN_VARIABLES: usize = 20;
const MAX_OPTIONS: usize = 100;
const SPEC_NOTE: &str = "Servers and their variables are part of OpenAPI, so everyone who opens this file sees them.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Item {
    Empty,
    Server(usize),
    SpecNote,
    Custom,
}

struct VariableInput {
    state: Entity<InputState>,
    _subscription: Subscription,
}

pub struct ServersPanel {
    focus: FocusHandle,
    state: AppState,
    document: Option<Entity<OpenDocument>>,
    items: Vec<Item>,
    list: ListState,
    variable_inputs: HashMap<(String, String), VariableInput>,
    custom: Entity<InputState>,
    custom_error: Option<&'static str>,
    dialog: Option<(Entity<ServerDialog>, Subscription)>,
    document_events: Option<Subscription>,
    _subscriptions: [Subscription; 2],
}

impl ServersPanel {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let custom = text_state("", "http://localhost:3000", window, cx);
        let subscriptions = [
            cx.subscribe_in(&state.workspace, window, |panel, _, event, window, cx| {
                if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                    panel.follow(window, cx);
                }
            }),
            cx.subscribe_in(&custom, window, Self::on_custom_event),
        ];
        let mut panel = Self {
            focus: cx.focus_handle(),
            state,
            document: None,
            items: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            variable_inputs: HashMap::new(),
            custom,
            custom_error: None,
            dialog: None,
            document_events: None,
            _subscriptions: subscriptions,
        };
        panel.follow(window, cx);
        panel
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.dialog = None;
        self.custom_error = None;
        self.variable_inputs.clear();
        self.document_events = self.document.as_ref().map(|document| {
            cx.subscribe_in(document, window, |panel, _, event, window, cx| {
                if matches!(event, DocumentEvent::Changed(_) | DocumentEvent::ServerChanged) {
                    panel.refresh(window, cx);
                }
            })
        });
        self.list.reset(0);
        self.items.clear();
        self.custom.update(cx, |custom, cx| custom.set_value("", window, cx));
        self.refresh(window, cx);
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else {
            cx.notify();
            return;
        };
        let count = document.read(cx).outline().servers.len();
        let mut items: Vec<_> = (0..count).map(Item::Server).collect();
        if items.is_empty() {
            items.push(Item::Empty);
        }
        items.extend([Item::SpecNote, Item::Custom]);
        if items.len() == self.items.len() {
            self.list.remeasure();
        } else {
            self.list.reset(items.len());
        }
        self.items = items;
        self.sync_inputs(window, cx);
        cx.notify();
    }

    fn sync_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else {
            return;
        };
        let document = document.read(cx);
        let selection = document.server_selection();
        let servers = &document.outline().servers;
        let mut wanted: Vec<_> = self
            .variable_inputs
            .iter()
            .filter_map(|((template, name), input)| {
                let server = servers.iter().find(|server| &server.url == template)?;
                Some((input.state.clone(), selection.variable(server, name)?))
            })
            .collect();
        if let Some(url) = &selection.custom_url {
            wanted.push((self.custom.clone(), url.clone()));
        } else {
            wanted.push((self.custom.clone(), String::new()));
        }
        for (input, value) in wanted {
            let is_focused = input.focus_handle(cx).is_focused(window);
            if !is_focused && input.read(cx).value() != value.as_str() {
                input.update(cx, |input, cx| input.set_value(value, window, cx));
            }
        }
    }

    fn on_custom_event(&mut self, _: &Entity<InputState>, event: &InputEvent, _: &mut Window, cx: &mut Context<Self>) {
        let is_used = self
            .document
            .as_ref()
            .is_some_and(|document| document.read(cx).server_selection().uses_custom);
        match event {
            InputEvent::PressEnter { .. } => self.use_custom(cx),
            InputEvent::Blur if is_used => self.use_custom(cx),
            _ => {}
        }
    }

    fn use_custom(&mut self, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else {
            return;
        };
        let url = self.custom.read(cx).value().trim().to_owned();
        if !is_web_address(&url) {
            self.custom_error = Some("Type a full address, such as http://localhost:3000.");
            self.list.remeasure();
            cx.notify();
            return;
        }
        self.custom_error = None;
        let selection = document.read(cx).server_selection();
        if !selection.uses_custom || selection.custom_url.as_ref() != Some(&url) {
            document.update(cx, |document, cx| document.use_custom_server(url, cx));
        }
    }

    fn open_dialog(&mut self, index: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else {
            return;
        };
        let dialog = cx.new(|cx| ServerDialog::new(document, index, window, cx));
        let dismissed = cx.subscribe(&dialog, |panel, _, _: &DismissEvent, cx| {
            panel.dialog = None;
            cx.notify();
        });
        self.dialog = Some((dialog, dismissed));
        cx.notify();
    }

    fn remove(&mut self, index: usize, url: String, cx: &mut Context<Self>) {
        if let Some(document) = &self.document {
            document.update(cx, |document, cx| {
                document.edit(move |spec| remove_server(spec, index, &url), cx);
            });
        }
    }

    fn item(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let content = self.content(index, window, cx);
        div().flex().flex_col().w_full().child(content).into_any_element()
    }

    fn content(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (Some(item), Some(document)) = (self.items.get(index).copied(), self.document.clone()) else {
            return div().into_any_element();
        };
        match item {
            Item::Empty => div()
                .p(px(12.))
                .line_below(cx)
                .child(
                    code("This spec has no servers yet. Add one, or use your own below.")
                        .wrap()
                        .color(cx.colors().muted),
                )
                .into_any_element(),
            Item::Server(at) => self.server(&document, at, window, cx),
            Item::SpecNote => div()
                .p(px(12.))
                .child(Notice::new(Icon::File, SPEC_NOTE))
                .into_any_element(),
            Item::Custom => self.custom_section(&document, cx),
        }
    }

    fn server(
        &mut self,
        document: &Entity<OpenDocument>,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = document.read(cx);
        let servers = &open.outline().servers;
        let Some(server) = servers.get(at).cloned() else {
            return div().into_any_element();
        };
        let selection = open.server_selection().clone();
        let is_active = !(selection.uses_custom && selection.custom_url.is_some())
            && selection
                .active_in_spec(servers)
                .is_some_and(|active| std::ptr::eq(active, &servers[at]));
        let variables: Vec<_> = server
            .variables
            .iter()
            .take(MAX_SHOWN_VARIABLES)
            .enumerate()
            .map(|(number, variable)| {
                let current = selection.variable(&server, &variable.name).unwrap_or_default();
                self.variable((at, number), &server, variable, current, window, cx)
            })
            .collect();
        let hidden = server.variables.len().saturating_sub(MAX_SHOWN_VARIABLES);
        let more = (hidden > 0).then(|| note(format!("And {hidden} more variables")).color(cx.colors().muted));
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .line_below(cx)
            .child(self.server_title(at, &server, is_active, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(32.))
                    .px(px(10.))
                    .pixel_box(PixelBox::sunken(cx))
                    .child(div().flex_1().min_w_0().child(code(server.url.clone()).truncate())),
            )
            .children(variables)
            .children(more)
            .into_any_element()
    }

    fn server_title(&self, at: usize, server: &Server, is_active: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let name = server.description.clone().filter(|text| !text.is_empty());
        let name = name.unwrap_or_else(|| server.url.clone());
        let template = server.url.clone();
        let removed = server.url.clone();
        let chip = if is_active {
            used_now()
        } else {
            Chip::new("Use").on_click(
                ("use-server", at),
                cx.listener(move |panel, _, _, cx| {
                    if let Some(document) = &panel.document {
                        document.update(cx, |document, cx| document.choose_server(template.clone(), cx));
                    }
                }),
            )
        };
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(28.))
            .child(div().min_w_0().child(subheading(name).truncate()))
            .child(chip)
            .child(spacer())
            .child(
                IconButton::new(("edit-server", at), Icon::Pencil, "Edit server")
                    .on_click(cx.listener(move |panel, _, window, cx| panel.open_dialog(Some(at), window, cx))),
            )
            .child(
                IconButton::new(("remove-server", at), Icon::Trash, "Remove server")
                    .on_click(cx.listener(move |panel, _, _, cx| panel.remove(at, removed.clone(), cx))),
            )
    }

    fn variable(
        &mut self,
        (at, number): (usize, usize),
        server: &Server,
        variable: &ServerVariable,
        current: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_w_0()
            .child(code(variable.name.clone()).color(cx.colors().muted));
        let id = SharedString::from(format!("variable-{at}-{number}"));
        if variable.allowed.is_empty() {
            let state = self.variable_input(&server.url, &variable.name, current, window, cx);
            let label = format!("Your value for {}", variable.name);
            return row
                .child(div().w(px(180.)).child(TextField::new(&state).accessible_label(label)))
                .child(Chip::local_only())
                .into_any_element();
        }
        let options: Vec<String> = variable.allowed.iter().take(MAX_OPTIONS).cloned().collect();
        let selected = options.iter().position(|option| *option == current);
        let template = server.url.clone();
        let name = variable.name.clone();
        let chosen = options.clone();
        let select = Select::new(id, variable.name.clone(), selected)
            .options(options)
            .on_select(cx.listener(move |panel, index: &usize, _, cx| {
                if let (Some(document), Some(value)) = (&panel.document, chosen.get(*index)) {
                    let (template, name, value) = (template.clone(), name.clone(), value.clone());
                    document.update(cx, |document, cx| {
                        document.set_server_variable(&template, name, value, cx);
                    });
                }
            }));
        let values = format!("Values: {}", variable.allowed.join(", "));
        row.child(select)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(note(values).truncate().color(cx.colors().muted)),
            )
            .into_any_element()
    }

    fn variable_input(
        &mut self,
        template: &str,
        name: &str,
        current: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let key = (template.to_owned(), name.to_owned());
        if let Some(input) = self.variable_inputs.get(&key) {
            return input.state.clone();
        }
        let state = text_state(current, "Value", window, cx);
        let (template, name) = key.clone();
        let subscription = cx.subscribe(&state, move |panel, state, event, cx| {
            if !matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                return;
            }
            let value = state.read(cx).value().to_string();
            panel.keep_variable(&template, &name, value, cx);
        });
        self.variable_inputs.insert(
            key,
            VariableInput {
                state: state.clone(),
                _subscription: subscription,
            },
        );
        state
    }

    fn keep_variable(&self, template: &str, name: &str, value: String, cx: &mut Context<Self>) {
        let Some(document) = &self.document else { return };
        let open = document.read(cx);
        let server = open.outline().servers.iter().find(|server| server.url == template);
        let current = server.and_then(|server| open.server_selection().variable(server, name));
        if current.is_some_and(|current| current != value) {
            document.update(cx, |document, cx| {
                document.set_server_variable(template, name, value, cx)
            });
        }
    }

    fn custom_section(&self, document: &Entity<OpenDocument>, cx: &mut Context<Self>) -> AnyElement {
        let selection = document.read(cx).server_selection();
        let is_active = selection.uses_custom && selection.custom_url.is_some();
        let chip = if is_active {
            used_now()
        } else {
            Chip::new("Use").on_click("use-custom", cx.listener(|panel, _, _, cx| panel.use_custom(cx)))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .line_above(cx)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(28.))
                    .child(subheading("Your own server"))
                    .child(Chip::local_only())
                    .child(chip),
            )
            .child(TextField::new(&self.custom).accessible_label("Your own server URL"))
            .children(
                self.custom_error
                    .map(|error| note(error).wrap().color(cx.colors().server)),
            )
            .child(
                note("Only you see this address. It is not written to the spec.")
                    .wrap()
                    .color(cx.colors().muted),
            )
            .into_any_element()
    }
}

fn used_now() -> Chip {
    Chip::new("Used now").highlighted().icon(Icon::Check)
}

pub fn is_web_address(text: &str) -> bool {
    Url::parse(text).is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.has_host())
}

impl EventEmitter<PanelEvent> for ServersPanel {}

impl Focusable for ServersPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for ServersPanel {
    fn panel_name(&self) -> &'static str {
        "servers"
    }
}

impl PanelFace for ServersPanel {
    fn title(&self, _: &App) -> SharedString {
        "Servers".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Globe))
    }
}

impl Render for ServersPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = div().track_focus(&self.focus).flex().flex_col().size_full();
        if self.document.is_none() {
            return panel.child(
                EmptyState::new(Mascot::Idle, "No spec open").message("Open an OpenAPI file to see its servers."),
            );
        }
        let add = Button::new("add-server", "Add server")
            .icon(Icon::Plus)
            .on_click(cx.listener(|panel, _, window, cx| panel.open_dialog(None, window, cx)));
        let items = list(self.list.clone(), cx.processor(Self::item)).size_full();
        panel
            .child(header("Servers", Chip::in_spec(), add, cx))
            .child(div().flex_1().min_h_0().child(items))
            .children(self.dialog.as_ref().map(|(dialog, _)| dialog.clone()))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/servers/servers_panel.rs"]
mod tests;
