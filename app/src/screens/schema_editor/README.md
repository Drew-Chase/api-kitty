# Schema editor

Three panels share the schema that is selected in the open spec: the list of schemas, the
schema itself, and an example of it.

| Part | What it does |
| --- | --- |
| `list.rs` | Search, add, rename and delete schemas |
| `panel.rs`, `panel/` | The header, the property rows and what is selected in them |
| `details.rs`, `details/` | The form for one schema or property |
| `usages.rs`, `usage_list.rs` | Where the selected schema is used |
| `example.rs`, `examples.rs` | The example panel, and choosing and checking an example |
| `edit.rs`, `edit/` | Every change to the spec, as plain functions without any UI |
| `model.rs`, `model/` | Reading a schema: its type, its rows, its summary |

## Why it works this way

- **An edit carries the value the person saw.** The spec can change in the source view while
  a field is being filled in. Each edit compares what the person saw with what is there now, and is
  refused if they differ. A refused field is only written again after Enter, so leaving the
  field can't overwrite the other change by accident.
- **A field is written only if its text differs from what was shown.** Moving the focus
  through the form never touches the file.
- **Edits check everything before they change anything.** A refusal must not leave half an
  edit behind, because the document keeps whatever was changed.
- **Choosing another row waits for a running edit.** Otherwise a rename could finish after its
  form is gone, and the selection would point at the old name.
- **Changing a type removes only the rules that can't apply any more.** Unknown fields and
  `x-` fields always stay.
- **Links are shown but never followed inside the rows.** The rows end at a `$ref`, so a
  circular schema can't loop.
- **Uses are counted in the background, after a short pause.** One pass over the spec counts
  them for every schema. The places are listed only for the selected one.
- **The dialogs focus the list before they open**, because a dialog gives the focus back to
  whatever had it. After adding a property the keyboard then continues on its row.
