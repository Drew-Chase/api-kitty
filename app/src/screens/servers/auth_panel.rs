use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ListAlignment, ListState, ParentElement, Render, SharedString, Styled,
    Subscription, Window,
    base::dock::{Panel, PanelEvent},
    component::input::{InputEvent, InputState},
    div, list, px,
};
use kitten_spec::{ParameterLocation, SecurityKind, SecurityScheme};
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    prelude::*,
    text_field::password_state,
};

use super::forget_dialog::ForgetDialog;
use super::header::header;
use super::scheme_dialog::SchemeDialog;
use super::scheme_form::{SchemeForm, remove_scheme};
use super::values::{MAX_VALUE_ROWS, ValueRow, servers_active_first, value_rows};
use crate::request::CredentialSlot;
use crate::state::{AppState, DocumentEvent, OpenDocument, VaultEvent, WorkspaceEvent};

const OVERDRAW: f32 = 400.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Item {
    NoSchemes,
    Scheme(usize),
    ValuesTitle,
    ColumnTitles,
    NoValues,
    Value(usize),
    TooMany,
    Privacy,
    Forget,
}

struct SecretInput {
    state: Entity<InputState>,
    _subscription: Subscription,
}

enum Open {
    Scheme(Entity<SchemeDialog>),
    Remove(String),
    Forget(Entity<ForgetDialog>),
}

pub struct AuthPanel {
    focus: FocusHandle,
    state: AppState,
    document: Option<Entity<OpenDocument>>,
    items: Vec<Item>,
    list: ListState,
    rows: Vec<ValueRow>,
    endpoint_counts: HashMap<String, usize>,
    columns: Rc<[Column]>,
    inputs: HashMap<CredentialSlot, SecretInput>,
    needs_load: bool,
    open: Option<Open>,
    dismissal: Option<Subscription>,
    document_events: Vec<Subscription>,
    _workspace: Subscription,
}

impl AuthPanel {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace = cx.subscribe_in(&state.workspace, window, |panel, _, event, window, cx| {
            if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                panel.follow(window, cx);
            }
        });
        let columns: Rc<[Column]> = [
            Column::share("Scheme", 1.3),
            Column::share("Server", 1.),
            Column::share("Value", 2.6),
        ]
        .into();
        let mut panel = Self {
            focus: cx.focus_handle(),
            state,
            document: None,
            items: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            rows: Vec::new(),
            endpoint_counts: HashMap::new(),
            columns,
            inputs: HashMap::new(),
            needs_load: false,
            open: None,
            dismissal: None,
            document_events: Vec::new(),
            _workspace: workspace,
        };
        panel.follow(window, cx);
        panel
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.open = None;
        self.dismissal = None;
        self.inputs.clear();
        self.items.clear();
        self.list.reset(0);
        self.document_events.clear();
        if let Some(document) = self.document.clone() {
            let vault = document.read(cx).vault().clone();
            self.document_events
                .push(cx.subscribe_in(&document, window, Self::on_document_event));
            self.document_events
                .push(cx.subscribe_in(&vault, window, |panel, _, event, window, cx| {
                    if *event == VaultEvent::Changed {
                        panel.show_stored_values(window, cx);
                    }
                }));
        }
        self.refresh(cx);
    }

    fn on_document_event(
        &mut self,
        _: &Entity<OpenDocument>,
        event: &DocumentEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            DocumentEvent::Changed(_) | DocumentEvent::ServerChanged => self.refresh(cx),
            DocumentEvent::StatusChanged | DocumentEvent::Saved => {
                self.list.remeasure();
                cx.notify();
            }
            _ => {}
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else {
            self.rows.clear();
            cx.notify();
            return;
        };
        let document = document.read(cx);
        let outline = document.outline();
        self.rows = value_rows(
            &outline.security_schemes,
            &servers_active_first(document),
            MAX_VALUE_ROWS,
        );
        self.endpoint_counts = endpoint_counts(document);
        let mut items: Vec<_> = (0..outline.security_schemes.len()).map(Item::Scheme).collect();
        if items.is_empty() {
            items.push(Item::NoSchemes);
        }
        items.push(Item::ValuesTitle);
        if self.rows.is_empty() {
            items.push(Item::NoValues);
        } else {
            items.push(Item::ColumnTitles);
            items.extend((0..self.rows.len()).map(Item::Value));
            if self.rows.len() == MAX_VALUE_ROWS {
                items.push(Item::TooMany);
            }
        }
        items.extend([Item::Privacy, Item::Forget]);
        let used: HashSet<_> = self.rows.iter().map(|row| &row.slot).collect();
        self.inputs.retain(|slot, _| used.contains(slot));
        if items.len() == self.items.len() {
            self.list.remeasure();
        } else {
            self.list.reset(items.len());
        }
        self.items = items;
        self.needs_load = true;
        cx.notify();
    }

    fn load_values(&mut self, cx: &mut Context<Self>) {
        let Some(document) = self.document.as_ref().filter(|_| self.needs_load) else {
            return;
        };
        self.needs_load = false;
        let vault = document.read(cx).vault().clone();
        let slots = self.rows.iter().map(|row| row.slot.clone()).collect();
        vault.update(cx, |vault, cx| vault.load(slots, cx));
    }

    fn stored_value(&self, slot: &CredentialSlot, cx: &App) -> String {
        let vault = self.document.as_ref().map(|document| document.read(cx).vault());
        let secret = vault.and_then(|vault| vault.read(cx).get(slot));
        secret.map(|secret| secret.expose().to_owned()).unwrap_or_default()
    }

    fn show_stored_values(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (slot, input) in &self.inputs {
            let value = self.stored_value(slot, cx);
            if input.state.read(cx).value() != value.as_str() {
                input.state.update(cx, |state, cx| state.set_value(value, window, cx));
            }
        }
        cx.notify();
    }

    fn input(&mut self, slot: &CredentialSlot, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(input) = self.inputs.get(slot) {
            return input.state.clone();
        }
        let state = password_state(self.stored_value(slot, cx), "not set", window, cx);
        let typed_into = slot.clone();
        let subscription = cx.subscribe(&state, move |panel, state, event, cx| {
            if matches!(event, InputEvent::Change) {
                let value = state.read(cx).value();
                panel.keep(&typed_into, &value, cx);
            }
        });
        let input = SecretInput {
            state: state.clone(),
            _subscription: subscription,
        };
        self.inputs.insert(slot.clone(), input);
        state
    }

    fn keep(&self, slot: &CredentialSlot, value: &str, cx: &mut Context<Self>) {
        let Some(document) = &self.document else { return };
        if self.stored_value(slot, cx) == value {
            return;
        }
        let vault = document.read(cx).vault().clone();
        vault.update(cx, |vault, cx| vault.set(slot.clone(), value.to_owned(), cx));
    }

    fn show(&mut self, open: Open, cx: &mut Context<Self>) {
        self.dismissal = match &open {
            Open::Scheme(dialog) => Some(cx.subscribe(dialog, |panel, _, _: &DismissEvent, cx| panel.close(cx))),
            Open::Forget(dialog) => Some(cx.subscribe(dialog, |panel, _, _: &DismissEvent, cx| panel.close(cx))),
            Open::Remove(_) => None,
        };
        self.open = Some(open);
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.open = None;
        cx.notify();
    }

    fn open_scheme(&mut self, before: Option<SchemeForm>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(document) = self.document.clone() {
            let dialog = cx.new(|cx| SchemeDialog::new(document, before, window, cx));
            self.show(Open::Scheme(dialog), cx);
        }
    }

    fn open_forget(&mut self, cx: &mut Context<Self>) {
        if let Some(document) = self.document.clone() {
            let dialog = cx.new(|cx| ForgetDialog::new(document, cx));
            self.show(Open::Forget(dialog), cx);
        }
    }

    fn remove(&mut self, name: String, cx: &mut Context<Self>) {
        if let Some(document) = &self.document {
            document.update(cx, |document, cx| {
                document.edit(move |spec| remove_scheme(spec, &name), cx);
            });
        }
        self.close(cx);
    }

    fn remove_dialog(&self, name: &str, cx: &mut Context<Self>) -> AnyElement {
        let text = match self.endpoint_counts.get(name).copied().unwrap_or_default() {
            0 => format!("{name} is removed from the spec. You can undo this."),
            count => format!(
                "{name} is removed from the spec. {} still ask for it and will be listed in Problems. You can undo this.",
                endpoints(count)
            ),
        };
        let removed = name.to_owned();
        Dialog::new("remove-scheme", "Remove scheme?")
            .width(460.)
            .on_close(cx.listener(|panel, _, _, cx| panel.close(cx)))
            .child(div().p(px(16.)).child(code(text).wrap()))
            .footer(spacer())
            .footer(Button::new("keep", "Cancel").on_click(cx.listener(|panel, _, _, cx| panel.close(cx))))
            .footer(
                Button::new("remove", "Remove")
                    .danger()
                    .on_click(cx.listener(move |panel, _, _, cx| panel.remove(removed.clone(), cx))),
            )
            .into_any_element()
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
            Item::NoSchemes => message("This spec has no security schemes yet.", cx),
            Item::Scheme(at) => {
                let scheme = document.read(cx).outline().security_schemes.get(at).cloned();
                scheme.map_or_else(|| div().into_any_element(), |scheme| self.scheme(at, &scheme, cx))
            }
            Item::ValuesTitle => div()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(42.))
                .px(px(12.))
                .line_below(cx)
                .child(subheading("Your values"))
                .child(Chip::local_only())
                .into_any_element(),
            Item::ColumnTitles => TableHeader::new(self.columns.clone()).into_any_element(),
            Item::NoValues => message("Add a server and a security scheme to keep values for them.", cx),
            Item::Value(at) => self.value(at, window, cx),
            Item::TooMany => message("Only the first 500 values are shown here.", cx),
            Item::Privacy => self.privacy(&document, cx),
            Item::Forget => div()
                .flex()
                .justify_end()
                .px(px(12.))
                .pb(px(12.))
                .child(
                    Button::new("forget-local-data", "Forget local data")
                        .icon(Icon::Trash)
                        .on_click(cx.listener(|panel, _, _, cx| panel.open_forget(cx))),
                )
                .into_any_element(),
        }
    }

    fn scheme(&self, at: usize, scheme: &SecurityScheme, cx: &mut Context<Self>) -> AnyElement {
        let count = self.endpoint_counts.get(&scheme.name).copied().unwrap_or_default();
        let form = SchemeForm::of(scheme);
        let is_editable = form.is_some();
        let name = scheme.name.clone();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(46.))
            .px(px(12.))
            .line_below(cx)
            .child(icon(Icon::Lock))
            .child(div().min_w_0().child(subheading(scheme.name.clone()).truncate()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(note(kind_title(&scheme.kind)).truncate().color(cx.colors().muted)),
            )
            .child(note(endpoints(count)).color(cx.colors().muted))
            .child(
                IconButton::new(("edit-scheme", at), Icon::Pencil, "Edit scheme")
                    .disabled(!is_editable)
                    .on_click(cx.listener(move |panel, _, window, cx| panel.open_scheme(form.clone(), window, cx))),
            )
            .child(
                IconButton::new(("remove-scheme", at), Icon::Trash, "Remove scheme")
                    .on_click(cx.listener(move |panel, _, _, cx| panel.show(Open::Remove(name.clone()), cx))),
            )
            .into_any_element()
    }

    fn value(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.rows.get(at) else {
            return div().into_any_element();
        };
        let (slot, label) = (row.slot.clone(), row.accessible_label());
        let (scheme, server) = (row.scheme_title(), row.server.clone());
        let state = self.input(&slot, window, cx);
        TableRow::new(("value", at), self.columns.clone())
            .cell(code(scheme).truncate())
            .cell(code(server).truncate())
            .cell(
                div()
                    .w_full()
                    .ml(px(-10.))
                    .child(TextField::new(&state).accessible_label(label).password().bare()),
            )
            .into_any_element()
    }

    fn privacy(&self, document: &Entity<OpenDocument>, cx: &mut Context<Self>) -> AnyElement {
        let document = document.read(cx);
        let file = document.file_name();
        let text = format!(
            "These values stay on this device. They are never written to {file}, even when you save an example."
        );
        let warning = (!document.vault().read(cx).keeps_secrets()).then(|| {
            let reason = if document.path().is_none() {
                "This spec has no file yet, so values are forgotten when you close API Kitten. Save the spec to keep them."
            } else {
                "No system keychain is in use, so values are forgotten when you close API Kitten."
            };
            Notice::new(Icon::Warn, reason)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(12.))
            .child(Notice::local_only(text))
            .children(warning)
            .into_any_element()
    }
}

fn message(text: &'static str, cx: &App) -> AnyElement {
    div()
        .p(px(12.))
        .line_below(cx)
        .child(code(text).wrap().color(cx.colors().muted))
        .into_any_element()
}

fn endpoint_counts(document: &OpenDocument) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for operation in &document.outline().operations {
        let names: HashSet<_> = operation
            .security
            .iter()
            .flatten()
            .map(|requirement| &requirement.scheme)
            .collect();
        for name in names {
            *counts.entry(name.clone()).or_default() += 1;
        }
    }
    counts
}

fn endpoints(count: usize) -> String {
    match count {
        1 => "1 endpoint".to_owned(),
        count => format!("{count} endpoints"),
    }
}

pub fn kind_title(kind: &SecurityKind) -> SharedString {
    match kind {
        SecurityKind::ApiKey { location, .. } => match location {
            ParameterLocation::Header => "API key in header".into(),
            ParameterLocation::Query => "API key in query".into(),
            ParameterLocation::Cookie => "API key in cookie".into(),
            ParameterLocation::Path => "API key in path".into(),
        },
        SecurityKind::Basic => "HTTP basic".into(),
        SecurityKind::Bearer { .. } => "HTTP bearer".into(),
        SecurityKind::OAuth2 => "OAuth 2".into(),
        SecurityKind::OpenIdConnect { .. } => "OpenID Connect".into(),
        SecurityKind::Other(other) => format!("Not supported: {other}").into(),
    }
}

impl EventEmitter<PanelEvent> for AuthPanel {}

impl Focusable for AuthPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for AuthPanel {
    fn panel_name(&self) -> &'static str {
        "auth"
    }
}

impl PanelFace for AuthPanel {
    fn title(&self, _: &App) -> SharedString {
        "Auth".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Lock))
    }
}

impl Render for AuthPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = div().track_focus(&self.focus).flex().flex_col().size_full();
        if self.document.is_none() {
            return panel.child(
                EmptyState::new(Mascot::Idle, "No spec open").message("Open an OpenAPI file to set up its auth."),
            );
        }
        self.load_values(cx);
        let add = Button::new("add-scheme", "Add scheme")
            .icon(Icon::Plus)
            .on_click(cx.listener(|panel, _, window, cx| panel.open_scheme(None, window, cx)));
        let items = list(self.list.clone(), cx.processor(Self::item)).size_full();
        let dialog = match &self.open {
            Some(Open::Scheme(dialog)) => Some(dialog.clone().into_any_element()),
            Some(Open::Forget(dialog)) => Some(dialog.clone().into_any_element()),
            Some(Open::Remove(name)) => Some(self.remove_dialog(&name.clone(), cx)),
            None => None,
        };
        panel
            .child(header("Security schemes", Chip::in_spec(), add, cx))
            .child(div().flex_1().min_h_0().child(items))
            .children(dialog)
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/servers/auth_panel.rs"]
mod tests;
