use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Window,
    base::dock::{DockLayout, Panel, PanelEvent},
    div, px,
};
use kitten_ui::{
    dock::{self, DockStage, PanelFace, PanelMark},
    prelude::*,
};

pub struct SamplePanel {
    title: SharedString,
    mark: Option<PanelMark>,
    is_request: bool,
    is_dirty: bool,
    focus: FocusHandle,
}

impl SamplePanel {
    fn tool(title: &'static str, icon: Icon, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            title: title.into(),
            mark: Some(PanelMark::Icon(icon)),
            is_request: false,
            is_dirty: false,
            focus: cx.focus_handle(),
        })
    }

    fn request(method: &'static str, path: &'static str, is_dirty: bool, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            title: path.into(),
            mark: Some(PanelMark::Method(method.into())),
            is_request: true,
            is_dirty,
            focus: cx.focus_handle(),
        })
    }
}

impl EventEmitter<PanelEvent> for SamplePanel {}

impl Focusable for SamplePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for SamplePanel {
    fn panel_name(&self) -> &'static str {
        "sample"
    }
}

impl PanelFace for SamplePanel {
    fn title(&self, _: &App) -> SharedString {
        self.title.clone()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        self.mark.clone()
    }

    fn is_dirty(&self, _: &App) -> bool {
        self.is_dirty
    }

    fn has_close_button(&self, _: &App) -> bool {
        self.is_request
    }
}

impl Render for SamplePanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(12.))
            .track_focus(&self.focus)
            .child(code(self.title.clone()))
    }
}

pub struct Docking {
    stage: Entity<DockStage>,
}

impl Docking {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let area = dock::dock_area("gallery", Some(1), dock::TabMenus::new(), window, cx);
        let layout = sample_layout(cx);
        area.update(cx, |area, cx| area.set_center(layout, window, cx));
        Self {
            stage: cx.new(|cx| DockStage::new(area, cx)),
        }
    }
}

fn sample_layout(cx: &mut App) -> DockLayout {
    let requests = DockLayout::tabs()
        .panel(SamplePanel::request("POST", "/orders", true, cx))
        .panel(SamplePanel::request("GET", "/cats", false, cx))
        .panel(SamplePanel::request("DELETE", "/orders/{orderId}", false, cx))
        .panel(SamplePanel::request("PATCH", "/menu/{itemId}", false, cx));
    let results = DockLayout::tabs()
        .panel(SamplePanel::tool("Response", Icon::Inbox, cx))
        .panel(SamplePanel::tool("Docs", Icon::File, cx));
    let history = DockLayout::tabs().panel(SamplePanel::tool("History", Icon::History, cx));
    let endpoints = DockLayout::tabs().panel(SamplePanel::tool("Endpoints", Icon::Link, cx));
    let center = DockLayout::v_split()
        .child(
            DockLayout::h_split()
                .child(requests, None)
                .child(results, Some(px(400.))),
            None,
        )
        .child(history, Some(px(180.)));
    DockLayout::h_split()
        .child(endpoints, Some(px(260.)))
        .child(center, None)
}

impl Render for Docking {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.stage.clone()
    }
}
