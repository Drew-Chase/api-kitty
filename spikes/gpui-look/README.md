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

## Found by reading the gpui-kit 1.1 source

Not yet confirmed by running it.

- The base dock paints nothing itself. `DockAreaRenderer` and `TabGroupRenderer` supply
  the whole appearance, including the tab bar and drop preview.
- Dropping on a panel's edge does split it. The zones are the outer 35%, with left and
  right tested before top and bottom. The mockup uses the nearest edge within 25%.
- Dropping in the center adds a tab.
- The minimum panel size is 100px (`PANEL_MIN_SIZE`). The mockup uses 200x90.
- There is no docking to the window edge. The app has to add it with `area.move_panel`
  and `InsertTarget::Split` on the root node.
- Layouts save and restore with `area.dump` and `area.load`, and every panel type needs
  `register_panel`. `DockEvent::LayoutChanged` fires on changes.

## Still to check

As of 2026-12-22 the app compiles and runs on Windows at 100% scaling. Two screenshots
were looked at: dark with the pixel font, and light with the clear mono font. Notched
corners, tabs, icons, split grips and both themes drew as designed. Nothing below has
been tested by dragging yet.

- [ ] Side-by-side comparison: corners, icons and fonts match `.design/exports` in both themes
- [x] Theme switching, and font switching from pixel to clear mono
- [ ] The system font, and digits staying in JetBrains Mono with the pixel font
- [ ] Dragging a tab: split on each side, add as tab, reorder
- [ ] The drop preview lines up with where the panel lands
- [ ] Docking to the left, right and bottom window edges
- [ ] "Send (n)" keeps its count after a move and after restore
- [ ] Save, reset, restore and zoom
- [ ] Resizing down to the minimum panel size
- [ ] Sharp pixels at display scaling other than 100%

When this is done: record the results here, update "To confirm in GPUI" in
[`DOCKING.md`](../../.design/DOCKING.md), and decide whether `gpui-kit` is confirmed.
