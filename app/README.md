# api-kitten

The desktop app. `src/state` holds everything the screens show and `src/screens` draws it. Screens never read
files, call the keychain, parse specs or send requests themselves.

## Where things live

| Path | What it holds |
|---|---|
| `src/launch.rs`, `src/startup.rs` | Command line options, opening the app and its window |
| `src/window_frame.rs` | Whether the app or the system draws the title bar, and which window buttons work |
| `src/window_placement.rs` | Saving the size, position and state of the window, and opening it the same way |
| `src/logging.rs` | Log setup |
| `src/services.rs`, `src/worker.rs` | Storage, HTTP and the background workers |
| `src/state/` | The entities below |
| `src/request/` | Request drafts, credentials, servers, building requests, hiding secrets |
| `src/response/` | Preparing a response for display and saving it as an example |
| `src/commands.rs` | Every action, its shortcut and its title |
| `src/file_picker.rs` | The system's open and save dialogs |
| `src/screens/` | One folder per screen |

## Screens

Each folder holds the views of one screen, and some have a README with the reasons behind them. The PNGs are in `.design/exports/dark` and
`.design/exports/light`.

| Folder | Views | PNG |
|---|---|---|
| `shell` | `Shell`: title bar, rail, dock, status bar, toasts, which dialog is open | 02, 07 |
| `welcome` | `Welcome` | 01 |
| `explorer` | `ExplorerPanel`: the endpoint list | 02 |
| `request` | `RequestPanel`: one per open request | 02 |
| `response` | `ResponsePanel` | 02, 08 |
| `docs` | `DocsPanel` | 02 |
| `history` | `HistoryPanel` | 02 |
| `problems` | `ProblemsPanel` | 05 |
| `endpoint_editor` | `EndpointEditorPanel`, `SpecPreviewPanel` | 03 |
| `schema_editor` | `SchemaListPanel`, `SchemaPanel`, `ExamplePanel` | 04 |
| `source_view` | `SourcePanel`, `FormPanel` | 05 |
| `servers` | `ServersPanel`, `AuthPanel` | 06 |
| `settings` | `SettingsDialog` | 09b |
| `import` | `ImportDialog`: choosing collections, and what was left out | none |
| `releases` | `ReleasesDialog`: every release and its notes | none |
| `palette` | `Palette` | 09a |
| `dialogs` | `UnsavedChangesDialog`, `SaveConflictDialog`, `NewSpecDialog`, `NewEndpointDialog` | 09c |

Constructors take `(state: AppState, window, cx)`, with three exceptions:

- `RequestPanel::new(document, key, window, cx)`
- `UnsavedChangesDialog::new(state, documents, window, cx)`
- `SaveConflictDialog::new(state, document, window, cx)`

Every panel implements gpui-base's `Panel` and `PanelFace`, as described in `crates/ui/README.md`, and is registered in
`src/screens.rs`. Keep each `panel_name`, because saved layouts store it.

The shell shows the workspace's notices and questions, and asks before closing with unsaved edits. Its reasons are in
`src/screens/shell/README.md`.

## Reading state and sending commands

```rust
pub struct ProblemsPanel {
    state: AppState,
    document: Option<Entity<OpenDocument>>,
    subscriptions: Vec<Subscription>,
}

impl ProblemsPanel {
    fn follow_active_document(&mut self, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.subscriptions.clear();
        if let Some(document) = &self.document {
            self.subscriptions.push(cx.subscribe(document, |_, _, event, cx| {
                if *event == DocumentEvent::ProblemsChanged {
                    cx.notify();
                }
            }));
        }
    }

    fn apply(&self, fix: Fix, cx: &mut Context<Self>) {
        if let Some(document) = &self.document {
            document.update(cx, |document, cx| document.apply_fix(fix, cx));
        }
    }
}
```

Also subscribe to the workspace and call `follow_active_document` on `ActiveDocumentChanged`.

- Read with `entity.read(cx)`. Change with a method inside `entity.update(cx, ..)`.
- Subscribe to the events you draw. `cx.observe` redraws on every change, including each keystroke.
- **Call commands from a view, never from inside another state entity's `update`.** The workspace updates documents,
  and documents update their sessions and vault, so nesting the other way panics.
- Commands return at once. The result arrives as an event, or through the returned `Task`. Dropping a returned `Task`
  drops its result and may stop the work, so call `.detach()` on one you don't wait for.
- Views can be opened before a document is. `active_document` is then `None`.

`AppState::global(cx)` gives the same state where no `AppState` was passed in.

## Workspace

`state.workspace`

| Read | |
|---|---|
| `documents()`, `active_document()` | Open specs in tab order, and the one shown |
| `is_opening()` | A spec is being read |
| `recent()` | `RecentSpec { path, title, opened_at, endpoint_count, is_missing }` |
| `view()` | The rail's view: `Send`, `Endpoints`, `Schemas`, `Source` or `Servers` |
| `unsaved_documents(cx)` | Open specs with unsaved edits |

| Change | |
|---|---|
| `open(path)`, `choose_and_open()` | A spec that is already open is shown instead |
| `choose_file()` | Asks for any file, such as one to send. Returns the `Choice` to await |
| `choose_collection()`, `choose_folder()` | The same, for the import dialog |
| `create(title, format)`, `open_sample()` | A spec without a file |
| `activate(&document)`, `show_view(view)` | |
| `save(&document)`, `save_as(&document)` | `Task<SaveOutcome>`. `save` asks for a path when there is none |
| `request_close(&document)` | Closes, or emits `ConfirmClose` |
| `save_and_close(&document)`, `close_without_saving(&document)` | The dialog's answers |
| `request_quit()` | Quits, or emits `ConfirmQuit` |
| `save_all_and_quit()` | Stops if a save fails or is cancelled. To quit without saving, call `cx.quit()` |
| `forget_recent(&path)`, `refresh_recent()` | |
| `load_layout(view)`, `save_layout(view, json)` | A dock layout per view, for the shell |
| `notify_info(text)`, `notify_error(text)` | Shows a toast |

`WorkspaceEvent`: `DocumentOpened`, `DocumentClosed`, `ActiveDocumentChanged`, `OpeningChanged`, `RecentChanged`,
`ViewChanged`, `ConfirmClose(document)`, `ConfirmQuit(documents)`, `SaveConflict(document)`, `Notice(Notice)`.

Failures from documents, vaults and settings all arrive as `Notice`. Screens don't need to show them again.

## Import

`state.new_import(cx)` makes an `Import` for one dialog. Closing the dialog drops it, which stops the work and forgets the
Postman key. Specs that were already opened stay open.

- `show(source)` looks for that app's collections, and `look_in_postman(key, region)` lists an account's.
- `choose(origins, chosen)` marks collections. `import_chosen`, `choose_file` and `choose_folder` import them one at a
  time, so one failure doesn't stop the rest.
- `search()`, `step()` and `results()` are what the dialog draws.
- `Services::with_other_apps` says where other apps keep their data. Tests leave it empty, so they never read a real one,
  and so does the Flatpak, which can't see it.

## OpenDocument

One per open spec.

| Read | |
|---|---|
| `outline()` | Title, operations, tags, servers, schemas and security schemes, ready to draw |
| `spec()` | The `kitten_spec::Document`, for `get`, `resolve`, `text`, `position` and so on |
| `snapshot()` | An `Arc` of both, to take to a background task |
| `revision()` | Goes up with every change to the text |
| `path()`, `file_name()`, `disk_state()` | |
| `is_dirty()` | There are unsaved edits, or the file is gone |
| `disk_warning()` | What the shell warns about: `Changed` with unsaved edits, `Unreadable` or `Missing` |
| `problems()`, `problem_count(severity)`, `is_checking_problems()` | |
| `is_operation_changed(key)` | Whether one operation differs from the saved file. Cheap enough to call on every draw |
| `unsaved_changes()` | What the unsaved changes dialog lists. Compares two specs, so don't call it on every draw |

`outline()` is worked out once per change. Prefer it to `spec().operations()`, which reads the whole spec again.

### Editing the spec

| Method | |
|---|---|
| `set(pointer, value)`, `remove(pointer)` | One value |
| `edit(closure)` | Anything on `Document`. All of it applies as one undo step, or none |
| `try_edit(closure)` | The same, with a `Task<Result<T, EditError>>` for forms that show the error beside a field |
| `move_operation(&key, path, method)` | Changes a path or method and keeps the open request |
| `apply_fix(fix)`, `undo()`, `redo()` | `spec().can_undo()` and `can_redo()` say whether to grey them out |
| `type_source(text)` | The source view's text. Applied 300 ms after the last keystroke |
| `save_response_as_example(&key, name)` | `Task<Result<SavedExample, ExampleError>>` |
| `overwrite()`, `reload()` | Answers to a save conflict |
| `dismiss_disk_warning()` | Hides the warning until the file changes again. Saving still asks |

Edits run on a background thread, in order. The new text isn't there when the method returns: wait for
`Changed(origin)`.

**Source view:** ignore `Changed(ChangeOrigin::Source)`, because that is the user's own typing. On any other origin,
replace the editor's text with `spec().text()`, unless `has_pending_source()`.

**Changes by other programs:** the file is looked at every second. A change is loaded once the file has stopped changing,
and arrives as `Changed(ChangeOrigin::Disk)`. Forms must keep text that is still being typed, as for any other change.

**Forms:** keep the text being typed in the field, and call `set` when the field loses focus or the user pauses. Each
`set` is one undo step.

### Requests

An operation is named by its `OperationKey { method, path }`, because its place in the file moves as the spec is
edited.

| Method | |
|---|---|
| `open_operations()`, `active_operation()`, `active_session()` | Request tabs |
| `open_operation(key)`, `close_operation(&key)` | |
| `session(&key)` | The `RequestSession`, created if needed |
| `send(&key)`, `cancel(&key)` | |
| `fill_body(&key, content_type, BodySource)` | From the schema or a named example. Also changes the content type |
| `reset_draft(&key)` | Back to the spec's values |
| `history()`, `clear_history()`, `resend(id)` | |
| `selected_schema()`, `select_schema(name)`, `reveal(pointer)` | `reveal` asks the source view to show a place |

`resend` returns `Sent`, `NeedsReview` when the stored request lacks a secret or its details (the request is filled in
but not sent, so show it), or `NotInSpec`.

An open request stays open when its operation leaves the spec, since that also happens halfway through typing. Check
`outline().operation(&key)` and show that it is gone.

### Servers and credentials

| Method | |
|---|---|
| `servers()`, `active_server()` | `ActiveServer { template, address, label, is_custom }` |
| `choose_server(template)`, `use_custom_server(url)` | One choice for the whole spec |
| `set_server_variable(template, name, value)` | |
| `needed_credentials(&key, security_choice)` | The slots a request will use |
| `credential_slots()` | Every slot, for the Auth panel |
| `reachable_slots()` | Those, plus the custom server's when it isn't in use |
| `vault()` | Where the values are |
| `forget_local_data()` | Deletes the spec's drafts, history and every secret saved for it, from this computer |

`DocumentEvent`: `Changed(origin)`, `StatusChanged` (unsaved or changed on disk), `ProblemsChanged`, `ServerChanged`,
`ActiveOperationChanged`, `OpenOperationsChanged`, `SchemaSelected`, `HistoryChanged`, `Reveal(pointer)`, `Saved`,
`SaveConflict`, `Failed(text)`.

## RequestSession

One per operation that was opened. Read `key()`, `draft()`, `exchange()`, `is_sending()` and `answer()`.

`draft()` is `None` for a moment after opening, while it is filled in from the spec. Change it with
`edit_draft(|draft| .., cx)`. `Exchange` is `Idle`, `Sending { started_at }`, `Answered(Arc<Answer>)` or
`Failed(SendFailure { kind, message })`.

`Answer` has the `response`, the `report` from comparing it with the spec, and a `body` that is `Empty`, `Binary` or
`Text(TextDocument)`. The text is already laid out for `TextView`.

`SessionEvent`:

- `DraftEdited`: `edit_draft` was called. Text fields that called it can ignore this.
- `DraftReplaced`: the draft changed from elsewhere. Copy it into the text fields.
- `ExchangeChanged`

## Vault

The secrets of one document. `get(&slot)` reads what is in memory. Call `load(slots)` when a view that shows secrets
opens, then redraw on `VaultEvent::Changed`. `set(slot, secret)` is saved 500 ms after the last keystroke, and
`clear(slots)` deletes. `indexed_slots()` names everything saved for the spec, including for servers and schemes it no
longer has, and `filled_slots()` what is in memory. `keeps_secrets()` is `false` when secrets only last until the app closes, either because there
is no keychain or because the spec has no file yet. The Auth panel should say so.

`Secret` hides itself in debug output. Call `expose()` only to fill a masked field.

## AppSettings

`state.settings`. `current()` gives `kitten_storage::Settings`, and `update(|settings| .., cx)` changes, applies and
saves them. Appearance goes into `kitten_ui`'s `Theme`, so screens need no code for it. Events: `Changed`, `Failed`.

## Commands

`commands::all()` lists every command with its title, shortcut and action, for the palette, menus and settings.

| Shortcut | Action | Handled by |
|---|---|---|
| Ctrl+O | `OpenSpec` | `commands.rs` |
| Ctrl+Shift+N | `NewSpec` | `commands.rs`, until the shell opens its dialog |
| Ctrl+S, Ctrl+Shift+S | `SaveSpec`, `SaveSpecAs` | `commands.rs` |
| Ctrl+W, Ctrl+Q | `CloseSpec`, `Quit` | `commands.rs` |
| Ctrl+Z, Ctrl+Shift+Z | `Undo`, `Redo` | `commands.rs`. A focused text field uses its own |
| Ctrl+Enter, Shift+Esc | `SendRequest`, `CancelRequest` | `commands.rs`, for the active request |
| Ctrl+N | `NewEndpoint` | shell |
| Ctrl+K, Ctrl+Comma | `OpenPalette`, `OpenSettings` | shell |
| Ctrl+1 to Ctrl+5 | `ToggleEndpoints`, `ToggleResponse`, `ToggleDocs`, `ToggleHistory`, `ToggleProblems` | shell |
| none | `ResetLayout` | shell |

On macOS, Ctrl is Cmd except in Shift+Esc. A view that handles an action with `.on_action` comes before
`commands.rs`. Buttons can use `window.dispatch_action(Box::new(SendRequest), cx)`.

## Why it works this way

- **The file is looked at every second instead of through system events.** That needs no extra library, and works the same
  for network folders and for editors that save by replacing the file. Only the date and size are read, unless they changed.
- **Typing can cross a reload.** Source text is sent with the revision it was typed over. If the file was reloaded in
  between, the text is kept but still counts as a conflict, so saving asks before replacing the other program's change.
- **Each credential belongs to one server address.** A token typed for staging is never sent to another host. Changing
  the address, a server variable included, asks for the credential again.
- **The names of saved secrets are kept in local data**, because a keychain can't be listed. That is how "Forget local
  data" reaches secrets of servers and schemes that are gone. A secret that can't be removed stays listed, and the
  failure is shown.
- **Stored drafts and history have no secrets.** Known secret values are replaced everywhere. Values with names such as
  `password`, `token` or `cookie` are blanked too, and so is a body that isn't JSON but may hold one. A secret typed in
  a field with an ordinary name can't be recognized.
- **Short secrets are only hidden where they stand alone.** A password such as `test` would otherwise cut pieces out of
  `latest`. This applies below 4 characters, and below 8 when it is only letters or only digits. Quotes, punctuation and
  escapes such as `%20` or `\n` all count as an edge.
- **A Basic user name isn't a secret when it has a password.** Without one it is, because some APIs take their key as the
  user name. The encoded `user:password` is always hidden.
- **"Save as example" hides known secrets** that the server echoed back, in names and numbers too, and every value with
  a name such as `token`, because a login response holds one the app has never seen. A body that isn't JSON but may hold
  one is hidden as a whole. `SavedExample::hid_secrets` tells the user.
- **The request drafts have no `Debug`**, so they can't end up in a log.
- **A spec without a file keeps its local data in memory.** Saving it moves the data to the new file's name. "Save as"
  copies it, except for credentials that were not loaded yet, which have to be typed again.
- **A missing credential doesn't stop a request**, because testing a 401 is normal. A keychain that can't be read does.
- **Files are checked every two seconds** by size and time, and compared by content before every save.

## Limits

- Servers set on a path or an operation are ignored. Only the spec's own list is used.
- The `label` and `matrix` parameter styles are sent as plain values.
- The last 50 sent requests can be repeated exactly, each with up to 64 KB of body. Older ones are filled in from their
  path.
- Quitting waits at most 200 ms for writes to finish. That is GPUI's limit.
- An edit copies the document, so very large specs take longer to edit, though not on the UI thread.

## Trying the app without your own data

`API_KITTEN_DATA_DIR` moves settings, drafts and history to another folder. `API_KITTEN_SECRETS=session` keeps the app
away from the system's keychain, and secrets then last until it closes. Set both when testing.

## Logs

Logs go to standard error. `API_KITTEN_LOG=debug` shows more from this project's own crates. Other libraries stay at
warnings whatever it says, because HTTP libraries log headers.

## Tests

`src/a/b.rs` is tested by `tests/a/b.rs`. `tests/support` has a temporary app with an in-memory secret store, a file
picker that answers by itself, and a local HTTP server. Start with `TestApp::start(cx)`. Time stands still in GPUI's
tests, so use `wait` for delays and `wait_until` for real network work.
