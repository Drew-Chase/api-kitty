use gpui_kit::{Action, App, Context, Entity, Keystroke, SharedString, component::kbd::Kbd};
use kitten_ui::{dock::WindowEdge, prelude::*};

use super::Shell;
use super::workbench::PanelKind;
use crate::commands::{
    self, CancelRequest, CloseSpec, Command, NewEndpoint, NewSpec, OpenPalette, OpenSettings, OpenSpec, Quit, Redo,
    ResetLayout, SaveSpec, SaveSpecAs, SendRequest, ToggleDocs, ToggleEndpoints, ToggleHistory, ToggleProblems,
    ToggleResponse, Undo,
};
use crate::state::{OpenDocument, View, Workspace};

const PROJECT_PAGE: &str = "https://github.com/drew-chase/api-kitty";

struct MenuContext {
    commands: Vec<Command>,
    has_document: bool,
}

impl MenuContext {
    fn item(&self, title: &'static str, action: impl Action, cx: &App) -> MenuItem {
        let shortcut = shortcut_of(&self.commands, &action, cx);
        let item =
            MenuItem::new(title).on_select(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx));
        match shortcut {
            Some(keys) => item.shortcut(keys),
            None => item,
        }
    }

    fn document_item(&self, title: &'static str, action: impl Action, cx: &App) -> MenuItem {
        self.item(title, action, cx).disabled(!self.has_document)
    }
}

pub fn shortcut_of(commands: &[Command], action: &dyn Action, cx: &App) -> Option<SharedString> {
    let command = commands.iter().find(|command| command.action.partial_eq(action))?;
    let written = command.keystroke()?;
    let keys = Keystroke::parse_with_os(&written, cx.platform_info().os).ok()?;
    Some(Kbd::format(&keys).into())
}

pub fn view_title(view: View) -> &'static str {
    match view {
        View::Send => "Send requests",
        View::Endpoints => "Edit endpoints",
        View::Schemas => "Edit schemas",
        View::Source => "Edit source",
        View::Servers => "Servers and auth",
    }
}

impl Shell {
    pub(super) fn menus(&self, cx: &mut Context<Self>) -> [(&'static str, Menu); 4] {
        let context = MenuContext {
            commands: commands::all(),
            has_document: self.state.active_document(cx).is_some(),
        };
        [
            ("File", self.file_menu(&context, cx)),
            ("Edit", edit_menu(&context, cx)),
            ("View", self.view_menu(&context, cx)),
            ("Help", self.help_menu()),
        ]
    }

    fn file_menu(&self, context: &MenuContext, cx: &App) -> Menu {
        let menu = Menu::new()
            .item(context.item("New spec", NewSpec, cx))
            .item(context.item("Open a spec", OpenSpec, cx))
            .separator();
        self.with_open_specs(menu, cx)
            .item(context.document_item("Save", SaveSpec, cx))
            .item(context.document_item("Save as", SaveSpecAs, cx))
            .item(context.document_item("Close spec", CloseSpec, cx))
            .separator()
            .item(context.item("Settings", OpenSettings, cx))
            .separator()
            .item(context.item("Quit", Quit, cx))
    }

    fn with_open_specs(&self, menu: Menu, cx: &App) -> Menu {
        let workspace = self.state.workspace.read(cx);
        let active = workspace.active_document();
        let items: Vec<_> = workspace
            .documents()
            .map(|document| self.open_spec(document, active == Some(document), cx))
            .collect();
        if items.is_empty() {
            return menu;
        }
        menu.heading("Open specs").items(items).separator()
    }

    fn open_spec(&self, document: &Entity<OpenDocument>, is_active: bool, cx: &App) -> MenuItem {
        let name = document.read(cx).file_name();
        let label = if document.read(cx).is_dirty() {
            format!("{name} (unsaved)")
        } else {
            name.to_string()
        };
        let (workspace, document) = (self.state.workspace.clone(), document.clone());
        MenuItem::new(label).checked(is_active).on_select(move |_, _, cx| {
            workspace.update(cx, |workspace, cx| workspace.activate(&document, cx));
        })
    }

    fn view_menu(&self, context: &MenuContext, cx: &App) -> Menu {
        let current = self.state.workspace.read(cx).view();
        let views = View::ALL.map(|view| {
            let workspace = self.state.workspace.clone();
            MenuItem::new(view_title(view))
                .checked(context.has_document && view == current)
                .disabled(!context.has_document)
                .on_select(move |_, _, cx| workspace.update(cx, |workspace, cx| workspace.show_view(view, cx)))
        });
        let menu = Menu::new().items(views).separator();
        let menu = menu.items(self.panel_items(context, cx)).separator();
        self.with_docking(menu, context, cx)
            .item(context.document_item("Reset panel layout", ResetLayout, cx))
    }

    fn panel_items(&self, context: &MenuContext, cx: &App) -> [MenuItem; 5] {
        let workbench = self.workbench.read(cx);
        let items = [
            (
                context.document_item("Endpoints", ToggleEndpoints, cx),
                PanelKind::Explorer,
            ),
            (
                context.document_item("Response", ToggleResponse, cx),
                PanelKind::Response,
            ),
            (context.document_item("Docs", ToggleDocs, cx), PanelKind::Docs),
            (context.document_item("History", ToggleHistory, cx), PanelKind::History),
            (
                context.document_item("Problems", ToggleProblems, cx),
                PanelKind::Problems,
            ),
        ];
        items.map(|(item, kind)| item.checked(context.has_document && workbench.is_shown(kind)))
    }

    fn with_docking(&self, menu: Menu, context: &MenuContext, cx: &App) -> Menu {
        let title = self.workbench.read(cx).dockable_title(cx);
        let title = title.filter(|_| context.has_document);
        let heading = match &title {
            Some(title) => format!("Move the {title} panel"),
            None => "Move the focused panel".to_owned(),
        };
        let edges = WindowEdge::ALL.into_iter().map(|edge| {
            let workbench = self.workbench.clone();
            MenuItem::new(edge.label())
                .disabled(title.is_none())
                .on_select(move |_, window, cx| {
                    workbench.update(cx, |workbench, cx| workbench.dock_focused_panel(edge, window, cx));
                })
        });
        menu.heading(heading).items(edges).separator()
    }

    fn help_menu(&self) -> Menu {
        let workspace = self.state.workspace.clone();
        let open_sample = MenuItem::new("Open the sample spec")
            .on_select(move |_, _, cx| workspace.update(cx, Workspace::open_sample));
        Menu::new()
            .item(open_sample)
            .item(MenuItem::new("Project page").on_select(|_, _, cx| cx.open_url(PROJECT_PAGE)))
            .separator()
            .item(MenuItem::new(concat!("Version ", env!("CARGO_PKG_VERSION"))).disabled(true))
    }
}

fn edit_menu(context: &MenuContext, cx: &App) -> Menu {
    Menu::new()
        .item(context.document_item("Undo", Undo, cx))
        .item(context.document_item("Redo", Redo, cx))
        .separator()
        .item(context.document_item("New endpoint", NewEndpoint, cx))
        .item(context.document_item("Send request", SendRequest, cx))
        .item(context.document_item("Cancel request", CancelRequest, cx))
        .separator()
        .item(context.item("Search", OpenPalette, cx))
}
