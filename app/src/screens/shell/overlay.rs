use gpui_kit::{
    AnyView, AppContext, Context, DismissEvent, Entity, EntityId, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement, Render, Styled, Subscription, Window, div,
};

use super::Shell;
use crate::screens::dialogs::{
    NameSpecDialog, NewEndpointDialog, NewSpecDialog, SaveConflictDialog, UnsavedChangesDialog,
};
use crate::screens::import::ImportDialog;
use crate::screens::palette::{Palette, PaletteEvent};
use crate::screens::releases::ReleasesDialog;
use crate::screens::settings::SettingsDialog;
use crate::state::OpenDocument;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKind {
    Palette,
    Settings,
    Releases,
    NewSpec,
    Import,
    NameSpec,
    NewEndpoint,
    UnsavedChanges,
    SaveConflict,
}

pub struct Overlay {
    kind: OverlayKind,
    view: AnyView,
    documents: Vec<EntityId>,
    focus_before: Option<FocusHandle>,
    _closed: Subscription,
}

impl OverlayKind {
    fn is_question(self) -> bool {
        matches!(self, Self::UnsavedChanges | Self::SaveConflict)
    }
}

impl Shell {
    pub(super) fn open_overlay(&self) -> Option<OverlayKind> {
        self.overlay.as_ref().map(|overlay| overlay.kind)
    }

    pub(super) fn accepts_commands(&self) -> bool {
        matches!(self.open_overlay(), None | Some(OverlayKind::Palette))
    }

    pub(super) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_overlay() == Some(OverlayKind::Palette) {
            self.close_overlay(window, cx);
            return;
        }
        if self.overlay.is_some() {
            return;
        }
        let focused = window.focused(cx);
        let palette = cx.new(|cx| Palette::new(self.state.clone(), window, cx));
        let closed = cx.subscribe_in(&palette, window, |shell, _, _: &PaletteEvent, window, cx| {
            shell.close_overlay(window, cx);
        });
        self.show_overlay(
            Overlay {
                kind: OverlayKind::Palette,
                view: palette.into(),
                documents: Vec::new(),
                focus_before: focused,
                _closed: closed,
            },
            cx,
        );
    }

    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.accepts_commands() {
            let state = self.state.clone();
            self.open_dialog(OverlayKind::Settings, Vec::new(), window, cx, |window, cx| {
                SettingsDialog::new(state, window, cx)
            });
        }
    }

    pub(super) fn open_releases(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.accepts_commands() {
            let state = self.state.clone();
            self.open_dialog(OverlayKind::Releases, Vec::new(), window, cx, |window, cx| {
                ReleasesDialog::new(state, window, cx)
            });
        }
    }

    pub(super) fn open_new_spec(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.accepts_commands() {
            let state = self.state.clone();
            self.open_dialog(OverlayKind::NewSpec, Vec::new(), window, cx, |window, cx| {
                NewSpecDialog::new(state, window, cx)
            });
        }
    }

    pub(super) fn open_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.accepts_commands() {
            let state = self.state.clone();
            self.open_dialog(OverlayKind::Import, Vec::new(), window, cx, |window, cx| {
                ImportDialog::new(&state, window, cx)
            });
        }
    }

    pub(super) fn open_name_spec(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.state.active_document(cx) else {
            return;
        };
        if self.accepts_commands() {
            let documents = vec![document.entity_id()];
            self.open_dialog(OverlayKind::NameSpec, documents, window, cx, |window, cx| {
                NameSpecDialog::new(document, window, cx)
            });
        }
    }

    pub(super) fn open_new_endpoint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document) = self.state.active_document(cx) else {
            return;
        };
        if self.accepts_commands() {
            let state = self.state.clone();
            let documents = vec![document.entity_id()];
            self.open_dialog(OverlayKind::NewEndpoint, documents, window, cx, |window, cx| {
                NewEndpointDialog::new(state, window, cx)
            });
        }
    }

    pub(super) fn ask_before_closing(
        &mut self,
        document: Entity<OpenDocument>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.clone();
        let documents = vec![document.entity_id()];
        self.open_dialog(OverlayKind::UnsavedChanges, documents, window, cx, |window, cx| {
            UnsavedChangesDialog::new(state, vec![document], window, cx)
        });
    }

    pub(super) fn ask_before_quitting(
        &mut self,
        unsaved: Vec<Entity<OpenDocument>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.clone();
        let documents = unsaved.iter().map(Entity::entity_id).collect();
        self.open_dialog(OverlayKind::UnsavedChanges, documents, window, cx, |window, cx| {
            UnsavedChangesDialog::before_quitting(state, unsaved, window, cx)
        });
    }

    pub(super) fn ask_about_conflict(
        &mut self,
        document: Entity<OpenDocument>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.clone();
        let documents = vec![document.entity_id()];
        self.open_dialog(OverlayKind::SaveConflict, documents, window, cx, |window, cx| {
            SaveConflictDialog::new(state, document, window, cx)
        });
    }

    fn open_dialog<D: Render + EventEmitter<DismissEvent>>(
        &mut self,
        kind: OverlayKind,
        documents: Vec<EntityId>,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(&mut Window, &mut Context<D>) -> D,
    ) {
        let focused = window.focused(cx);
        let dialog = cx.new(|cx| build(window, cx));
        let closed = cx.subscribe_in(&dialog, window, |shell, _, _: &DismissEvent, window, cx| {
            shell.close_overlay(window, cx);
        });
        self.show_overlay(
            Overlay {
                kind,
                view: dialog.into(),
                documents,
                focus_before: focused,
                _closed: closed,
            },
            cx,
        );
    }

    fn show_overlay(&mut self, mut overlay: Overlay, cx: &mut Context<Self>) {
        if let Some(replaced) = self.overlay.take() {
            overlay.focus_before = replaced.focus_before;
        }
        let is_question = overlay.kind.is_question();
        self.status
            .update(cx, |status, cx| status.show_question(is_question, cx));
        self.overlay = Some(overlay);
        cx.notify();
    }

    fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(overlay) = self.overlay.take() else { return };
        self.focus_to_return = overlay.focus_before;
        self.return_focus(window, cx);
        self.status.update(cx, |status, cx| status.show_question(false, cx));
        cx.notify();
    }

    pub(super) fn return_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.focus_handle(cx);
        let before = self.focus_to_return.clone();
        let target = before.filter(|before| own.contains(before, window)).unwrap_or(own);
        target.focus(window, cx);
    }

    pub(super) fn document_closed(&mut self, closed: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let concerns_it = |overlay: &Overlay| overlay.documents.contains(&closed);
        if self.overlay.as_ref().is_some_and(concerns_it) {
            self.close_overlay(window, cx);
        }
    }

    pub(super) fn overlay_layer(&self) -> Option<impl IntoElement + use<>> {
        let view = self.overlay.as_ref()?.view.clone();
        Some(div().absolute().top_0().left_0().size_0().child(view))
    }
}
