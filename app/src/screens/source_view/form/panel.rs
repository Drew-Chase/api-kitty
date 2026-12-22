use gpui_kit::{
    Action, AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled, Subscription, Window,
    base::dock::{Panel, PanelEvent},
    div, px,
};
use kitten_spec::Pointer;
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    prelude::*,
    scroll,
};

use super::entries::{Entry, Group, Tag};
use super::field::FieldEditor;
use super::model::{Form, build};
use crate::commands::{CloseSpec, Quit, SaveSpec, SaveSpecAs, SendRequest};
use crate::screens::source_view::memory::{MemoryEvent, SourceMemory};
use crate::screens::source_view::subject::subject_of;
use crate::state::{AppState, DocumentEvent, OpenDocument, WorkspaceEvent};

pub struct FormPanel {
    state: AppState,
    memory: Entity<SourceMemory>,
    focus: FocusHandle,
    document: Option<Entity<OpenDocument>>,
    form: Option<Form>,
    fields: Vec<Entity<FieldEditor>>,
    is_broken: bool,
    document_events: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl FormPanel {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let memory = SourceMemory::shared(&state, cx);
        let subscriptions = vec![
            cx.subscribe_in(&state.workspace, window, |panel, _, event, window, cx| {
                if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                    panel.follow_active_document(window, cx);
                }
            }),
            cx.subscribe_in(&memory, window, |panel, _, event, window, cx| {
                let active = panel.document.as_ref().map(Entity::entity_id);
                if matches!(event, MemoryEvent::CursorMoved(id) if Some(*id) == active) {
                    panel.rebuild(window, cx);
                }
            }),
        ];
        let mut panel = Self {
            state,
            memory,
            focus: cx.focus_handle(),
            document: None,
            form: None,
            fields: Vec::new(),
            is_broken: false,
            document_events: None,
            _subscriptions: subscriptions,
        };
        panel.follow_active_document(window, cx);
        panel
    }

    fn follow_active_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_fields(cx);
        self.fields.clear();
        self.form = None;
        self.document = self.state.active_document(cx);
        self.document_events = self.document.as_ref().map(|document| {
            cx.subscribe_in(document, window, |panel, _, event, window, cx| {
                if matches!(event, DocumentEvent::Changed(_)) {
                    panel.rebuild(window, cx);
                }
            })
        });
        self.rebuild(window, cx);
    }

    fn rebuild(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else {
            cx.notify();
            return;
        };
        let cursor = self.memory.read(cx).cursor(document.entity_id());
        let spec = document.read(cx).spec();
        self.is_broken = spec.syntax_error().is_some();
        if !self.is_broken {
            let pointer = spec.pointer_at_line(cursor).unwrap_or_default();
            self.form = build(spec, &subject_of(spec.value(), &pointer));
            self.show_fields(&document, window, cx);
        }
        let is_broken = self.is_broken;
        for field in &self.fields {
            field.update(cx, |field, cx| field.set_disabled(is_broken, cx));
        }
        cx.notify();
    }

    fn show_fields(&mut self, document: &Entity<OpenDocument>, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.form.as_ref().map(|form| form.fields.clone()).unwrap_or_default();
        let mut old = std::mem::take(&mut self.fields);
        for spec in wanted {
            let same = old.iter().position(|field| {
                let known = field.read(cx).spec();
                known.pointer == spec.pointer && known.kind == spec.kind
            });
            let field = match same {
                Some(index) => {
                    let field = old.remove(index);
                    field.update(cx, |field, cx| field.show(spec, window, cx));
                    field
                }
                None => cx.new(|cx| FieldEditor::new(document.clone(), spec, window, cx)),
            };
            self.fields.push(field);
        }
        for dropped in old {
            dropped.update(cx, |field, cx| field.commit(cx));
        }
    }

    fn commit_fields(&mut self, cx: &mut Context<Self>) {
        for field in &self.fields {
            field.update(cx, |field, cx| field.commit(cx));
        }
    }

    fn commit_before<A: Action>(&mut self, _: &A, _: &mut Window, cx: &mut Context<Self>) {
        self.commit_fields(cx);
    }

    fn reveal(&self, target: Pointer, cx: &mut Context<Self>) {
        if let Some(document) = &self.document {
            document.update(cx, |document, cx| document.reveal(target, cx));
        }
    }

    fn header(&self, form: &Form, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let method = form.method.map(|method| MethodLabel::new(method.key()));
        let shared = form.is_shared.then(|| {
            note("Shared with other places. Edits change all of them.")
                .wrap()
                .color(cx.colors().muted)
        });
        column()
            .flex_none()
            .p(px(12.))
            .gap(px(4.))
            .line_below(cx)
            .child(
                line().children(method).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(code(form.title.clone()).bold().truncate()),
                ),
            )
            .children(shared)
    }

    fn tag(&self, id: (usize, usize, usize), tag: &Tag, cx: &mut Context<Self>) -> AnyElement {
        let (chip, target) = match tag {
            Tag::Schema { name, target } => (Chip::new(name.clone()).icon(Icon::Link), Some(target.clone())),
            Tag::Lock { name, target } => (Chip::new(name.clone()).icon(Icon::Lock), Some(target.clone())),
            Tag::Plain(text) => (Chip::new(text.clone()), None),
            Tag::Missing(name) => {
                let color = cx.colors().server;
                return line()
                    .flex_none()
                    .gap(px(6.))
                    .child(icon(Icon::Error).color(color))
                    .child(code(name.clone()).color(color))
                    .into_any_element();
            }
        };
        let Some(target) = target else {
            return chip.into_any_element();
        };
        let id: SharedString = format!("tag-{}-{}-{}", id.0, id.1, id.2).into();
        chip.on_click(id, cx.listener(move |panel, _, _, cx| panel.reveal(target.clone(), cx)))
            .into_any_element()
    }

    fn entry(&self, at: (usize, usize), entry: &Entry, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (muted, hover) = (cx.colors().muted, cx.colors().hover);
        let tags: Vec<AnyElement> = entry
            .tags
            .iter()
            .enumerate()
            .map(|(index, tag)| self.tag((at.0, at.1, index), tag, cx))
            .collect();
        let has_lead = entry.status.is_some() || entry.method.is_some() || !entry.text.is_empty();
        let text = has_lead.then(|| {
            let lead = line()
                .flex_1()
                .children(entry.status.as_ref().map(StatusLabel::new))
                .children(entry.method.map(|method| MethodLabel::new(method.key()).in_column()))
                .child(div().flex_1().min_w_0().child(code(entry.text.clone()).truncate()));
            let Some(target) = entry.target.clone() else {
                return lead.into_any_element();
            };
            let label = [entry.status.as_deref().unwrap_or_default(), &entry.text].join(" ");
            lead.id(("entry", at.0 * 1000 + at.1))
                .role(Role::Button)
                .aria_label(format!("Go to {}", label.trim()))
                .tab_index(0)
                .cursor_pointer()
                .focus_visible(|row| row.bg(hover))
                .on_click(cx.listener(move |panel, _, _, cx| panel.reveal(target.clone(), cx)))
                .into_any_element()
        });
        let detail = (!entry.detail.is_empty()).then(|| code(entry.detail.clone()).color(muted));
        line()
            .flex_wrap()
            .min_h(px(24.))
            .children(text)
            .children(entry.is_required.then(|| required_mark(cx)))
            .children(tags)
            .children(detail)
    }

    fn group(&self, index: usize, group: &Group, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows: Vec<_> = group
            .entries
            .iter()
            .enumerate()
            .map(|(row, entry)| self.entry((index, row), entry, cx))
            .collect();
        let hidden = (group.hidden > 0).then(|| note(format!("and {} more", group.hidden)).color(cx.colors().muted));
        section(group.title, cx).children(rows).children(hidden)
    }

    fn content(&self, form: &Form, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let notice = self.is_broken.then(|| {
            div()
                .p(px(8.))
                .child(Notice::new(Icon::Warn, "Fix the syntax error to use the form."))
        });
        let fields = (!self.fields.is_empty()).then(|| {
            column()
                .flex_none()
                .p(px(12.))
                .gap(px(12.))
                .line_below(cx)
                .children(self.fields.clone())
        });
        let header = self.header(form, cx);
        let groups: Vec<_> = form
            .groups
            .iter()
            .enumerate()
            .map(|(index, group)| self.group(index, group, cx))
            .collect();
        scroll::vertical("form").size_full().child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .children(notice)
                .child(header)
                .children(fields)
                .children(groups),
        )
    }

    fn empty(&self) -> EmptyState {
        let (title, message) = match (&self.document, self.is_broken) {
            (None, _) => ("No spec open", "Open a spec to edit it here."),
            (Some(_), true) => ("Syntax error", "Fix the syntax error to use the form."),
            (Some(_), false) => ("Nothing to edit", "Move the cursor in the source to something to edit."),
        };
        EmptyState::new(Mascot::Idle, title).message(message)
    }
}

impl EventEmitter<PanelEvent> for FormPanel {}

impl Focusable for FormPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for FormPanel {
    fn panel_name(&self) -> &'static str {
        "form"
    }
}

impl PanelFace for FormPanel {
    fn title(&self, _: &App) -> SharedString {
        "Form".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Pencil))
    }
}

impl Render for FormPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.form {
            Some(form) => self.content(form, cx).into_any_element(),
            None => self.empty().into_any_element(),
        };
        div()
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .capture_action(cx.listener(Self::commit_before::<SaveSpec>))
            .capture_action(cx.listener(Self::commit_before::<SaveSpecAs>))
            .capture_action(cx.listener(Self::commit_before::<CloseSpec>))
            .capture_action(cx.listener(Self::commit_before::<Quit>))
            .capture_action(cx.listener(Self::commit_before::<SendRequest>))
            .child(content)
    }
}

#[cfg(test)]
#[path = "../../../../tests/screens/source_view/form/panel.rs"]
mod tests;
