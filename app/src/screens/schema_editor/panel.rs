mod rows;
mod view;

use std::collections::HashSet;
use std::sync::Arc;

use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollStrategy, SharedString, Subscription,
    UniformListScrollHandle, Window,
    base::dock::{Panel, PanelEvent},
};
use kitten_spec::Pointer;
use kitten_ui::dock::{PanelFace, PanelMark};
use kitten_ui::icon::Icon;
use serde_json::Value;

use super::details::{DetailsForm, FormEvent};
use super::dialogs::{LinkDialog, LinkEvent, NameDialog, NameEvent, Purpose};
use super::edit::{NewType, remove_property, schema_pointer, set_required};
use super::model::clip;
use super::model::tree::{PropertyRow, object_home, property_name, property_rows};
use super::model::usage::{Place, Usage};
use super::run::{notify_error, run_or_notify};
use super::usages::SchemaUsages;
use crate::state::{AppState, DocumentEvent, OpenDocument, Snapshot, View, WorkspaceEvent};

const FIRST_USAGES: usize = 20;
const MORE_USAGES: usize = 100;

pub struct SchemaPanel {
    state: AppState,
    document: Option<Entity<OpenDocument>>,
    snapshot: Option<Arc<Snapshot>>,
    schema: Option<String>,
    open: HashSet<Pointer>,
    selected: Option<Pointer>,
    next: Option<Option<Pointer>>,
    rows: Vec<PropertyRow>,
    form: Option<OpenForm>,
    dialog: Option<PanelDialog>,
    usages: Entity<SchemaUsages>,
    shown_usages: usize,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    document_events: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

struct OpenForm {
    view: Entity<DetailsForm>,
    _events: Subscription,
}

enum PanelDialog {
    Name {
        view: Entity<NameDialog>,
        _events: Subscription,
    },
    Link {
        view: Entity<LinkDialog>,
        _events: Subscription,
    },
}

impl SchemaPanel {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let usages = SchemaUsages::shared(&state, cx);
        let subscriptions = vec![
            cx.subscribe_in(&state.workspace, window, |panel, _, event, window, cx| {
                if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                    panel.follow_document(window, cx);
                }
            }),
            cx.observe(&usages, |_, _, cx| cx.notify()),
        ];
        let mut panel = Self {
            state,
            document: None,
            snapshot: None,
            schema: None,
            open: HashSet::new(),
            selected: None,
            next: None,
            rows: Vec::new(),
            form: None,
            dialog: None,
            usages,
            shown_usages: FIRST_USAGES,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            document_events: None,
            _subscriptions: subscriptions,
        };
        panel.follow_document(window, cx);
        panel
    }

    fn follow_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_form(cx);
        self.document = self.state.active_document(cx);
        self.document_events = self.document.as_ref().map(|document| {
            cx.subscribe_in(document, window, |panel, _, event, window, cx| match event {
                DocumentEvent::Changed(_) => panel.refresh(window, cx),
                DocumentEvent::SchemaSelected => {
                    panel.commit_form(cx);
                    panel.refresh(window, cx);
                }
                _ => {}
            })
        });
        self.schema = None;
        self.form = None;
        self.refresh(window, cx);
    }

    fn commit_form(&self, cx: &mut Context<Self>) {
        if let Some(form) = &self.form {
            form.view.update(cx, |form, cx| form.commit_all(cx));
        }
    }

    fn form_is_busy(&self, cx: &App) -> bool {
        self.form.as_ref().is_some_and(|form| form.view.read(cx).is_busy())
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.form_is_busy(cx) {
            return;
        }
        let document = self.document.as_ref().map(|document| document.read(cx));
        let selected = document.and_then(|document| document.selected_schema().map(str::to_owned));
        self.snapshot = document.map(|document| Arc::clone(document.snapshot()));
        if self.schema != selected {
            self.schema = selected;
            self.start_over();
        }
        if let Some(next) = self.next.take() {
            self.selected = next;
        }
        if self.selected.as_ref().is_some_and(|at| self.value(at).is_none()) {
            self.selected = None;
        }
        self.list_rows();
        self.show_form(window, cx);
        cx.notify();
    }

    fn start_over(&mut self) {
        self.open.clear();
        self.selected = None;
        self.next = None;
        self.dialog = None;
        self.shown_usages = FIRST_USAGES;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    fn root(&self) -> Option<Pointer> {
        self.schema.as_deref().map(schema_pointer)
    }

    fn value(&self, at: &Pointer) -> Option<&Value> {
        self.snapshot.as_ref()?.document.get(at)
    }

    fn list_rows(&mut self) {
        let root = self.root();
        let schema = root.as_ref().and_then(|root| self.value(root));
        self.rows = match (&root, schema) {
            (Some(root), Some(schema)) => property_rows(root, schema, &self.open),
            _ => Vec::new(),
        };
    }

    fn show_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let subject = self.selected.clone().or_else(|| self.root());
        let subject = subject.filter(|at| self.value(at).is_some());
        let (Some(subject), Some(snapshot), Some(document)) = (subject, self.snapshot.clone(), self.document.clone())
        else {
            self.form = None;
            return;
        };
        if let Some(form) = &self.form
            && *form.view.read(cx).subject() == subject
        {
            form.view.update(cx, |form, cx| form.refresh(snapshot, window, cx));
            return;
        }
        let view = cx.new(|cx| DetailsForm::new(document, snapshot, subject, window, cx));
        let events = cx.subscribe_in(&view, window, |panel, _, event, window, cx| {
            panel.on_form_event(event, window, cx);
        });
        self.form = Some(OpenForm { view, _events: events });
    }

    fn on_form_event(&mut self, event: &FormEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FormEvent::Settled => self.refresh(window, cx),
            FormEvent::Refused(problem) => self.on_refused(problem, cx),
            FormEvent::PropertyRenamed { from, to } => self.follow_rename(from, to),
            FormEvent::SchemaRenamed { from, to } => {
                self.follow_rename(&schema_pointer(from), &schema_pointer(to));
                if self.schema.as_ref() == Some(from) {
                    self.schema = Some(to.clone());
                }
                if let Some(document) = &self.document
                    && document.read(cx).selected_schema() == Some(from)
                {
                    let to = Some(to.clone());
                    document.update(cx, |document, cx| document.select_schema(to, cx));
                }
            }
            FormEvent::OpenSchema(name) => self.open_schema(name, cx),
            FormEvent::ChooseLink(subject) => self.choose_link(subject.clone(), window, cx),
            FormEvent::EditPart(part) => self.select(Some(part.clone()), window, cx),
        }
    }

    fn on_refused(&mut self, problem: &SharedString, cx: &mut Context<Self>) {
        self.next = None;
        let document = self.document.as_ref().map(|document| document.read(cx));
        let selected = document.and_then(OpenDocument::selected_schema);
        if selected != self.schema.as_deref() {
            notify_error(problem.clone(), cx);
        }
    }

    fn follow_rename(&mut self, from: &Pointer, to: &Pointer) {
        self.open = self.open.iter().map(|at| moved(at, from, to)).collect();
        self.selected = self.selected.as_ref().map(|at| moved(at, from, to));
        self.next = self.next.take().map(|next| next.map(|at| moved(&at, from, to)));
    }

    fn select(&mut self, target: Option<Pointer>, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_form(cx);
        self.next = Some(target);
        self.refresh(window, cx);
    }

    fn open_schema(&self, name: &str, cx: &mut Context<Self>) {
        if let Some(document) = &self.document {
            let name = Some(name.to_owned());
            document.update(cx, |document, cx| document.select_schema(name, cx));
        }
    }

    fn toggle_row(&mut self, at: &Pointer, cx: &mut Context<Self>) {
        if !self.open.remove(at) {
            self.open.insert(at.clone());
        }
        self.list_rows();
        cx.notify();
    }

    fn can_edit(&self) -> bool {
        let snapshot = self.snapshot.as_ref();
        snapshot.is_some_and(|snapshot| snapshot.document.syntax_error().is_none())
    }

    fn reveal(&self, at: Pointer, cx: &mut Context<Self>) {
        if let Some(document) = &self.document {
            document.update(cx, |document, cx| document.reveal(at, cx));
        }
    }

    fn require(&self, at: Pointer, on: bool, cx: &mut Context<Self>) {
        if let Some(document) = &self.document {
            run_or_notify(document, move |spec| set_required(spec, &at, on), cx);
        }
    }

    fn remove(&self, at: Pointer, cx: &mut Context<Self>) {
        if let Some(document) = self.document.as_ref().filter(|_| self.can_edit()) {
            run_or_notify(document, move |spec| remove_property(spec, &at), cx);
        }
    }

    fn rename(&mut self, at: Pointer, window: &mut Window, cx: &mut Context<Self>) {
        self.select(Some(at), window, cx);
        if let Some(form) = &self.form {
            let form = form.view.clone();
            cx.on_next_frame(window, move |_, window, cx| {
                form.update(cx, |form, cx| form.focus_name(window, cx));
            });
        }
    }

    fn home_of(&self, at: &Pointer) -> Option<Pointer> {
        object_home(at, self.value(at)?)
    }

    fn add_property(&mut self, object: Pointer, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone().filter(|_| self.can_edit()) else {
            return;
        };
        self.commit_form(cx);
        self.focus.focus(window, cx);
        let owner = owner_name(&object);
        let purpose = Purpose::AddProperty { object, owner };
        let view = cx.new(|cx| NameDialog::new(document, purpose, window, cx));
        let events = cx.subscribe_in(&view, window, |panel, _, event, window, cx| {
            panel.dialog = None;
            if let NameEvent::PropertyAdded(at) = event {
                panel.show_property(at, window, cx);
            }
            cx.notify();
        });
        self.dialog = Some(PanelDialog::Name { view, _events: events });
        cx.notify();
    }

    fn show_property(&mut self, at: &Pointer, window: &mut Window, cx: &mut Context<Self>) {
        let mut parent = at.parent();
        while let Some(place) = parent {
            if property_name(&place).is_some() {
                self.open.insert(place.clone());
            }
            parent = place.parent();
        }
        self.select(Some(at.clone()), window, cx);
        self.scroll_to_selected();
    }

    fn scroll_to_selected(&self) {
        let row = self
            .rows
            .iter()
            .position(|row| Some(&row.pointer) == self.selected.as_ref());
        if let Some(row) = row {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
    }

    fn choose_link(&mut self, subject: Pointer, window: &mut Window, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        let view = cx.new(|cx| LinkDialog::new(snapshot, window, cx));
        let events = cx.subscribe(&view, move |panel, _, event, cx| {
            panel.dialog = None;
            if let LinkEvent::Chosen(name) = event
                && let Some(form) = &panel.form
                && *form.view.read(cx).subject() == subject
            {
                let wanted = NewType::Link(name.clone());
                form.view.update(cx, |form, cx| form.choose_type(wanted, cx));
            }
            cx.notify();
        });
        self.dialog = Some(PanelDialog::Link { view, _events: events });
        cx.notify();
    }

    pub(super) fn show_more_usages(&mut self, cx: &mut Context<Self>) {
        self.shown_usages += MORE_USAGES;
        cx.notify();
    }

    pub(super) fn open_usage(&mut self, usage: &Usage, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else { return };
        match &usage.place {
            Place::Operation(key) => {
                let key = key.clone();
                document.update(cx, |document, cx| document.open_operation(key, cx));
                let workspace = self.state.workspace.clone();
                workspace.update(cx, |workspace, cx| workspace.show_view(View::Endpoints, cx));
            }
            Place::Schema(name) => self.open_schema(name, cx),
            Place::Elsewhere(_) => self.reveal(usage.pointer.clone(), cx),
        }
    }
}

fn moved(at: &Pointer, from: &Pointer, to: &Pointer) -> Pointer {
    if !at.starts_with(from) {
        return at.clone();
    }
    let inside = &at.segments()[from.segments().len()..];
    inside.iter().fold(to.clone(), |at, segment| at.child(segment))
}

fn owner_name(object: &Pointer) -> String {
    let mut place = Some(object.clone());
    while let Some(at) = place {
        if let Some(name) = property_name(&at) {
            return name.to_owned();
        }
        if let [_, _, name] = at.segments() {
            return name.clone();
        }
        place = at.parent();
    }
    String::new()
}

impl EventEmitter<PanelEvent> for SchemaPanel {}

impl Focusable for SchemaPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for SchemaPanel {
    fn panel_name(&self) -> &'static str {
        "schema"
    }
}

impl PanelFace for SchemaPanel {
    fn title(&self, _: &App) -> SharedString {
        self.schema
            .as_deref()
            .map_or_else(|| "Schema".into(), |name| clip(name).into())
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Braces))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/schema_editor/panel.rs"]
mod tests;
