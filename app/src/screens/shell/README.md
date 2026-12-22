# Shell

The window frame, the dock layouts and the dialogs that sit above them.

## Closing without losing edits

- Closing the window never closes it directly. The close handler asks the workspace to
  quit and refuses the close, so every route ends in the same question.
- Form fields write their text when they lose focus. Before a save, close or quit, the
  shell takes the focus away, draws once so the fields notice, gives the focus back, and
  only then runs the command. This is deferred because drawing inside an event handler
  is not allowed.

## Docking

- Panels are created once and shared by the views. Views are built when first shown, but
  the source and form panels exist from the start.
- Request tabs are added and removed one at a time. Rebuilding the whole dock would reset
  scroll positions and open menus, so that only happens for panel toggles, a reset, and
  when the last request tab closes.
- A saved layout holds the operation of each request tab and the spec it belonged to.
  Those tabs reopen only for the same spec, and only if the operation still exists.
  Anything else in the file that does not fit the view means the default layout is used.

## Focus

GPUI sends an action with nothing focused to the root of the window, above the shell. The
shell therefore takes the focus back whenever it is lost, and when an overlay closes.
