# Source view

`SourcePanel` edits the text of the active spec, and `FormPanel` edits whatever the cursor is in.

## One editor per document

Each document keeps its own editor, so switching documents keeps the cursor and scroll position, and a
keystroke can never reach the wrong document. Every change goes to `type_source` at once. Saving and closing
apply it first.

## Changes from elsewhere

`Changed(Source)` is the user's own typing and is ignored. For other origins the editor takes the new text,
unless more typing is waiting. The cursor stays on its text and the view stays on its lines. After undo and
redo the cursor goes to what changed.

A view that opens while typing is still waiting asks the document to apply it, then takes the result.

## Undo and redo

The document's history is the only one. In the source view, Ctrl+Z, Ctrl+Y and the editor's menu go to
`undo` and `redo`, so typing and form edits undo in the order they were made. One pause in typing is one step.

The editor's own history isn't used, because it knows nothing of form edits and fixes. Mixing the two would
replay positions in text that has since changed, or undo the same thing twice. The search box inside the
editor keeps its own undo.

## Line endings

A file with only Windows line endings is shown with plain ones and written back with its own, so that Enter
and pasted text don't mix the two. A file that already mixes them is passed through unchanged.

## Format

Only JSON is laid out again, without touching any value. YAML keeps the writer's layout and comments, so the
button is off there.

## Places

`SourceMemory` remembers the cursor line of each document and any place asked for with `reveal`, including
before the source view exists. It starts with the first of the source, form or problems panels.

## Form

A field is written when it loses focus, on Enter, after a pause, and before saving, closing, quitting or
sending. Only a changed field is written. Emptying an optional field removes it. While the spec has a syntax
error the form shows the last good content and is turned off.
