use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    Anchor, AnyElement, App, Bounds, Context, ElementId, Entity, FocusHandle, Hsla, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Pixels, Point, RenderOnce, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, TestSupportExt, Window,
    base::{POPUP_PRIORITY, Popup, Positioner},
    canvas, deferred, div, point,
    prelude::FluentBuilder,
    px,
};

use crate::{
    button::FlatButton,
    control::{Handler, InteractionState, Interactive, Step},
    icon::{Icon, icon},
    layout::line,
    pixel::{CONTROL_HEIGHT, FocusRing, PixelBox, PixelStyled},
    text::{code, label, note, subheading},
    theme::ThemeContext,
};

const ITEM_HEIGHT: f32 = 28.;
const MIN_WIDTH: f32 = 160.;
const MAX_WIDTH: f32 = 480.;
const MAX_HEIGHT: f32 = 480.;
const GAP: Pixels = px(4.);

pub struct MenuItem {
    label: SharedString,
    icon: Option<Icon>,
    shortcut: Option<SharedString>,
    color: Option<Hsla>,
    checked: bool,
    danger: bool,
    disabled: bool,
    on_select: Option<Handler<()>>,
}

impl MenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            shortcut: None,
            color: None,
            checked: false,
            danger: false,
            disabled: false,
            on_select: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_select(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    fn leading_icon(&self) -> Option<Icon> {
        if self.checked { Some(Icon::Check) } else { self.icon }
    }
}

enum Entry {
    Item(MenuItem),
    Heading(SharedString),
    Separator,
}

#[derive(Default)]
pub struct Menu {
    entries: Vec<Entry>,
}

impl Menu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        self.entries.extend(items.into_iter().map(Entry::Item));
        self
    }

    pub fn heading(mut self, text: impl Into<SharedString>) -> Self {
        self.entries.push(Entry::Heading(text.into()));
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }

    pub fn append(mut self, other: Self) -> Self {
        self.entries.extend(other.entries);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn checked_index(&self) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| matches!(entry, Entry::Item(item) if item.checked))
    }

    fn has_icons(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| matches!(entry, Entry::Item(item) if item.leading_icon().is_some()))
    }

    fn actions(&self) -> Rc<[Option<Handler<()>>]> {
        self.entries
            .iter()
            .map(|entry| match entry {
                Entry::Item(item) if !item.disabled => item.on_select.clone(),
                _ => None,
            })
            .collect()
    }
}

struct Flyout {
    opened_at: Option<Point<Pixels>>,
    highlighted: Option<usize>,
    focus: FocusHandle,
    focus_before: Option<FocusHandle>,
    scroll: ScrollHandle,
    anchor_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Flyout {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            opened_at: None,
            highlighted: None,
            focus: cx.focus_handle(),
            focus_before: None,
            scroll: ScrollHandle::new(),
            anchor_bounds: Rc::default(),
        }
    }

    fn open(
        &mut self,
        position: Point<Pixels>,
        highlighted: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opened_at = Some(position);
        self.highlighted = highlighted;
        self.focus_before = window.focused(cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.opened_at.take().is_none() {
            return;
        }
        if let Some(focus) = self.focus_before.take() {
            focus.focus(window, cx);
        }
        cx.notify();
    }

    fn highlight(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.highlighted != index {
            self.highlighted = index;
            cx.notify();
        }
    }
}

fn flyout_state(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Flyout> {
    window.use_keyed_state((id.clone(), "flyout"), cx, |_, cx| Flyout::new(cx))
}

fn choose(flyout: &Entity<Flyout>, action: &Handler<()>, window: &mut Window, cx: &mut App) {
    flyout.update(cx, |flyout, cx| flyout.close(window, cx));
    action(&(), window, cx);
}

fn on_menu_key(
    flyout: &Entity<Flyout>,
    actions: &[Option<Handler<()>>],
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let highlighted = flyout.read(cx).highlighted;
    match event.keystroke.key.as_str() {
        "escape" | "tab" => {
            cx.stop_propagation();
            flyout.update(cx, |flyout, cx| flyout.close(window, cx));
        }
        "enter" | "space" => {
            cx.stop_propagation();
            if let Some(action) = highlighted.and_then(|index| actions[index].as_ref()) {
                choose(flyout, action, window, cx);
            }
        }
        _ => {
            let Some(step) = Step::along_column(event) else { return };
            cx.stop_propagation();
            let next = step.from(highlighted, |index| actions[index].is_some(), actions.len());
            flyout.update(cx, |flyout, cx| {
                flyout.highlight(next, cx);
                if let Some(index) = next {
                    flyout.scroll.scroll_to_item(index);
                }
            });
        }
    }
}

fn menu_panel(flyout: &Entity<Flyout>, trigger: Option<InteractionState>, menu: Menu, cx: &App) -> AnyElement {
    let state = flyout.read(cx);
    let actions = menu.actions();
    let has_icons = menu.has_icons();
    let highlighted = state.highlighted;
    let entries = menu.entries.into_iter().enumerate().map(|(index, entry)| match entry {
        Entry::Item(item) => menu_item(
            flyout,
            index,
            item,
            has_icons,
            highlighted == Some(index),
            actions[index].clone(),
            cx,
        ),
        Entry::Heading(text) => div()
            .px(px(8.))
            .pt(px(4.))
            .child(label(text).color(cx.colors().muted))
            .into_any_element(),
        Entry::Separator => div().my(px(4.)).h(px(2.)).bg(cx.colors().border).into_any_element(),
    });
    let (outside, keyed) = (flyout.clone(), flyout.clone());
    let key_actions = actions.clone();
    div()
        .id("menu")
        .role(Role::Menu)
        .track_focus(&state.focus)
        .occlude()
        .min_w(px(MIN_WIDTH))
        .max_w(px(MAX_WIDTH))
        .p(px(6.))
        .text_color(cx.colors().text)
        .pixel_box(PixelBox::overlay(cx))
        .on_key_down(move |event, window, cx| on_menu_key(&keyed, &key_actions, event, window, cx))
        .on_mouse_down_out(move |_, window, cx| {
            let pressed_trigger = trigger.as_ref().is_some_and(|trigger| trigger.is_hovered(cx));
            if !pressed_trigger {
                outside.update(cx, |flyout, cx| flyout.close(window, cx));
            }
        })
        .child(
            div()
                .id("entries")
                .relative()
                .flex()
                .flex_col()
                .max_h(px(MAX_HEIGHT))
                .overflow_y_scroll()
                .track_scroll(&state.scroll)
                .children(entries),
        )
        .into_any_element()
}

fn menu_item(
    flyout: &Entity<Flyout>,
    index: usize,
    item: MenuItem,
    has_icons: bool,
    highlighted: bool,
    action: Option<Handler<()>>,
    cx: &App,
) -> AnyElement {
    let colors = cx.colors();
    let ink = match (action.is_some(), item.danger) {
        (false, _) => colors.muted,
        (true, true) => colors.delete,
        (true, false) => item.color.unwrap_or(colors.text),
    };
    let mark = item.leading_icon();
    div()
        .id(("item", index))
        .role(Role::MenuItem)
        .aria_label(item.label.clone())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .h(px(ITEM_HEIGHT))
        .px(px(8.))
        .text_color(ink)
        .when(highlighted, |row| row.bg(colors.selected))
        .when(has_icons, |row| {
            row.child(div().flex_none().size(px(16.)).children(mark.map(icon)))
        })
        .child(div().flex_1().min_w_0().child(code(item.label).truncate()))
        .children(item.shortcut.map(|keys| note(keys).color(colors.muted)))
        .when_some(action, |row, action| {
            let (hovered, chosen) = (flyout.clone(), flyout.clone());
            row.cursor_pointer()
                .on_mouse_move(move |_, _, cx| hovered.update(cx, |flyout, cx| flyout.highlight(Some(index), cx)))
                .on_click(move |_, window, cx| choose(&chosen, &action, window, cx))
        })
        .test_support()
        .into_any_element()
}

enum Trigger {
    Icon(Icon),
    Title(Entity<OpenTitle>),
    Field {
        icon: Option<Icon>,
        content: AnyElement,
        width: Option<Pixels>,
    },
}

#[derive(Default)]
struct OpenTitle(Option<Entity<Flyout>>);

#[derive(IntoElement)]
pub struct MenuBar {
    id: ElementId,
    menus: Vec<(SharedString, Menu)>,
}

impl MenuBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            menus: Vec::new(),
        }
    }

    pub fn menu(mut self, title: impl Into<SharedString>, menu: Menu) -> Self {
        self.menus.push((title.into(), menu));
        self
    }

    pub fn menus<T: Into<SharedString>>(self, menus: impl IntoIterator<Item = (T, Menu)>) -> Self {
        menus.into_iter().fold(self, |bar, (title, menu)| bar.menu(title, menu))
    }
}

impl RenderOnce for MenuBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open_title = window.use_keyed_state((self.id.clone(), "open"), cx, |_, _| OpenTitle::default());
        let titles = self
            .menus
            .into_iter()
            .map(|(title, menu)| MenuButton::new(title.clone(), title, Trigger::Title(open_title.clone())).menu(menu));
        line()
            .id(self.id)
            .role(Role::MenuBar)
            .flex_none()
            .gap(px(4.))
            .children(titles)
    }
}

#[derive(IntoElement)]
pub struct MenuButton {
    id: ElementId,
    label: SharedString,
    trigger: Trigger,
    menu: Menu,
    anchor: Anchor,
    disabled: bool,
}

impl MenuButton {
    fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, trigger: Trigger) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            trigger,
            menu: Menu::new(),
            anchor: Anchor::TopLeft,
            disabled: false,
        }
    }

    pub fn icon(id: impl Into<ElementId>, icon: Icon, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, Trigger::Icon(icon)).align_right()
    }

    pub fn field(id: impl Into<ElementId>, label: impl Into<SharedString>, content: impl IntoElement) -> Self {
        let trigger = Trigger::Field {
            icon: None,
            content: content.into_any_element(),
            width: None,
        };
        Self::new(id, label, trigger)
    }

    pub fn field_icon(mut self, leading: Icon) -> Self {
        if let Trigger::Field { icon, .. } = &mut self.trigger {
            *icon = Some(leading);
        }
        self
    }

    pub fn field_width(mut self, pixels: Pixels) -> Self {
        if let Trigger::Field { width, .. } = &mut self.trigger {
            *width = Some(pixels);
        }
        self
    }

    pub fn menu(mut self, menu: Menu) -> Self {
        self.menu = menu;
        self
    }

    pub fn align_right(mut self) -> Self {
        self.anchor = Anchor::TopRight;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for MenuButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let flyout = flyout_state(&self.id, window, cx);
        let state = InteractionState::of(&self.id, window, cx);
        let is_open = flyout.read(cx).opened_at.is_some();
        let popup_id = ElementId::from((self.id.clone(), "popup"));
        let first_highlight = self.menu.checked_index();
        let toggle: Handler<gpui_kit::ClickEvent> = Rc::new({
            let flyout = flyout.clone();
            move |event, window, cx| {
                flyout.update(cx, |flyout, cx| match flyout.opened_at {
                    Some(_) => flyout.close(window, cx),
                    None => flyout.open(event.position(), first_highlight, window, cx),
                });
            }
        });
        let trigger = match self.trigger {
            Trigger::Icon(glyph) => {
                let button = FlatButton {
                    id: self.id,
                    label: self.label,
                    selected: is_open,
                    disabled: self.disabled,
                    ink: None,
                    has_tooltip: true,
                };
                button
                    .element(icon(glyph).into_any_element(), Some(toggle), window, cx)
                    .size(px(28.))
                    .into_any_element()
            }
            Trigger::Title(open_title) => {
                let title = TitleTrigger {
                    id: self.id,
                    label: self.label,
                    flyout: flyout.clone(),
                    open_title,
                    first_highlight,
                };
                title.element(is_open, &state, toggle, window, cx)
            }
            Trigger::Field { icon, content, width } => {
                let field = FieldTrigger {
                    id: self.id,
                    label: self.label,
                    icon,
                    content,
                    width,
                    disabled: self.disabled,
                };
                field.element(is_open, &state, toggle, window, cx)
            }
        };
        Popup::new(popup_id, trigger)
            .anchor(self.anchor)
            .offset(GAP)
            .flex_none()
            .when(is_open, |popup| {
                popup.content(menu_panel(&flyout, Some(state), self.menu, cx))
            })
    }
}

struct TitleTrigger {
    id: ElementId,
    label: SharedString,
    flyout: Entity<Flyout>,
    open_title: Entity<OpenTitle>,
    first_highlight: Option<usize>,
}

impl TitleTrigger {
    fn element(
        self,
        is_open: bool,
        state: &InteractionState,
        toggle: Handler<gpui_kit::ClickEvent>,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let colors = cx.colors();
        let active = is_open || state.is_hovered(cx);
        let (clicked, clicked_title) = (self.flyout.clone(), self.open_title.clone());
        let (flyout, open_title, first_highlight) = (self.flyout, self.open_title, self.first_highlight);
        div()
            .id(self.id)
            .role(Role::MenuItem)
            .aria_label(self.label.clone())
            .aria_expanded(is_open)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(px(28.))
            .px(px(8.))
            .cursor_pointer()
            .text_color(if active { colors.text } else { colors.muted })
            .when(active, |title| title.bg(colors.hover))
            .child(subheading(self.label))
            .children(FocusRing::Inside.when(state.shows_focus(window, cx), cx))
            .track_pointer(state)
            .focus_stop(state, cx)
            .on_click(move |event, window, cx| {
                toggle(event, window, cx);
                clicked_title.update(cx, |open, _| open.0 = Some(clicked.clone()));
            })
            .on_mouse_move(move |event, window, cx| {
                switch_title(&open_title, &flyout, event.position, first_highlight, window, cx);
            })
            .test_support()
            .into_any_element()
    }
}

fn switch_title(
    open_title: &Entity<OpenTitle>,
    hovered: &Entity<Flyout>,
    position: Point<Pixels>,
    first_highlight: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(open) = open_title.read(cx).0.clone() else {
        return;
    };
    if open == *hovered || open.read(cx).opened_at.is_none() {
        return;
    }
    open.update(cx, |flyout, cx| flyout.close(window, cx));
    hovered.update(cx, |flyout, cx| flyout.open(position, first_highlight, window, cx));
    open_title.update(cx, |open, _| open.0 = Some(hovered.clone()));
}

struct FieldTrigger {
    id: ElementId,
    label: SharedString,
    icon: Option<Icon>,
    content: AnyElement,
    width: Option<Pixels>,
    disabled: bool,
}

impl FieldTrigger {
    fn element(
        self,
        is_open: bool,
        state: &InteractionState,
        toggle: Handler<gpui_kit::ClickEvent>,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let colors = cx.colors();
        let border = if is_open { colors.accent } else { colors.control };
        let pixel_box = if self.disabled {
            PixelBox::new(colors.panel, colors.border)
        } else {
            PixelBox::new(colors.sunken, border)
        };
        let from_keyboard = toggle.clone();
        div()
            .id(self.id)
            .role(Role::ComboBox)
            .aria_label(self.label)
            .aria_expanded(is_open)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(CONTROL_HEIGHT)
            .px(px(10.))
            .when_some(self.width, |field, width| field.w(width))
            .text_color(if self.disabled { colors.muted } else { colors.text })
            .pixel_box(pixel_box)
            .children(self.icon.map(icon))
            .child(div().flex_1().min_w_0().child(self.content))
            .child(icon(Icon::Down))
            .children(FocusRing::Outside.when(state.shows_focus(window, cx), cx))
            .when(!self.disabled, |field| {
                field
                    .cursor_pointer()
                    .track_pointer(state)
                    .focus_stop(state, cx)
                    .on_click(move |event, window, cx| toggle(event, window, cx))
                    .on_key_down(move |event, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "up" | "down") {
                            cx.stop_propagation();
                            from_keyboard(&gpui_kit::ClickEvent::default(), window, cx);
                        }
                    })
            })
            .test_support()
            .into_any_element()
    }
}

type MenuBuilder = Rc<dyn Fn(&mut Window, &mut App) -> Menu>;

#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    build: MenuBuilder,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl ContextMenu {
    pub fn new(id: impl Into<ElementId>, build: impl Fn(&mut Window, &mut App) -> Menu + 'static) -> Self {
        Self {
            id: id.into(),
            build: Rc::new(build),
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }
}

impl Styled for ContextMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for ContextMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let flyout = flyout_state(&self.id, window, cx);
        let opened_at = flyout.read(cx).opened_at;
        let bounds = flyout.read(cx).anchor_bounds.clone();
        let menu = opened_at.map(|position| {
            let menu = (self.build)(window, cx);
            let panel = menu_panel(&flyout, None, menu, cx);
            deferred(Positioner::corner(Anchor::TopLeft, position).occlude().child(panel)).with_priority(POPUP_PRIORITY)
        });
        let (by_mouse, by_key, measured) = (flyout.clone(), flyout, bounds.clone());
        let mut area = div();
        *area.style() = self.style;
        area.id(self.id)
            .relative()
            .on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                by_mouse.update(cx, |flyout, cx| flyout.open(event.position, None, window, cx));
            })
            .on_key_down(move |event, window, cx| {
                if opens_context_menu(event) {
                    cx.stop_propagation();
                    let position = bounds.get().origin + point(px(24.), bounds.get().size.height);
                    by_key.update(cx, |flyout, cx| flyout.open(position, None, window, cx));
                }
            })
            .children(self.children)
            .child(
                canvas(move |bounds, _, _| measured.set(bounds), |_, _, _, _| ())
                    .absolute()
                    .inset_0(),
            )
            .children(menu)
    }
}

fn opens_context_menu(event: &KeyDownEvent) -> bool {
    let key = event.keystroke.key.as_str();
    key == "menu" || (key == "f10" && event.keystroke.modifiers.shift)
}
