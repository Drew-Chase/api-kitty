# GPUI look test

A throwaway app that checks whether GPUI and `gpui-kit` can draw the design in
[`.design`](../../.design/README.md): notched corners, custom tabs and drop previews,
docking, the font setting and both themes. It is not app code and nothing should
depend on it.

| File | What it does |
|---|---|
| `src/look.rs` | Reads colors, fonts and icons from `.design`; draws pixel boxes, sprites and text |
| `src/skin.rs` | Tabs, split grips, drop preview and drag ghost over the `gpui-kit` dock |
| `src/panels.rs` | Sample panels. "Send (n)" counts clicks, to show that state survives a move |
| `src/main.rs` | Window, buttons for theme, font, save, restore and reset, and window-edge docking |

## Running it

From this folder:

```sh
cargo run
```

The first build compiles all of GPUI, so it is slow. To drive the real window from a
script, without moving the mouse, use the `driver` feature in a debug build. In a POSIX
shell such as Git Bash:

```sh
printf 'wait 500\nclick id:font\nscreenshot target/shot.png\nquit\n' \
  | GPUI_KIT_DRIVER=stdin GPUI_KIT_DRIVER_SIZE=1280x800 cargo run --features driver
```

Commands go one per line: `click id:theme`, `drag A to B`, `move`, `down`, `up`, `key`,
`type`, `wait <ms>`, `resize w h`, `screenshot <path>`, `quit`. Each gets a JSON reply.
Ids: `theme`, `font`, `save`, `restore`, `reset`, `send-book`, `send-cat`,
`tab-<panel>` and `zoom-<panel>`, where the panels are `endpoints`, `book`, `cat`,
`response`, `docs` and `history`.

### On Linux

`screenshot` fails: GPUI has no `render_to_image` for Linux windows, although the
`gpui-kit` docs say it does. The rest of the driver works. The window class is
`api-kitten-dev`, so a window manager rule can float it.

To test without a visible window, and without the real mouse getting in the way, run
the app in a headless `gamescope` with `WAYLAND_DISPLAY` unset inside it and
`ENABLE_GAMESCOPE_WSI=0`. Capture the window with ImageMagick's `import` on that
`DISPLAY`. `GPUI_X11_SCALE_FACTOR=1.5` sets the display scaling.

## Results

Dragging was tested on 2026-12-22 on Linux, by script, at 1280x800. Most of it ran on
the X11 backend in headless `gamescope`; the first drop tests ran on Wayland. The
fixes below have not been run on Windows yet.

- [x] Corners, icons and fonts match `.design/exports` in both themes, except bold text on Linux (see below)
- [x] Theme switching, and all three interface fonts
- [x] Digits stay in JetBrains Mono with the pixel font
- [x] Dragging a tab: split on each side, add as tab, reorder both ways
- [x] The drop preview lines up with where the panel lands, after a fix
- [x] Docking to the left, right and bottom window edges
- [x] "Send (n)" keeps its count after a move and after restore
- [x] Save, reset, restore and zoom. Restore brings back the exact sizes and tab order
- [x] Resizing down to the minimum panel size, with one library problem (see below)
- [x] Sharp pixels at 125% and 150%. At 125% a 2px line is 2 or 3 screen pixels, so slightly uneven but not blurry

### What the app has to do itself

The test now does all of these.

- **Draw the preview over the whole group.** The dock's own bounds leave out the tab
  bar, and its content area clips, so the preview is drawn with `deferred`.
- **Cancel a drag on Esc.** Neither GPUI nor the dock does it. Use
  `cx.intercept_keystrokes` with `cx.stop_active_drag`.
- **Dock to window edges**, including the preview. The dock rescales a size passed to
  `InsertTarget::Split` (300px became 243px), so set the shares afterwards with
  `set_split_sizes`.
- **Scroll the tab bar**, or many tabs push the panel's buttons out of view. The active
  tab is not scrolled into view yet.

### Problems left

- **Bold text on Linux.** GPUI draws variable fonts at their default weight there, so
  method labels and status codes are too thin. Both design fonts are variable. Shipping
  separate font files for the bold weights should fix it. Not tried.
- **Minimum size of nested splits.** The dock enforces 100px for each panel, but not for
  a split holding several. Dragging a divider all the way can push a panel out of the
  window. The size is fixed, so the design's 200x90 also needs our own handling.
- **Drop zones** are the outer 35%, not the design's 25%, and left and right win over
  top and bottom in the corners. Changing that means handling the drop ourselves.
- **Drop zone markers** are plain squares here. The mockup shows the direction in each.

## Other notes on gpui-kit 1.1

- The base dock paints nothing itself. `DockAreaRenderer` and `TabGroupRenderer` supply
  the whole appearance, including the tab bar and drop preview.
- Layouts save and restore with `area.dump` and `area.load`, and every panel type needs
  `register_panel`. `DockEvent::LayoutChanged` fires on changes.

**Decision (2026-12-22):** `gpui-kit` is confirmed. Nothing left blocks the design. Its code editor has
not been tested.
