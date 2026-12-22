use std::sync::Arc;

use gpui_kit::{Context, Task};

use super::{ChangeOrigin, OpenDocument};
use crate::response::{ExampleError, SavedExample, write_example};
use crate::state::OperationKey;

impl OpenDocument {
    pub fn save_response_as_example(
        &mut self,
        key: &OperationKey,
        name: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> Task<Result<SavedExample, ExampleError>> {
        let session = self.sessions.get(key).map(|session| session.read(cx));
        let Some(answer) = session.and_then(|session| session.answer()).map(Arc::clone) else {
            return Task::ready(Err(ExampleError::NoResponse));
        };
        self.flush_source(cx);
        let name = name.into();
        let key = key.clone();
        let write = move |spec: &mut _| write_example(spec, &key, &answer, &name);
        let saved = self.change(ChangeOrigin::Form, write, cx);
        cx.spawn(async move |_, _| saved.await.unwrap_or(Err(ExampleError::OperationGone)))
    }
}

#[cfg(test)]
#[path = "../../../tests/state/document/examples.rs"]
mod tests;
