pub mod dialogs;
pub mod docs;
pub mod endpoint_editor;
pub mod explorer;
pub mod history;
pub mod import;
pub mod palette;
pub mod problems;
pub mod releases;
pub mod request;
pub mod response;
pub mod schema_editor;
pub mod servers;
pub mod settings;
pub mod shell;
pub mod source_view;
pub mod welcome;

use gpui_kit::App;
use kitten_ui::dock::register_face;

use docs::DocsPanel;
use endpoint_editor::{EndpointEditorPanel, SpecPreviewPanel};
use explorer::ExplorerPanel;
use history::HistoryPanel;
use problems::ProblemsPanel;
use request::RequestPanel;
use response::ResponsePanel;
use schema_editor::{ExamplePanel, SchemaListPanel, SchemaPanel};
use servers::{AuthPanel, ServersPanel};
use shell::NoRequestPanel;
use source_view::{FormPanel, SourcePanel};

pub(crate) fn register_panels(cx: &mut App) {
    register_face::<DocsPanel>(cx);
    register_face::<EndpointEditorPanel>(cx);
    register_face::<SpecPreviewPanel>(cx);
    register_face::<ExplorerPanel>(cx);
    register_face::<HistoryPanel>(cx);
    register_face::<ProblemsPanel>(cx);
    register_face::<RequestPanel>(cx);
    register_face::<NoRequestPanel>(cx);
    register_face::<ResponsePanel>(cx);
    register_face::<ExamplePanel>(cx);
    register_face::<SchemaListPanel>(cx);
    register_face::<SchemaPanel>(cx);
    register_face::<AuthPanel>(cx);
    register_face::<ServersPanel>(cx);
    register_face::<FormPanel>(cx);
    register_face::<SourcePanel>(cx);
}
