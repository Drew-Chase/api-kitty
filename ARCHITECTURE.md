# Architecture

One Cargo workspace. Libraries never depend on the app, and only `ui` and `app` know about GPUI.

| Path | Package | Owns |
|---|---|---|
| `app` | `api-kitten` | The desktop app: windows, screens, dock layout, wiring |
| `crates/spec` | `kitten_spec` | Opening, editing, validating and saving OpenAPI documents |
| `crates/contract` | `kitten_contract` | JSON Schema: checking responses against the spec, making examples |
| `crates/import` | `kitten_import` | Finding Bruno, Postman and Insomnia collections and turning them into documents |
| `crates/http` | `kitten_http` | Sending requests: cancel, timeouts, limits, timing |
| `crates/storage` | `kitten_storage` | Local app data: settings, window placement, recent files, history, layouts, secrets |
| `crates/update` | `kitten_update` | Finding new versions on GitHub and installing them |
| `crates/ui` | `kitten_ui` | Theme, fonts, pixel drawing, icons, mascot, controls |
| `tools/packager` | `packager` | Icons and staging for installers and packages |

The binary is `api-kitten`, because kitty already installs a command called `kitten`.

## Rules

- No code comments, doc comments included. Names, types and small functions carry the meaning. Reasons that code can't show go in a crate's `README.md`.
- No `unwrap` or `expect` outside tests, except on data embedded in the binary.
- Specs and HTTP responses are untrusted: no panics, no unbounded recursion, bounded memory.
- Libraries return typed errors made with `thiserror`. Messages say what happened and what to try next.
- Tests live in `tests/`, mirroring `src/`: `src/a/b.rs` pairs with `tests/a/b.rs`, wired in by `#[cfg(test)] #[path = "..."] mod tests;` at the foot of the source file.
- Tests never touch real user directories, the real keychain or the network. Use temporary folders, an in-memory secret store and local mock servers.
- No Python.

## Decisions

- OpenAPI 3.0 and 3.1 are both supported.
- The text is the document. Edits change only the lines they touch, so comments, key order, indentation and line endings survive. The form and source views both work through the same `Document`.
- Secrets are stored in the operating system's keychain. Without one they last for the session. They are never written to a spec, to history or to logs.
- `reqwest` with rustls sends requests, on a Tokio runtime that `kitten_http` owns.
- Windows, macOS and Linux, on x86-64 and ARM64.
- There is a free edition and a paid Pro edition, under the custom license in `LICENSE`. The README lists what each one includes. The free edition never needs an account.

## Public interfaces

Crates may add to these. Changing one means changing every user of it.

### kitten_spec

```rust
pub enum Format { Yaml, Json }
pub enum OpenApiVersion { V3_0, V3_1 }

pub struct Pointer(..);
impl Pointer {
    pub fn root() -> Self;
    pub fn parse(text: &str) -> Result<Self, SpecError>;
    pub fn child(&self, key: impl ToString) -> Self;
    pub fn parent(&self) -> Option<Self>;
    pub fn segments(&self) -> &[String];
    pub fn from_fragment(reference: &str) -> Option<Self>;
    pub fn to_fragment(&self) -> String;
}

pub struct Document { .. }
impl Document {
    pub fn parse(text: impl Into<String>, format: Format) -> Result<Self, SpecError>;
    pub fn open(path: &Path) -> Result<Self, SpecError>;
    pub fn new_spec(title: &str, format: Format) -> Self;
    pub fn imported(content: serde_json::Value, format: Format) -> Result<Self, SpecError>;
    pub fn imported_text(text: String, format: Format) -> Result<Self, SpecError>;
    pub fn save(&mut self) -> Result<(), SpecError>;
    pub fn overwrite(&mut self) -> Result<(), SpecError>;
    pub fn save_as(&mut self, path: &Path) -> Result<(), SpecError>;
    pub fn path(&self) -> Option<&Path>;
    pub fn format(&self) -> Format;
    pub fn version(&self) -> Option<OpenApiVersion>;
    pub fn name(&self) -> Option<String>;
    pub fn set_name(&mut self, name: &str) -> Result<(), SpecError>;
    pub fn text(&self) -> &str;
    pub fn value(&self) -> &serde_json::Value;
    pub fn syntax_error(&self) -> Option<&Problem>;
    pub fn set_text(&mut self, text: impl Into<String>);
    pub fn is_dirty(&self) -> bool;
    pub fn changed_on_disk(&self) -> Result<bool, SpecError>;
    pub fn reload(&mut self) -> Result<(), SpecError>;
    pub fn follow_disk(&mut self) -> Result<DiskChange, SpecError>;
    pub fn saved_text(&self) -> &str;
    pub fn set_text_over(&mut self, text: impl Into<String>, saved_text: impl Into<String>);
    pub fn undo(&mut self) -> bool;
    pub fn redo(&mut self) -> bool;
    pub fn can_undo(&self) -> bool;
    pub fn can_redo(&self) -> bool;
    pub fn as_one_step<T, E>(&mut self, change: impl FnOnce(&mut Self) -> Result<T, E>) -> Result<T, E>;

    pub fn get(&self, at: &Pointer) -> Option<&serde_json::Value>;
    pub fn resolve(&self, at: &Pointer) -> Option<(Pointer, &serde_json::Value)>;
    pub fn set(&mut self, at: &Pointer, value: serde_json::Value) -> Result<(), SpecError>;
    pub fn remove(&mut self, at: &Pointer) -> Result<(), SpecError>;
    pub fn rename(&mut self, at: &Pointer, new_key: &str) -> Result<(), SpecError>;
    pub fn line_of(&self, at: &Pointer) -> Option<usize>;
    pub fn pointer_at_line(&self, line: usize) -> Option<Pointer>;

    pub fn operations(&self) -> Vec<Operation>;
    pub fn operation(&self, at: &Pointer) -> Option<Operation>;
    pub fn tags(&self) -> Vec<String>;
    pub fn servers(&self) -> Vec<Server>;
    pub fn schemas(&self) -> Vec<NamedSchema>;
    pub fn security_schemes(&self) -> Vec<SecurityScheme>;
    pub fn usages_of(&self, at: &Pointer) -> Vec<Pointer>;
    pub fn schema_uses(&self) -> HashMap<String, usize>;
    pub fn problems(&self) -> Vec<Problem>;
    pub fn rename_schema(&mut self, from: &str, to: &str) -> Result<(), SpecError>;
    pub fn add_operation(&mut self, path: &str, method: Method) -> Result<Pointer, SpecError>;
    pub fn move_operation(&mut self, at: &Pointer, path: &str, method: Method) -> Result<Pointer, SpecError>;
    pub fn apply_fix(&mut self, fix: &Fix) -> Result<(), SpecError>;
}

pub enum DiskChange { None, Loaded, HeldBack }
pub const NAME_KEY: &str;
pub fn parse_value(text: &str, format: Format) -> Result<serde_json::Value, SpecError>;

pub enum Method { Get, Post, Put, Patch, Delete, Head, Options, Trace }
pub struct Operation { pub pointer: Pointer, pub method: Method, pub path: String, pub operation_id: Option<String>, pub summary: Option<String>, pub description: Option<String>, pub tags: Vec<String>, pub deprecated: bool, pub parameters: Vec<Parameter>, pub request_body: Option<RequestBody>, pub responses: Vec<Response>, pub security: Vec<Vec<SecurityRequirement>> }
pub enum ParameterLocation { Path, Query, Header, Cookie }
pub struct Parameter { pub pointer: Pointer, pub name: String, pub location: ParameterLocation, pub required: bool, pub description: Option<String>, pub schema: serde_json::Value, pub example: Option<serde_json::Value> }
pub struct RequestBody { pub pointer: Pointer, pub required: bool, pub content: Vec<MediaType> }
pub struct MediaType { pub pointer: Pointer, pub name: String, pub schema: Option<serde_json::Value>, pub examples: Vec<(String, serde_json::Value)> }
pub struct Response { pub pointer: Pointer, pub status: String, pub description: String, pub content: Vec<MediaType> }
pub struct Server { pub pointer: Pointer, pub url: String, pub description: Option<String>, pub variables: Vec<ServerVariable> }
pub struct ServerVariable { pub name: String, pub default: String, pub allowed: Vec<String> }
pub struct NamedSchema { pub pointer: Pointer, pub name: String, pub schema: serde_json::Value }
pub struct SecurityRequirement { pub scheme: String, pub scopes: Vec<String> }
pub struct SecurityScheme { pub pointer: Pointer, pub name: String, pub kind: SecurityKind, pub description: Option<String> }
pub enum SecurityKind { ApiKey { location: ParameterLocation, name: String }, Basic, Bearer { format: Option<String> }, OAuth2, OpenIdConnect { url: String }, Other(String) }
pub enum Severity { Error, Warning }
pub struct Problem { pub severity: Severity, pub message: String, pub pointer: Pointer, pub line: usize, pub fix: Option<Fix> }
pub struct Fix { pub label: String, .. }
```

Lines count from 1. A document with a syntax error keeps its last good `value`, and edits other than `set_text`, `undo` and `redo` return `SpecError::Syntax` until it is fixed. `parse` and `open` accept such files too, so they can be fixed in the source view. Swagger 2 files are refused. Imported documents have no file, count as unsaved and can't be undone to an empty one. `parse_value` reads other apps' YAML with the same limits as specs.

What the app must do:

- When `save` returns `ChangedOnDisk`, offer to reload or to `overwrite`.
- Call `follow_disk` when the file may have changed. It loads the new contents as one undo step, returns `HeldBack` instead when there are unsaved edits, and fails without changing anything when the file is empty, broken or unreadable. `reload` drops the edits and accepts a broken file.
- When text was typed over a version that has since been reloaded, pass it to `set_text_over` with that version's `saved_text`, so `save` still notices the other program's change.
- Treat pointers in `Operation`, `Parameter` and `Response` as resolved: editing a shared parameter edits the component. Say so in the form.
- Debounce `set_text`. Each call reads the whole file again and is one undo step.
- Compute `problems` off the UI thread, and call `usages_of` for one schema at a time. `schema_uses` counts every schema's uses in one pass, but don't call it on every redraw.
- Append to a list with the `/-` segment.

### kitten_contract

Works on plain JSON, so it doesn't depend on `kitten_spec`. `root` is the whole document, used to follow `$ref`.

```rust
pub enum Dialect { OpenApi3_0, OpenApi3_1 }
pub struct Violation { pub instance_path: String, pub message: String }
pub fn validate(root: &Value, schema: &Value, instance: &Value, dialect: Dialect) -> Vec<Violation>;
pub fn example(root: &Value, schema: &Value, dialect: Dialect) -> Value;
pub fn request_example(root: &Value, schema: &Value, dialect: Dialect) -> Value;
pub fn type_label(root: &Value, schema: &Value) -> String;
pub struct ReceivedResponse<'a> { pub method: &'a str, pub status: u16, pub headers: &'a [(String, String)], pub body: &'a [u8] }
pub enum CheckOutcome { Passed, Failed, Skipped }
pub struct Check { pub title: String, pub outcome: CheckOutcome, pub details: Vec<String> }
pub struct ResponseReport { pub described: bool, pub checks: Vec<Check> }
pub fn check_response(root: &Value, operation: &Value, received: &ReceivedResponse, dialect: Dialect) -> ResponseReport;
```

`request_example` leaves out `readOnly` properties. Checks have a work limit but no time limit, so run them off the UI thread.

### kitten_http

```rust
pub struct HttpRequest { pub method: String, pub url: String, pub query: Vec<(String, String)>, pub headers: Vec<(String, String)>, pub body: RequestBody, pub auth: Vec<Auth>, pub options: RequestOptions }
pub enum RequestBody { Empty, Text { content_type: String, text: String }, Form(Vec<(String, String)>), Multipart(Vec<Part>), File { content_type: String, path: PathBuf } }
pub struct Part { pub name: String, pub value: PartValue }
pub enum PartValue { Text(String), File(PathBuf) }
pub enum Auth { Basic { username: Secret, password: Secret }, Bearer(Secret), Header { name: String, value: Secret }, Query { name: String, value: Secret }, Cookie { name: String, value: Secret } }
pub struct Secret(..);
pub struct RequestOptions { pub timeout: Duration, pub follow_redirects: bool, pub verify_tls: bool, pub max_body_bytes: u64 }
pub struct HttpResponse { pub status: u16, pub reason: String, pub headers: Vec<(String, String)>, pub body: Bytes, pub truncated: bool, pub elapsed: Duration, pub final_url: String }
pub struct HttpClient { .. }
impl HttpClient { pub fn new() -> Result<Self, HttpError>; pub fn send(&self, request: HttpRequest) -> PendingRequest; }
pub struct PendingRequest { .. }
impl PendingRequest { pub fn cancel_handle(&self) -> CancelHandle; }
impl Future for PendingRequest { type Output = Result<HttpResponse, HttpError>; }
pub struct CancelHandle { .. }
impl CancelHandle { pub fn cancel(&self); }
pub enum HttpError { InvalidUrl(..), InvalidMethod(..), InvalidHeaderName(..), InvalidHeaderValue(..), MissingPathValues(Vec<String>), File { .. }, Cancelled, TimedOut(..), NoConnection(..), Tls(..), Other(..) }
pub fn fill_path(template: &str, values: &[(String, String)]) -> Result<String, HttpError>;
pub fn to_curl(request: &HttpRequest) -> String;
pub fn is_credential_name(name: &str) -> bool;
```

`PendingRequest` can be awaited from any executor. `Secret` prints as `[hidden]`, and `to_curl` leaves placeholders in place of secrets. Build requests with `HttpRequest::new` and `RequestOptions::default()`.

A timeout of zero expires at once, so never use it to mean "no limit". Secrets typed straight into a path, query pair or body can't be recognized as secrets.

### kitten_storage

```rust
pub struct Storage { .. }
impl Storage {
    pub fn open() -> Result<Self, StorageError>;
    pub fn open_at(root: PathBuf, secrets: Arc<dyn SecretStore>) -> Result<Self, StorageError>;
    pub fn collections_folder(&self) -> PathBuf;
    pub fn settings(&self) -> Settings;
    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError>;
    pub fn window(&self) -> Option<WindowPlacement>;
    pub fn save_window(&self, window: &WindowPlacement) -> Result<(), StorageError>;
    pub fn recent_files(&self) -> Vec<RecentFile>;
    pub fn remember_file(&self, path: &Path, title: &str) -> Result<(), StorageError>;
    pub fn remember_name(&self, path: &Path, name: Option<&str>) -> Result<(), StorageError>;
    pub fn forget_file(&self, path: &Path) -> Result<(), StorageError>;
    pub fn history(&self, spec: &SpecKey) -> Vec<HistoryEntry>;
    pub fn add_history(&self, spec: &SpecKey, entry: HistoryEntry) -> Result<(), StorageError>;
    pub fn clear_history(&self, spec: &SpecKey) -> Result<(), StorageError>;
    pub fn layout(&self, view: &str) -> Option<serde_json::Value>;
    pub fn save_layout(&self, view: &str, layout: &serde_json::Value) -> Result<(), StorageError>;
    pub fn drafts(&self, spec: &SpecKey) -> serde_json::Value;
    pub fn save_drafts(&self, spec: &SpecKey, drafts: &serde_json::Value) -> Result<(), StorageError>;
    pub fn remember_endpoint_count(&self, path: &Path, count: u32) -> Result<(), StorageError>;
    pub fn forget_spec(&self, spec: &SpecKey) -> Result<(), StorageError>;
    pub fn save_secret(&self, key: &SecretKey, value: &str) -> Result<(), StorageError>;
    pub fn remove_secret(&self, key: &SecretKey) -> Result<(), StorageError>;
    pub fn saved_secrets(&self, spec: &SpecKey) -> Result<Vec<SecretKey>, StorageError>;
    pub fn forget_secrets(&self, spec: &SpecKey, also: &[SecretKey]) -> Result<(), StorageError>;
    pub fn secrets(&self) -> &dyn SecretStore;
}
pub struct SpecKey(..);
impl SpecKey { pub fn for_path(path: &Path) -> Self; }
pub trait SecretStore: Send + Sync { fn get(&self, key: &SecretKey) -> Result<Option<String>, StorageError>; fn set(&self, key: &SecretKey, value: &str) -> Result<(), StorageError>; fn remove(&self, key: &SecretKey) -> Result<(), StorageError>; fn persists(&self) -> bool; }
pub struct SecretKey { pub spec: SpecKey, pub scheme: String, pub field: String }
pub struct Settings { pub theme: ThemeChoice, pub interface_font: InterfaceFont, pub code_font_size: u16, pub reduce_motion: bool, pub show_mascot: bool, pub request_timeout_seconds: u64, pub follow_redirects: bool, pub verify_tls: bool, pub check_for_updates: bool }
pub enum ThemeChoice { System, Dark, Light }
pub struct WindowPlacement { pub state: WindowState, pub x: f32, pub y: f32, pub width: f32, pub height: f32, pub display: Option<Uuid> }
pub enum WindowState { Normal, Maximized, Fullscreen }
pub enum InterfaceFont { Pixel, ClearMono, System }
pub struct RecentFile { pub path: PathBuf, pub title: String, pub opened_at: jiff::Timestamp, pub endpoint_count: Option<u32>, pub name: Option<String> }
pub struct HistoryEntry { pub id: Uuid, pub sent_at: jiff::Timestamp, pub method: String, pub path: String, pub server: String, pub status: Option<u16>, pub error: Option<String>, pub elapsed_ms: u64 }
```

Data lives in the system's app data folder, or in `API_KITTEN_DATA_DIR` when it is set. Saved layouts carry a version number, and one that doesn't match is ignored.

What the app must do:

- Call the keychain only from a background thread. It can block while the system asks the user to unlock it.
- Remove secrets from server URLs and error text before saving history or drafts.
- Put the server in `SecretKey::field` when a value differs per server.
- Save and remove secrets with `save_secret` and `remove_secret`, which keep a list of their names, never their values.
  `forget_secrets` deletes everything listed plus the keys given to it. `forget_spec` clears only history and drafts.
- Test with `open_at` and `SessionStore`. `API_KITTEN_DATA_DIR` moves the files, and `API_KITTEN_SECRETS=session` keeps the app away from the keychain.

### kitten_import

```rust
pub fn find_bruno(config: &Path) -> Listing;
pub fn find_insomnia(config: &Path) -> Result<Listing, ImportError>;
impl PostmanClient {
    pub fn new(http: Arc<HttpClient>, region: PostmanRegion, key: Secret) -> Self;
    pub async fn list(&self) -> Result<Listing, ImportError>;
    pub async fn fetch(&self, uid: &str) -> Result<Loaded, ImportError>;
}
pub struct Listing { pub is_installed: bool, pub collections: Vec<Listed>, pub missing: usize }
pub struct Listed { pub name: String, pub detail: String, pub origin: Origin }
pub enum Origin { BrunoFolder(PathBuf), InsomniaData { folder: PathBuf, workspace: String }, Postman(String), File(PathBuf) }

impl Origin { pub fn folder(&self) -> Option<&Path>; }

pub fn load(origin: &Origin) -> Result<Vec<Loaded>, ImportError>;
impl Loaded {
    pub fn name(&self) -> &str;
    pub fn is_from_postman(&self) -> bool;
    pub fn convert(&self, format: Format) -> Result<Imported, ImportError>;
}
pub struct Imported { pub name: String, pub document: Document, pub report: Report }
pub struct Report { pub requests: usize, pub endpoints: usize, pub notes: Vec<Note> }
```

`config` is the folder where other apps keep their settings. Everything but `PostmanClient` blocks, so call it off the UI thread. A file can hold several collections. Notes name what was left out and never hold a secret's value.

### kitten_update

```rust
pub struct ReleaseSource { .. }
impl ReleaseSource {
    pub fn github(owner: impl Into<String>, repository: impl Into<String>) -> Self;
    pub fn fetch(&self) -> Result<Releases, UpdateError>;
}
impl Releases {
    pub fn all(&self) -> &[Release];
    pub fn update_for(&self, current: &Version) -> Option<&Release>;
}
impl Installation { pub fn detect() -> Self; }
pub fn install(source: &ReleaseSource, release: &Release, installation: &Installation, on_progress: impl Fn(f32)) -> Result<Finish, UpdateError>;
impl Finish { pub fn start(&self) -> Result<(), UpdateError>; }
```

### kitten_ui

`theme`, `text`, `pixel`, `icon`, `mascot` and one module per control. `kitten_ui::init(cx)` loads the fonts and installs the theme.

### app

What packaging and CI need from it:

- The window app id is `io.github.drew_chase.ApiKitten` in release builds and `api-kitten-dev` in debug builds.
- `api-kitten --version` prints the version and exits without opening a display.
- Release builds on Windows set `windows_subsystem = "windows"`, so no console opens.
- The Flatpak reaches files only through portals, so `save` rewrites the spec in place there.
