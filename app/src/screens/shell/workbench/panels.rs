use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    App, AppContext, Context, Entity, SharedString, Subscription, Window,
    base::dock::{DockArea, PanelId, PanelView},
};
use kitten_ui::dock::{PanelFace, PanelMark};

use super::no_request::NoRequestPanel;
use super::{PanelKind, Workbench};
use crate::screens::docs::DocsPanel;
use crate::screens::endpoint_editor::{EndpointEditorPanel, SpecPreviewPanel};
use crate::screens::explorer::ExplorerPanel;
use crate::screens::history::HistoryPanel;
use crate::screens::problems::ProblemsPanel;
use crate::screens::request::RequestPanel;
use crate::screens::response::ResponsePanel;
use crate::screens::schema_editor::{ExamplePanel, SchemaListPanel, SchemaPanel};
use crate::screens::servers::{AuthPanel, ServersPanel};
use crate::screens::source_view::{FormPanel, SourcePanel};
use crate::state::{OpenDocument, OperationKey};

type Remove = Rc<dyn Fn(&mut DockArea, &mut Window, &mut Context<DockArea>)>;
type Title = Rc<dyn Fn(&App) -> SharedString>;

#[derive(Clone)]
pub struct PanelHandle {
    pub view: Arc<dyn PanelView>,
    pub id: PanelId,
    remove: Remove,
    title: Title,
    _events: Rc<[Subscription; 2]>,
}

impl PanelHandle {
    pub fn remove_from(&self, area: &mut DockArea, window: &mut Window, cx: &mut Context<DockArea>) {
        (self.remove)(area, window, cx);
    }

    pub fn title(&self, cx: &App) -> SharedString {
        (self.title)(cx)
    }
}

#[derive(PartialEq)]
struct Face {
    title: SharedString,
    mark: Option<PanelMark>,
    is_dirty: bool,
    has_close_button: bool,
}

impl Face {
    fn of<P: PanelFace>(panel: &Entity<P>, cx: &App) -> Self {
        let panel = panel.read(cx);
        Self {
            title: panel.title(cx),
            mark: panel.mark(cx),
            is_dirty: panel.is_dirty(cx),
            has_close_button: panel.has_close_button(cx),
        }
    }
}

impl Workbench {
    pub(super) fn panel(&mut self, kind: PanelKind, window: &mut Window, cx: &mut Context<Self>) -> PanelHandle {
        if let Some(panel) = self.panels.get(&kind) {
            return panel.clone();
        }
        let panel = self.create_panel(kind, window, cx);
        self.panels.insert(kind, panel.clone());
        panel
    }

    fn create_panel(&self, kind: PanelKind, window: &mut Window, cx: &mut Context<Self>) -> PanelHandle {
        let state = self.state.clone();
        match kind {
            PanelKind::Explorer => adopt(cx.new(|cx| ExplorerPanel::new(state, window, cx)), window, cx),
            PanelKind::Requests => adopt(cx.new(NoRequestPanel::new), window, cx),
            PanelKind::Response => adopt(cx.new(|cx| ResponsePanel::new(state, window, cx)), window, cx),
            PanelKind::Docs => adopt(cx.new(|cx| DocsPanel::new(state, window, cx)), window, cx),
            PanelKind::History => adopt(cx.new(|cx| HistoryPanel::new(state, window, cx)), window, cx),
            PanelKind::Problems => adopt(cx.new(|cx| ProblemsPanel::new(state, window, cx)), window, cx),
            PanelKind::EndpointEditor => adopt(cx.new(|cx| EndpointEditorPanel::new(state, window, cx)), window, cx),
            PanelKind::SpecPreview => adopt(cx.new(|cx| SpecPreviewPanel::new(state, window, cx)), window, cx),
            PanelKind::Schemas => adopt(cx.new(|cx| SchemaListPanel::new(state, window, cx)), window, cx),
            PanelKind::Schema => adopt(cx.new(|cx| SchemaPanel::new(state, window, cx)), window, cx),
            PanelKind::Example => adopt(cx.new(|cx| ExamplePanel::new(state, window, cx)), window, cx),
            PanelKind::Source => adopt(cx.new(|cx| SourcePanel::new(state, window, cx)), window, cx),
            PanelKind::Form => adopt(cx.new(|cx| FormPanel::new(state, window, cx)), window, cx),
            PanelKind::Servers => adopt(cx.new(|cx| ServersPanel::new(state, window, cx)), window, cx),
            PanelKind::Auth => adopt(cx.new(|cx| AuthPanel::new(state, window, cx)), window, cx),
        }
    }
}

pub fn request_panel(
    document: &Entity<OpenDocument>,
    key: &OperationKey,
    window: &mut Window,
    cx: &mut Context<Workbench>,
) -> PanelHandle {
    let panel = cx.new(|cx| RequestPanel::new(document.clone(), key.clone(), window, cx));
    adopt(panel, window, cx)
}

fn adopt<P: PanelFace>(panel: Entity<P>, window: &mut Window, cx: &mut Context<Workbench>) -> PanelHandle {
    let id = PanelId::from(panel.entity_id());
    let mut drawn = Face::of(&panel, cx);
    let changes = cx.observe(&panel, move |workbench, panel, cx| {
        let face = Face::of(&panel, cx);
        if drawn != face {
            drawn = face;
            workbench.redraw_tabs(cx);
        }
    });
    let focus = panel.read(cx).focus_handle(cx);
    let focused = cx.on_focus_in(&focus, window, move |workbench, _, cx| workbench.panel_focused(id, cx));
    let (removed, titled) = (panel.clone(), panel.clone());
    PanelHandle {
        view: Arc::new(panel),
        id,
        remove: Rc::new(move |area, window, cx| area.remove_panel(removed.clone(), window, cx)),
        title: Rc::new(move |cx| titled.read(cx).title(cx)),
        _events: Rc::new([changes, focused]),
    }
}
