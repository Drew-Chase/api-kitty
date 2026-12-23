mod name_spec;
mod new_endpoint;
mod new_spec;
mod save_conflict;
mod unsaved_changes;

pub use name_spec::NameSpecDialog;
pub use new_endpoint::NewEndpointDialog;
pub use new_spec::NewSpecDialog;
pub use save_conflict::SaveConflictDialog;
pub use unsaved_changes::UnsavedChangesDialog;

use gpui_kit::{Div, IntoElement, ParentElement, Styled, div, px};
use kitten_ui::prelude::*;

const MASCOT_SCALE: u8 = 5;

fn with_mascot(state: Mascot, content: impl IntoElement) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(20.))
        .p(px(20.))
        .child(div().flex_none().child(mascot(state).scale(MASCOT_SCALE)))
        .child(div().flex_1().min_w_0().child(content))
}
