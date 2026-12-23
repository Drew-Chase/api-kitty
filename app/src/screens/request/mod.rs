mod address;
mod auth;
mod body;
mod body_check;
mod body_editor;
mod curl;
mod events;
mod fields;
mod files;
mod form_body;
mod headers;
mod parameters;
mod rows;
mod summary;

use std::collections::HashMap;

use gpui_kit::{
    App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Task, WeakEntity, Window,
    base::dock::{Panel, PanelEvent, TabGroup},
    component::input::InputState,
    div, px,
};
use kitten_spec::Operation;
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    prelude::*,
    text_field::text_state,
};

use crate::request::{BodyDraft, CredentialSlot, RequestDraft};
use crate::state::{OpenDocument, OperationKey, RequestSession};

use body_check::BodyCheck;
use body_editor::BodyEditor;
use fields::{FieldId, FieldSet};

const ROWS_AT_ONCE: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RequestTab {
    Params,
    Headers,
    Body,
    Auth,
}

impl RequestTab {
    const ALL: [Self; 4] = [Self::Params, Self::Headers, Self::Body, Self::Auth];

    fn title(self) -> &'static str {
        match self {
            Self::Params => "Params",
            Self::Headers => "Headers",
            Self::Body => "Body",
            Self::Auth => "Auth",
        }
    }

    fn best_for(operation: &Operation) -> Self {
        if operation.request_body.is_some() {
            Self::Body
        } else {
            Self::Params
        }
    }
}

pub struct RequestPanel {
    document: Entity<OpenDocument>,
    session: Entity<RequestSession>,
    focus: FocusHandle,
    group: Option<WeakEntity<TabGroup>>,
    tab: Option<RequestTab>,
    address: Entity<InputState>,
    fields: FieldSet<FieldId>,
    credentials: FieldSet<CredentialSlot>,
    editor: Option<BodyEditor>,
    other_bodies: HashMap<String, BodyDraft>,
    check: BodyCheck,
    checking: Option<Task<()>>,
    row_limit: usize,
    _subscriptions: Vec<Subscription>,
}

impl RequestPanel {
    pub fn new(document: Entity<OpenDocument>, key: OperationKey, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = document.update(cx, |document, cx| document.session(&key, cx));
        let focus = cx.focus_handle();
        let subscriptions = Self::subscribe(&document, &session, &focus, window, cx);
        let mut panel = Self {
            address: text_state(key.path.clone(), "", window, cx),
            document,
            session,
            focus,
            group: None,
            tab: None,
            fields: FieldSet::default(),
            credentials: FieldSet::default(),
            editor: None,
            other_bodies: HashMap::new(),
            check: BodyCheck::default(),
            checking: None,
            row_limit: ROWS_AT_ONCE,
            _subscriptions: subscriptions,
        };
        panel.sync(window, cx);
        panel.check_body_now(cx);
        panel
    }

    fn key<'a>(&self, cx: &'a App) -> &'a OperationKey {
        self.session.read(cx).key()
    }

    fn operation<'a>(&self, cx: &'a App) -> Option<&'a Operation> {
        let key = self.key(cx);
        self.document.read(cx).outline().operation(key)
    }

    fn draft<'a>(&self, cx: &'a App) -> Option<&'a RequestDraft> {
        self.session.read(cx).draft()
    }

    fn tab(&self, cx: &App) -> RequestTab {
        let best = || self.operation(cx).map(RequestTab::best_for);
        self.tab.or_else(best).unwrap_or(RequestTab::Params)
    }

    fn edit(&self, change: impl FnOnce(&mut RequestDraft), cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| session.edit_draft(change, cx));
    }

    fn show_tab(&mut self, tab: RequestTab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = Some(tab);
        self.row_limit = ROWS_AT_ONCE;
        self.sync(window, cx);
        self.load_credentials(cx);
        self.check_body_now(cx);
        cx.notify();
    }

    fn tabs(&self, operation: &Operation, draft: &RequestDraft, cx: &Context<Self>) -> impl IntoElement + use<> {
        let selected = self.tab(cx);
        let index = RequestTab::ALL.iter().position(|tab| *tab == selected);
        let tabs = RequestTab::ALL.into_iter().map(|tab| {
            let count = match tab {
                RequestTab::Params => parameters::sent_count(draft),
                RequestTab::Headers => self.sent_header_count(operation, draft, cx),
                RequestTab::Body | RequestTab::Auth => 0,
            };
            Tab::new(tab.title()).count(count)
        });
        let bar = tabs.fold(Tabs::new("request-tabs", index.unwrap_or_default()), Tabs::tab);
        let bar = bar.on_select(cx.listener(|panel, index: &usize, window, cx| {
            if let Some(tab) = RequestTab::ALL.get(*index) {
                panel.show_tab(*tab, window, cx);
            }
        }));
        div()
            .relative()
            .flex_none()
            .child(bar)
            .child(div().absolute().top_0().right(px(8.)).child(self.more_menu(cx)))
    }

    fn more_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let copy = cx.listener(|panel, _: &(), _, cx| panel.copy_as_curl(cx));
        let reset = cx.listener(|panel, _: &(), _, cx| panel.reset(cx));
        MenuButton::icon("request-more", Icon::More, "More request actions").menu(
            Menu::new()
                .item(MenuItem::new("Copy as cURL").icon(Icon::Copy).on_select(copy))
                .item(
                    MenuItem::new("Reset to the spec's values")
                        .icon(Icon::Reset)
                        .on_select(reset),
                ),
        )
    }

    fn content(&self, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let Some(operation) = self.operation(cx) else {
            return self.gone(cx).into_any_element();
        };
        let Some(draft) = self.draft(cx) else {
            return EmptyState::plain()
                .message("Filling in the request from the spec")
                .into_any_element();
        };
        let page = match self.tab(cx) {
            RequestTab::Params => self.parameters_tab(operation, draft, cx),
            RequestTab::Headers => self.headers_tab(operation, draft, cx),
            RequestTab::Body => self.body_tab(operation, draft, cx),
            RequestTab::Auth => self.auth_tab(operation, draft, cx),
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(self.tabs(operation, draft, cx))
            .child(div().flex_1().min_h_0().child(page))
            .children(self.missing_values(operation, draft, cx))
            .into_any_element()
    }

    fn gone(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let key = self.key(cx);
        let file = self.document.read(cx).display_name();
        let message = format!("{key} is no longer in {file}. Your values are kept, and come back when it does.");
        let can_undo = self.document.read(cx).spec().can_undo();
        let state = EmptyState::new(Mascot::Client, "This endpoint is gone").message(message);
        if !can_undo {
            return state;
        }
        let undo = cx.listener(|panel, _: &ClickEvent, _, cx| {
            panel.document.update(cx, |document, cx| document.undo(cx));
        });
        state.action(
            Button::new("undo-spec", "Undo the last change")
                .icon(Icon::Reset)
                .on_click(undo),
        )
    }
}

impl EventEmitter<PanelEvent> for RequestPanel {}

impl Focusable for RequestPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for RequestPanel {
    fn panel_name(&self) -> &'static str {
        "request"
    }

    fn on_added_to(&mut self, group: WeakEntity<TabGroup>, _: &mut Window, _: &mut Context<Self>) {
        self.group = Some(group);
    }
}

impl PanelFace for RequestPanel {
    fn title(&self, cx: &App) -> SharedString {
        summary::title(self.operation(cx), &self.key(cx).path).into()
    }

    fn mark(&self, cx: &App) -> Option<PanelMark> {
        Some(PanelMark::Method(self.key(cx).method.to_string().into()))
    }

    fn is_dirty(&self, cx: &App) -> bool {
        self.document.read(cx).is_operation_changed(self.key(cx))
    }

    fn has_close_button(&self, _: &App) -> bool {
        true
    }
}

impl Render for RequestPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_send))
            .on_action(cx.listener(Self::on_cancel))
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .bg(cx.colors().panel)
            .text_color(cx.colors().text)
            .child(self.address_bar(cx))
            .child(div().flex_1().min_h_0().child(self.content(cx)))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/request/mod.rs"]
mod tests;
