# kitten_spec

The document model. The text is the source of truth, and every edit is a text edit.

## How an edit works

1. `syntax` reads the text into a tree of nodes that know their byte ranges, and into a `serde_json::Value`.
2. `edit` turns the wanted change into the smallest set of replacements in the text.
3. The new text is read again and its value compared with the wanted value. If they differ, one more careful attempt is made (no literal blocks, final line break kept). If that differs too, the document stays as it was and `SpecError::UnsafeEdit` is returned.

Setting an object or a list compares it with the current one and only touches what differs. The differences are written together and checked once. When they get in each other's way, that attempt is dropped and they are written and checked one at a time. Reordering keys rewrites that object, which loses the comments inside it.

## Choices worth knowing

- Missing parents are created as objects, because keys such as `200` look like indexes. Use `-` to append to a list or to create one.
- Values shared through a YAML anchor are never edited through the form, because that would change other places too. `rename_schema` is the exception: every place that shares the value refers to the same schema.
- `<<` merge keys are expanded in the value. Setting an inherited key writes an override.
- A comment directly above an entry, at the same indentation, belongs to it and is removed or moved with it. New entries go above it. A comment between a key and the value below it stays when the value changes. The comment at the top of the file is kept.
- `.inf` and `.nan` are read as text, because JSON has no such numbers.
- Repeated keys are a syntax error, since an edit couldn't tell which one was meant.
- Nesting is limited to 128 levels, alias expansion to about a million characters and values, files to 64 MB, and undo to 1,000 steps or 32 MB.

## Saving

`save` writes a temporary file beside the spec and renames it into place. Some folders refuse new files, such as those a Flatpak reaches through portals. There the file is rewritten in place, and its old contents are put back if that fails. Only a crash or power cut during that rewrite can leave it incomplete.

`save` refuses to replace a file that another program has changed. `overwrite` replaces it anyway.
