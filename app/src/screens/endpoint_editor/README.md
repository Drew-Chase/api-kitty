# Endpoint editor

The form for one endpoint, and the preview of what it writes. Both read the spec again
after every change. Neither keeps its own copy of the endpoint.

- **Finding places.** An edit runs later, on another thread, so a stored position could
  point at something else by then. `place.rs` finds the parameter or response again by
  name inside each edit.
- **Never overwriting.** Every edit carries the value the form last saw. If the spec has
  something else, nothing is written, and the field offers both values.
- **When text is written.** Summaries and descriptions are written on Enter, on leaving
  the field, and after a short pause, so a crash loses little. Each pause is its own undo
  step. Paths, parameter names and statuses wait for Enter or leaving, because half a
  name would rename things.
- **Shared components.** The form edits the component itself and says so. In OpenAPI 3.1
  a summary or description written beside the `$ref` is edited there instead.
- **Path-level parameters.** They are listed with the endpoint's own, except those the
  endpoint replaces. An endpoint moved to a new path takes them along. One moved to a path
  that is already in the spec leaves them behind, and the form says so.
- **Changing a type.** Limits such as `enum` or `minLength` stay, because removing them
  silently would lose work.
- **Preview line numbers.** They are the numbers in the file. They skip the path's other
  methods, and start at 1 only when showing the other format.
