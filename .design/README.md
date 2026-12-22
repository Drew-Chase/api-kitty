# API Kitten design

Open [mockups/index.html](mockups/index.html) in a browser. It needs no server. The main workspace has working docking: drag any panel tab.

| Read | For |
|---|---|
| [DESIGN-SYSTEM.md](DESIGN-SYSTEM.md) | Colors, type, spacing, components, notes for GPUI |
| [DOCKING.md](DOCKING.md) | Panels, drop zones, default layouts, limits |
| [tokens.json](tokens.json) | Source of truth for color |

## Screens

Each has a dark and a light PNG in `exports/`.

| # | Screen | What to look at |
|---|---|---|
| 01 | Welcome | Open, create, recent files, drop a file |
| 02 | Main workspace | Request and response side by side, history below |
| 02b | Main workspace, clear font | The same screen with the accessible font setting |
| 03 | Endpoint editor | A form, with the YAML it writes beside it |
| 04 | Schema editor | Properties, `$ref` links, where a schema is used |
| 05 | Source view | YAML and form together, with problems and fixes |
| 06 | Servers and auth | What goes in the spec and what stays local |
| 07 | Docking | Drop preview while dragging a tab |
| 08 | Response states | Before sending, sending, success, two kinds of error, no connection |
| 09 | Command palette, settings, unsaved changes | Overlays |
| 10 | Component sheet | Controls and their states |

## Decisions

1. **Pixel art frames the work and stays out of it.** Borders, icons, buttons, headings and the mascot are pixel art. URLs, JSON, YAML and tables use JetBrains Mono.
2. **Teal and nose pink.** Postman is orange, Insomnia purple and Bruno yellow. Teal means "act" or "selected". Pink means "focus", "unsaved" or "local only".
3. **The spec is the document.** Endpoints are grouped by OpenAPI tag, and there is no separate collection format.
4. **The user can always tell what gets saved.** "In spec" and "Local only" labels mark the difference. Only "Save as example" puts a response into the file.
5. **Errors are compared with the spec.** A 409 the spec describes looks different from a 500 it doesn't.
6. **The kitten reacts but never covers data.** It appears in empty panels and the status bar, and can be turned off.
7. **The pixel font is a choice.** Pixelify Sans is the default, but its rounded capital B and C can be mistaken at small sizes. Settings > Appearance offers two clearer interface fonts.

## References

- [Postman workspace](https://mobbin.com/screens/0a0eeee4-dfe1-4bc1-ab51-6537f692ff1f): method, URL and Send bar
- [Retool query editor](https://mobbin.com/screens/0c7d9c58-776d-4450-8942-ec394b2ead08): schema beside the request
- [GitBook API reference](https://mobbin.com/screens/5f15798e-7b7e-43f2-9a66-740564ad9a26): type and limits beside each parameter
- [Mercury](https://mobbin.com/screens/044b6bf2-a7b1-431b-9e09-3b16494c687f) and [Relevance AI](https://mobbin.com/screens/c200f5d9-67c3-4302-94ee-86d592b7df24): pixel art kept apart from working text
- [Insomnia's design documentation](https://developer.konghq.com/insomnia/design/) and [Bruno's OpenAPI documentation](https://docs.usebruno.com/open-api/createOAS): text descriptions only. The Mobbin searches returned no screens for either app.

## Open questions

- OpenAPI 3.0 only, or 3.1 as well?
- Does saving keep YAML comments and key order? The source view assumes it does, which limits the choice of parser.
- Where are secrets stored? Windows Credential Manager is one option.
- Which platforms besides Windows?

## Tools

Node 22 or later, no packages to install.

```
node .design/tools/build.mjs    # tokens.json and art.mjs -> CSS, SVGs, pages; checks contrast
node .design/tools/check.mjs    # script errors, clipping, stray colors, docking
node .design/tools/export.mjs   # PNGs of every screen
node .design/tools/serve.mjs    # optional preview at http://localhost:4173
```

Edit `tokens.json`, `tools/art.mjs`, `tools/screens.mjs` and the files directly in `mockups/` that end in `.css` or `.js`. The rest of `mockups/`, the SVGs and `exports/` are generated.

Fonts are under the SIL Open Font License. The license files are in `assets/fonts/`.
