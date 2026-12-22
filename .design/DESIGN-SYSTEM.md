# Design system

Color values live in [tokens.json](tokens.json). This page says how to use them.

## Color

| Token | Use |
|---|---|
| `bg` | Window background, visible between panels |
| `panel` | Panel surfaces |
| `raised` | Title bar, tab bars, status bar, buttons, chips |
| `sunken` | Inputs and code |
| `hover`, `selected` | Row and tab states |
| `border` | Panel edges and dividers. Decorative, so not held to 3:1 |
| `control` | Edges of inputs and buttons. At least 3:1 |
| `text`, `muted` | Primary and secondary text |
| `primary`, `primaryShade`, `onPrimary` | The main action, active tab and selection marker |
| `accent`, `accentSoft`, `onAccent` | Focus ring, unsaved marker, "Local only" |
| `get` `post` `put` `patch` `delete` | Methods, always with the method name |
| `ok` `redirect` `client` `server` | 2xx, 3xx, 4xx and 5xx, always with the status code |
| `syn*` | Syntax colors, on `sunken` only |
| `cat*` | Logo and mascot only |

`build.mjs` checks 84 color pairs in each theme. Text is at least 4.5:1, control edges and focus rings at least 3:1. Use one main (`primary`) button per panel.

## Type

| Style | Font | Size/line |
|---|---|---|
| Display | Pixelify Sans 500 | 40/44 |
| Heading | Pixelify Sans 500 | 22/28 |
| Subheading, tab, button, menu | Pixelify Sans 500 | 16/20 |
| Field label, table header | Pixelify Sans 500 | 14/20, the minimum |
| Code, data, body | JetBrains Mono 400 | 13/20 |
| Notes, status bar | JetBrains Mono 400 | 12/20 |

### Interface font setting

Settings > Appearance > Interface font replaces Pixelify Sans everywhere at once. Each option is shown in its own font. It is stored in local app data.

| Option | Font | Buttons and tabs | Labels |
|---|---|---|---|
| Pixel (default) | Pixelify Sans | 16 | 14 |
| Clear mono | JetBrains Mono | 13 | 12 |
| System | The operating system's font | 14 | 13 |

Headings keep their size. Icons, borders, the mascot, and code and data text don't change.

**Digits never use Pixelify Sans.** Its 5 reads as S, so "500" looks like "S00". The CSS leaves digits out of the font's range so they fall through to JetBrains Mono. GPUI will need separate text runs, or a copy of the font without digits. The font license has naming rules for modified copies.

Status codes, URLs, names from the spec and anything a user might copy are always JetBrains Mono.

## Shape

- 4px spacing unit, 2px strokes.
- **Pixel box:** four 2px bars, one per side, that stop short of the corners. The missing corner pixels make the notch. Nothing is rounded.
- **Raised button:** a pixel box with a 2px darker strip inside the bottom edge. Pressed moves the strip to the top and the label down 2px.
- **Overlay shadow:** solid, offset 6px right and 8px down, no blur.
- **Focus ring:** 2px `accent`, 3px outside the control. Inside the edge for tabs and rows.

| Part | Size |
|---|---|
| Control height | 28 |
| Panel tab bar | 34 |
| Title bar, status bar, rail | 40, 28, 52 |
| Tree row, table row | 26, 34 or more |

## Icons and mascot

- Icons are 8x8 grids shown at 16x16, so each stroke is 2px. They take the text color. Scale only by whole numbers.
- The logo is a 16x16 face. Mascot states are 22x16, which leaves room for a mark beside the ear.
- `app-icon.svg` is the face on a teal tile, for the taskbar and installer. `logo-mono.svg` is one color.

| State | Shown when |
|---|---|
| `idle` | Nothing sent yet, or no news |
| `sending` | A request is in flight |
| `success` | 2xx |
| `client` | 4xx, spec problems, a question for the user |
| `server` | 5xx |
| `offline` | No connection |

## Motion

Only the sending bar moves, in steps rather than smoothly. "Reduce motion" and the system setting stop it.

## Words

Buttons say what they do: "Save as example", "Discard changes". Errors say what happened and what to try next. Kitten jokes are for empty states and never for error details.

## Notes for GPUI

These are expectations to confirm in a small spike. None has been tested in GPUI yet.

- Draw the pixel box as filled rectangles instead of a rounded border.
- Round panel positions to whole device pixels so 2px strokes stay sharp at 125% and 150% scaling. The mockups were only checked at 100%.
- Render icons and the mascot at whole-number scales without smoothing.
- Load `tokens.json` into one theme type, and check that code editor syntax colors can come from it.
