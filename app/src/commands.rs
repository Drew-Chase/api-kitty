use gpui_kit::{Action, App, Context, KeyBinding, Keystroke, OperatingSystem, actions, component::kbd::Kbd};
use kitten_spec::Format;

use crate::state::{AppState, OpenDocument, OperationKey, Workspace};

actions!(
    kitten,
    [
        OpenSpec,
        ImportCollections,
        NewSpec,
        SaveSpec,
        SaveSpecAs,
        NameSpec,
        CloseSpec,
        NewEndpoint,
        SendRequest,
        CancelRequest,
        Undo,
        Redo,
        OpenPalette,
        OpenSettings,
        ShowReleases,
        InstallUpdate,
        ToggleEndpoints,
        ToggleResponse,
        ToggleDocs,
        ToggleHistory,
        ToggleProblems,
        ResetLayout,
        Quit,
    ]
);

const TEXT_INPUT: &str = "Input";
const NEW_SPEC_TITLE: &str = "New API";

pub struct Command {
    pub title: &'static str,
    pub shortcut: Option<&'static str>,
    pub action: Box<dyn Action>,
}

const SYSTEM: OperatingSystem = if cfg!(target_os = "macos") {
    OperatingSystem::Mac
} else if cfg!(target_os = "windows") {
    OperatingSystem::Windows
} else {
    OperatingSystem::Linux
};

impl Command {
    fn new(title: &'static str, shortcut: impl Into<Option<&'static str>>, action: impl Action) -> Self {
        Self {
            title,
            shortcut: shortcut.into(),
            action: Box::new(action),
        }
    }

    pub fn keystroke(&self) -> Option<String> {
        self.shortcut.map(keystroke)
    }

    pub fn shortcut_text(&self) -> Option<String> {
        let keys = Keystroke::parse_with_os(&self.keystroke()?, SYSTEM).ok()?;
        Some(Kbd::format(&keys))
    }
}

pub fn shortcut_text(action: &dyn Action) -> Option<String> {
    let mut commands = all().into_iter();
    commands
        .find(|command| command.action.partial_eq(action))?
        .shortcut_text()
}

pub fn all() -> Vec<Command> {
    vec![
        Command::new("Open a spec", "mod-o", OpenSpec),
        Command::new("Create a spec", "mod-shift-n", NewSpec),
        Command::new("Import collections", None, ImportCollections),
        Command::new("Save", "mod-s", SaveSpec),
        Command::new("Save as", "mod-shift-s", SaveSpecAs),
        Command::new("Set display name", None, NameSpec),
        Command::new("Close spec", "mod-w", CloseSpec),
        Command::new("New endpoint", "mod-n", NewEndpoint),
        Command::new("Send request", "mod-enter", SendRequest),
        Command::new("Cancel request", "shift-escape", CancelRequest),
        Command::new("Undo", "mod-z", Undo),
        Command::new("Redo", "mod-shift-z", Redo),
        Command::new("Search", "mod-k", OpenPalette),
        Command::new("Settings", "mod-,", OpenSettings),
        Command::new("Releases and updates", None, ShowReleases),
        Command::new("Show or hide endpoints", "mod-1", ToggleEndpoints),
        Command::new("Show or hide the response", "mod-2", ToggleResponse),
        Command::new("Show or hide docs", "mod-3", ToggleDocs),
        Command::new("Show or hide history", "mod-4", ToggleHistory),
        Command::new("Show or hide problems", "mod-5", ToggleProblems),
        Command::new("Reset panel layout", None, ResetLayout),
        Command::new("Quit", "mod-q", Quit),
    ]
}

fn keystroke(shortcut: &str) -> String {
    let modifier = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    shortcut.replace("mod", modifier)
}

pub fn register(cx: &mut App) {
    bind_keys(cx);
    on_workspace::<OpenSpec>(cx, Workspace::choose_and_open);
    on_workspace::<NewSpec>(cx, |workspace, cx| workspace.create(NEW_SPEC_TITLE, Format::Yaml, cx));
    on_workspace::<SaveSpec>(cx, |workspace, cx| {
        if let Some(document) = workspace.active_document().cloned() {
            workspace.save(&document, cx).detach();
        }
    });
    on_workspace::<SaveSpecAs>(cx, |workspace, cx| {
        if let Some(document) = workspace.active_document().cloned() {
            workspace.save_as(&document, cx).detach();
        }
    });
    on_workspace::<CloseSpec>(cx, |workspace, cx| {
        if let Some(document) = workspace.active_document().cloned() {
            workspace.request_close(&document, cx);
        }
    });
    cx.on_action(|_: &Quit, cx| AppState::global(cx).clone().request_quit(cx));
    on_document::<Undo>(cx, OpenDocument::undo);
    on_document::<Redo>(cx, OpenDocument::redo);
    on_document::<SendRequest>(cx, |document, cx| with_operation(document, OpenDocument::send, cx));
    on_document::<CancelRequest>(cx, |document, cx| with_operation(document, OpenDocument::cancel, cx));
}

fn bind_keys(cx: &mut App) {
    for command in all() {
        let Some(keys) = command.keystroke() else { continue };
        bind(&keys, command.action.boxed_clone(), None, cx);
        if command.action.partial_eq(&SendRequest) {
            bind(&keys, command.action, Some(TEXT_INPUT), cx);
        }
    }
}

fn bind(keys: &str, action: Box<dyn Action>, context: Option<&str>, cx: &mut App) {
    let context = context.and_then(|context| gpui_kit::KeyBindingContextPredicate::parse(context).ok());
    match KeyBinding::load(keys, action, context.map(Into::into), false, None, cx) {
        Ok(binding) => cx.bind_keys([binding]),
        Err(error) => tracing::error!(%error, keys, "a shortcut could not be set up"),
    }
}

fn on_workspace<A: Action>(cx: &mut App, run: fn(&mut Workspace, &mut Context<Workspace>)) {
    cx.on_action(move |_: &A, cx| {
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, run);
    });
}

fn on_document<A: Action>(cx: &mut App, run: fn(&mut OpenDocument, &mut Context<OpenDocument>)) {
    cx.on_action(move |_: &A, cx| {
        if let Some(document) = AppState::global(cx).active_document(cx) {
            document.update(cx, run);
        }
    });
}

fn with_operation(
    document: &mut OpenDocument,
    run: fn(&mut OpenDocument, &OperationKey, &mut Context<OpenDocument>),
    cx: &mut Context<OpenDocument>,
) {
    if let Some(key) = document.active_operation().cloned() {
        run(document, &key, cx);
    }
}

#[cfg(test)]
#[path = "../tests/commands.rs"]
mod tests;
