use gpui_kit::{AppContext, Context, Task};
use serde_json::Value;

use super::{View, Workspace};

impl View {
    pub fn name(self) -> &'static str {
        match self {
            Self::Send => "send",
            Self::Endpoints => "endpoints",
            Self::Schemas => "schemas",
            Self::Source => "source",
            Self::Servers => "servers",
        }
    }
}

impl Workspace {
    pub fn load_layout(&self, view: View, cx: &Context<Self>) -> Task<Option<Value>> {
        let loading = self.services.files.run(move |storage| storage.layout(view.name()));
        cx.background_spawn(async move { loading.wait().await.flatten() })
    }

    pub fn save_layout(&self, view: View, layout: Value, cx: &mut Context<Self>) {
        let saving = self
            .services
            .files
            .run(move |storage| storage.save_layout(view.name(), &layout));
        cx.spawn(async move |workspace, cx| {
            let Some(Err(error)) = saving.wait().await else { return };
            let _ = workspace.update(cx, |workspace, cx| {
                workspace.notify_error(format!("The panel layout was not saved: {error}"), cx);
            });
        })
        .detach();
    }
}

#[cfg(test)]
#[path = "../../../tests/state/workspace/layouts.rs"]
mod tests;
