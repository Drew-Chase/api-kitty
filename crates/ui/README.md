# kitten_ui

The controls, colors, fonts and dock skin of API Kitten. Screens use these instead of drawing pixels.
The look comes from [the design system](../../.design/DESIGN-SYSTEM.md).

See everything at once with `cargo run -p kitten_ui --example gallery`.

## Starting up

```rust
gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(|cx| {
    gpui_kit::init(cx);
    kitten_ui::init(cx);
    Theme::update(cx, |theme| theme.appearance = Appearance::Light);
});
```

`gpui_kit::init` has to come first. Open windows with `gpui_kit::open_window`, which makes Tab and Shift+Tab
work.

```rust
use kitten_ui::prelude::*;
```

Two rules hold everywhere:

- **Ids.** Controls that react to input take an id first. It must be unique among its siblings. Give a list
  item its own `div().id(..)` parent or a tuple id such as `("send", index)`.
- **Handlers.** They all look like `Fn(&Event, &mut Window, &mut App)`, so `cx.listener(..)` fits everywhere.
  Clicks pass `&ClickEvent`, checkboxes and switches `&bool` (the new value), choices `&usize`, and menu picks
  and closing `&()`.

Controls don't keep their own value. Pass the current one in each render and change it in the handler.

## theme

```rust
let colors = cx.colors();
div().bg(colors.panel).text_color(colors.text);

Theme::update(cx, |theme| {
    theme.appearance = Appearance::Dark;
    theme.interface_font = InterfaceFont::ClearMono;
    theme.code_size = 14.;
    theme.reduce_motion = true;
    theme.show_mascot = false;
});
```

`Colors` has one field per color in `.design/tokens.json`, which is embedded. `Theme::update` also restyles
gpui-component and redraws every window.

## text

```rust
heading("No endpoint open")
subheading("Request")
label("Name").color(cx.colors().muted)
code("/orders/{orderId}").truncate()
note("Not in the spec").wrap()
code("201").bold()
```

| Function | Used for |
|---|---|
| `display` | 40px titles |
| `heading` | 22px titles |
| `subheading` | Controls, tabs and section titles in the interface font |
| `label` | Small labels in the interface font |
| `code` | 13px monospace, for all data |
| `note` | 12px monospace, for details |

Text takes the color of its parent unless `.color(..)` is set. It stays on one line unless `.truncate()` or
`.wrap()` is set, and those two need a parent with a width (`flex_1().min_w_0()`).

## pixel, layout and scroll

```rust
div().pixel_box(PixelBox::panel(cx))
div().pixel_box(PixelBox::new(colors.raised, colors.accent).raised(colors.border))
div().line_below(cx)

column().child(line().child(code("a")).child(spacer()).child(code("b")))
section("Headers", cx).child(..)
card(cx).child(..)
toolbar().child(..)
Notice::new(Icon::Warn, "The body does not match the schema")
Notice::local_only("Values you enter here never go into the spec").trailing(button)

scroll::vertical("list").size_full().child(..)
```

`pixel_box` draws behind the children, so call it before adding them. It needs 2px of room on each side.

## icon and mascot

```rust
icon(Icon::Send)
icon(Icon::Warn).color(colors.client).scale(2)
mascot(Mascot::Offline).scale(8)
Mascot::for_status(404)
logo().scale(2)
```

There is one `Icon` variant for each file in `.design/assets/icons`. The mascot follows the theme, and draws
nothing when `show_mascot` is off.

## button, toggle, segmented, tabs

```rust
Button::new("send", "Send").primary().icon(Icon::Send).shortcut("Ctrl+Enter")
    .disabled(!ready).on_click(cx.listener(|view, _, window, cx| view.send(window, cx)))
Button::new("delete", "Delete").danger()
IconButton::new("remove", Icon::Trash, "Remove header").on_click(..)

Checkbox::new("follow", self.follow).label("Follow redirects")
    .on_change(cx.listener(|view, on: &bool, _, cx| { view.follow = *on; cx.notify(); }))
Switch::new("motion", on).label("Reduce motion").on_change(..)

SegmentedControl::new("theme", "Theme", Some(0)).choice("Dark").choice("Light")
    .on_select(cx.listener(|view, index: &usize, _, cx| ..))

Tabs::new("parts", self.part).tab("Params").tab(Tab::new("Headers").count(3)).on_select(..)
```

The label of an `IconButton` is its tooltip and accessible name. Tabs and segmented controls are one Tab stop,
and the arrow keys move inside them.

## chip, method, status

```rust
Chip::in_spec()
Chip::local_only()
Chip::new("string")
Chip::new("pets").on_remove("remove-pets", handler)
required_mark(cx)
MethodLabel::new("get").in_column()
StatusLabel::new(201).reason("Created")
method_color("POST", cx.colors())
```

`method_color` and `status_color` are in their modules. Status text may be a wildcard such as `4XX`.

## text_field

Create the state once and keep it in the view:

```rust
let name = text_state("", "Header name", window, cx);
let token = password_state("", "Not set", window, cx);
cx.subscribe_in(&name, window, |view, state, event: &InputEvent, window, cx| ..)
```

```rust
TextField::new(&self.name).accessible_label("Header name").icon(Icon::Search).invalid(self.name_is_wrong)
TextField::new(&self.token).password()
TextField::new(&self.cell).bare()
Field::new("Name", TextField::new(&self.name)).hint("Shown in docs").error(self.name_error.clone())
```

`InputEvent` and `InputState` come from `gpui_kit::component::input`. `.password()` adds a Show/Hide button.
`.bare()` leaves out the box, for table cells.

## code_editor and text_view

```rust
let source = editor_state(CodeLanguage::Yaml, text, window, cx);
CodeEditor::new(&source).read_only(true)

let marks = LineMarks::new(&source, cx);
marks.set(&[12, 40], Some(3), cx);
```

`LineMarks` colors problem lines and the current line. Line numbers start at 1.

For large bodies use the view that only draws visible lines. `TextDocument::new` can run on a background thread:

```rust
let document = cx.background_executor().spawn(async move { TextDocument::new(body, CodeLanguage::Json) });
let view = cx.new(|cx| TextView::new(document, cx));
view.update(cx, |view, cx| view.set_document(document, cx));
```

Clicking selects a line, Shift+click a range, and Ctrl+C copies it. Lines over 400 bytes continue on
unnumbered rows. Only JSON is highlighted here.

## select and menu

```rust
Select::new("server", "Server", Some(self.server)).options(names).icon(Icon::Globe)
    .width(px(220.)).on_select(cx.listener(|view, index: &usize, _, cx| ..))

MenuBar::new("menus").menu(
    "File",
    Menu::new()
        .item(MenuItem::new("Open").shortcut("Ctrl+O").on_select(|_, window, cx| ..))
        .separator()
        .item(MenuItem::new("Delete").icon(Icon::Trash).danger().on_select(..)),
)
MenuButton::icon("more", Icon::More, "More").menu(..)

ContextMenu::new("endpoint-menu", |window, cx| Menu::new().item(..)).child(row)
```

While one menu of a `MenuBar` is open, moving the mouse over another title opens that one instead.

An item without `on_select` is shown as disabled. The context menu opens with the right mouse button, the menu
key or Shift+F10.

## row, table, key_value

```rust
BranchRow::new("orders", "Orders", open).count(4).on_toggle(..)
Row::tree("list-orders", 1).selected(true).child(MethodLabel::new("GET").in_column())
    .child(code("/orders").truncate()).trailing(unsaved_marker(cx)).on_click(..)
Row::new("command").highlighted(true).child(..)

let columns: Rc<[Column]> = [Column::share("Name", 2.), Column::fixed("Status", 80.)].into();
TableHeader::new(columns.clone())
TableRow::new("row-1", columns).cell(code("limit")).cell(StatusLabel::new(200)).selected(true).on_click(..)

KeyValueHeader
KeyValueRow::new("limit", "limit", TextField::new(&limit).bare())
    .kind("integer").note("How many to return").required(true)
    .enabled(on).on_enable(..).on_remove(..)
KeyValueRow::editable("header-3", TextField::new(&name).bare(), TextField::new(&value).bare())
```

`Row::new` is 34px high for lists, `Row::tree` 26px for trees.

## dialog and toast

```rust
.when(self.dialog_open, |root| root.child(
    Dialog::new("add-server", "Add server").width(480.)
        .on_close(cx.listener(|view, _, _, cx| ..))
        .child(section("Address", cx).child(..))
        .footer(spacer())
        .footer(Button::new("add", "Add").primary()),
))

toast::show(Toast::success("Saved"), cx);
toast::show(Toast::error("Could not save the file"), cx);
root.child(toast::layer(cx))
```

A dialog is open while it is rendered. It takes the focus, keeps Tab inside, calls `on_close` on Esc, and gives
the focus back afterwards. `.without_header()` is for the command palette. Put `toast::layer(cx)` in the root
view once. Errors stay until closed, and others go after 5 seconds.

## progress, empty_state, tooltip

```rust
StepProgress::new("sending")
StepProgress::new("upload").fraction(0.4)

EmptyState::new(Mascot::Idle, "No spec open").message("Open an OpenAPI file to start")
    .action(Button::new("open", "Open").primary())

div().id("path").tooltip(tooltip("Copy path"))
```

## frame

```rust
frame::root(cx)
    .child(frame::title_bar(cx).child(logo()).child(spacer()).child(WindowButtons::new(..)))
    .child(frame::body()
        .child(frame::rail(cx).child(RailButton::new("endpoints", Icon::Link, "Endpoints").selected(true)))
        .child(div().flex_1().min_w_0().child(self.stage.clone())))
    .child(frame::status_bar(cx).child(note("Saved")))
    .child(toast::layer(cx))
```

`frame::root` sets the background and default font. Every window needs it.

`WindowButtons` draws minimize, maximize (or restore) and close. Leave out what the system can't do with
`can_minimize(false)` and `can_maximize(false)`.

A `RailButton` shows its label as a tooltip to its right as soon as the pointer is over it, also while it is disabled.

## dock

A panel implements gpui-base's `Panel`, plus `PanelFace` for its tab:

```rust
impl PanelFace for RequestPanel {
    fn title(&self, _: &App) -> SharedString { self.path.clone() }
    fn mark(&self, _: &App) -> Option<PanelMark> { Some(PanelMark::Method("GET".into())) }
    fn is_dirty(&self, _: &App) -> bool { self.changed }
    fn has_close_button(&self, _: &App) -> bool { true }
    fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool { !self.changed }
}

dock::register_face::<RequestPanel>(cx);
let area = dock::dock_area("endpoints", Some(1), TabMenus::new(), window, cx);
let stage = cx.new(|cx| DockStage::new(area.clone(), cx));
```

Register each panel type once at startup, or its tab shows `panel_name`. Render the stage, not the area: it adds
docking to window edges and Esc to cancel a drag. `may_close` can return `false` and open a dialog instead.
Set up, save and restore layouts through the `DockArea` itself.

Notify the area when a title or the unsaved state changes, because the tab is drawn by its group:
`area.update(cx, |_, cx| cx.notify())`.

The menu at the end of each tab bar can zoom, split and dock to an edge, so everything works without dragging.
A right-click on a tab, or the Menu key while it has the focus, opens the same menu for that tab.

The app decides what can be hidden and what else the menus list, through `TabMenus`:

```rust
TabMenus::new()
    .hide(|panel, cx| can_hide(panel, cx).then(|| hide_it(panel)))
    .more(|cx| Menu::new().heading("Panels").items(panel_items(cx)))
```

A tab whose panel can be hidden gets a "Hide" button, shown while the tab is active or under the pointer, a "Hide"
item in both menus, and hides on a middle click.
Double-clicking a tab zooms, and clicking it with the middle button closes it.

## Fonts and bold text

The fonts in `.design/fonts` are variable fonts. On Linux, GPUI draws those at their default weight only.
There, bold text is drawn twice with a small shift. To use static fonts later, change `FILES` and
`DRAWS_ONLY_DEFAULT_WEIGHT` in `src/fonts.rs`, which is the only place that knows about this.
