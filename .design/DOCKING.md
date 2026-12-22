# Docking

Every panel can be moved. A layout is a tree with two node kinds, matching what [gpui-kit's dock](https://gpui-kit.com/component/dock/) documents:

- **Split:** two or more children in a row or a column, with sizes
- **Tab group:** one or more panels, one of them active

## Moving a panel

Drag its tab. A preview shows exactly where it will land.

| Drop on | Result |
|---|---|
| Outer quarter of a panel | Split on that side, half each |
| Middle of a panel | Added as a tab |
| A tab bar | Inserted at the marker, also used to reorder |
| Left, right or bottom edge of the window | Docked along the full edge, a quarter of the space |
| Anywhere else, or press Esc | Nothing moves |

- A drag starts after 6px, so clicks stay clicks.
- When a group's last panel leaves, its neighbors take the space.
- What the user typed stays with the panel when it moves.
- Panel dividers drag, or take focus and move 16px per arrow key. The smallest panel is 200 wide by 90 tall, when there is room.
- Double-click a tab to zoom its group, and again to restore it.
- The panel menu (three squares) does the same without dragging: zoom, split, move beside another panel, reset layout. It cannot dock to a window edge yet, so the app needs a menu item for that.

## Panels

| Panel | Default place |
|---|---|
| Endpoints, Schemas | Left |
| Request (one per open request) | Center |
| Response, Docs | Right, as tabs |
| History, Problems | Bottom, as tabs |
| Endpoint editor, Source, Servers, schema properties | Center |
| Spec preview, Form, Example, Auth | Right |

Each view in the left rail keeps its own layout.

## Saved layouts

Layouts are local app data, never part of the spec. If a saved layout doesn't match the panels a view has, the default is used instead of a partial restore. Give saved layouts a version number from the first release.

## Not included

- Floating panels and separate windows. The dock's documentation doesn't mention them.
- Closing and reopening panels. The prototype keeps every panel, but the app needs this for request tabs.
- Collapsing side panels to the edge.

## Confirmed in GPUI

Tested in [`spikes/gpui-look`](../spikes/gpui-look/README.md), which has the details.

- The tab bar and drop preview can be restyled fully.
- Dropping on a panel's edge splits it. The library uses the outer 35%, not a quarter.
- The library's minimum panel size is 100px both ways. The 200x90 above needs our own handling.
- Docking to window edges, canceling with Esc and scrolling tabs are up to the app.
