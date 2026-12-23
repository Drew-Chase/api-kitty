# Shell

The window frame, the dock layouts and the dialogs that sit above them.

## Closing without losing edits

- Closing the window never closes it directly. The close handler asks the workspace to
  quit and refuses the close, so every route ends in the same question.
- Form fields write their text when they lose focus. Before a save, close or quit, the
  shell takes the focus away, draws once so the fields notice, gives the focus back, and
  only then runs the command. This is deferred because drawing inside an event handler
  is not allowed.

## The window frame

- `src/window_frame.rs` decides who draws the title bar and its buttons. By default the app does. The "Use the system
  window frame" setting hands it to the system.
- On Linux the setting changes an open window. Windows and macOS fix the frame when a window is created, so there it
  changes the next time the app opens.
- On Linux, minimize and maximize show only if the system says it can do them. Wayland compositors say so for each
  window (`wm_capabilities`), and X11 window managers list it on the root window (`_NET_SUPPORTED`). Nothing looks at
  the name of the desktop. A system that says nothing gets every button. Hyprland reports maximize but not minimize.
- Some compositors, such as Hyprland, claim to draw the frame even when asked not to, and then draw no buttons. So the
  app keeps its buttons unless the setting is on. With the setting on, the app still draws them if the system can't.
- On macOS the traffic lights sit inside the title bar and the logo starts to their right. That space closes up in
  full screen and with the system frame.

## Size and position

- `src/window_placement.rs` saves `window.json` half a second after the window last moved or changed size, and again
  when the app quits. For a maximized or full screen window it holds the size to go back to.
- GPUI positions are relative to a display on some systems, so the display is saved too. If that display is gone, or the
  middle of the window would be outside it, the window opens in the middle of a display with the size it had.
- On Windows a minimized window no longer says that it was maximized, so nothing is saved while it is minimized.
- macOS reports a zoomed window as an ordinary one that fills the screen. Wayland doesn't let an app choose its position.

## Updating

- The app looks for releases when it starts and every six hours, unless "Check automatically" is off in the releases
  window. A failed check stays quiet and shows only in that window.
- "Update Available" downloads and installs, then restarts through the same question about unsaved edits as quitting.
  Choosing to keep editing leaves a "Restart to Update" button.
- Quitting by hand never starts the new version. Only the restart does.
- `API_KITTEN_RELEASES` points debug builds at another release server for testing. Release builds ignore it.

## Docking

- Panels are created once and shared by the views. Views are built when first shown, but
  the source and form panels exist from the start.
- Request tabs are added and removed one at a time. Rebuilding the whole dock would reset
  scroll positions and open menus, so that only happens for panel toggles, a reset, and
  when the last request tab closes.
- A saved layout holds the operation of each request tab and the spec it belonged to.
  Those tabs reopen only for the same spec, and only if the operation still exists.
  Anything else in the file that does not fit the view means the default layout is used.

## Hiding and showing panels

- Every view has panels it cannot lose (the request tabs, the endpoint editor, the schema, the source, the servers).
  Everything else can be hidden: the five tool panels in any view, and each view's own second panel.
- There are four ways to hide or show a panel, and they all end in the workbench: the button on the tab, a right-click
  on the tab, the menu at the end of the tab bar, and the View menu. The panel lists in those menus are the same list.
- A tick in the list means the panel has a tab in this view, even when another tab is in front of it. Choosing a
  ticked panel hides it. The shortcuts differ on purpose: they bring a panel that is behind another to the front
  first, and hide it only when it is already in front.
- The first time a panel is hidden from its tab, a toast says how to get it back.
- Tab menus change the layout one step later, because the dock that drew the menu is rebuilt by the change.

## Focus

GPUI sends an action with nothing focused to the root of the window, above the shell. The
shell therefore takes the focus back whenever it is lost, and when an overlay closes.
