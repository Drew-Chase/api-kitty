use gpui_kit::{App, AppContext, Entity, SharedString, Task};
use kitten_spec::Document;

use super::edit::Edited;
use crate::state::{AppState, OpenDocument};

pub type Outcome<T> = Task<Result<T, SharedString>>;

pub fn run<T: Send + 'static>(
    document: &Entity<OpenDocument>,
    change: impl FnOnce(&mut Document) -> Edited<T> + Send + 'static,
    cx: &mut App,
) -> Outcome<T> {
    let edited = document.update(cx, |document, cx| document.try_edit(change, cx));
    cx.background_spawn(async move {
        match edited.await {
            Ok(outcome) => outcome.map_err(|refusal| refusal.to_string().into()),
            Err(error) => Err(error.to_string().into()),
        }
    })
}

pub fn run_or_notify<T: Send + 'static>(
    document: &Entity<OpenDocument>,
    change: impl FnOnce(&mut Document) -> Edited<T> + Send + 'static,
    cx: &mut App,
) {
    let outcome = run(document, change, cx);
    cx.spawn(async move |cx| {
        if let Err(message) = outcome.await {
            cx.update(|cx| notify_error(message, cx));
        }
    })
    .detach();
}

pub fn notify_error(message: SharedString, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |workspace, cx| workspace.notify_error(message.to_string(), cx));
}
