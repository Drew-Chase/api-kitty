use std::rc::Rc;

use gpui_kit::{
    App, Div, ElementId, Entity, FocusHandle, InteractiveElement, KeyDownEvent, MouseButton, Stateful,
    StatefulInteractiveElement, Window,
};

pub(crate) type Handler<E> = Rc<dyn Fn(&E, &mut Window, &mut App)>;

pub(crate) struct Interaction {
    pub(crate) focus: FocusHandle,
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
}

#[derive(Clone)]
pub(crate) struct InteractionState(Entity<Interaction>);

impl InteractionState {
    pub(crate) fn of(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        Self(
            window.use_keyed_state((id.clone(), "interaction"), cx, |_, cx| Interaction {
                focus: cx.focus_handle(),
                hovered: false,
                pressed: false,
            }),
        )
    }

    pub(crate) fn focus(&self, cx: &App) -> FocusHandle {
        self.0.read(cx).focus.clone()
    }

    pub(crate) fn is_hovered(&self, cx: &App) -> bool {
        self.0.read(cx).hovered && !cx.has_active_drag()
    }

    pub(crate) fn is_pressed(&self, cx: &App) -> bool {
        self.0.read(cx).pressed
    }

    pub(crate) fn shows_focus(&self, window: &Window, cx: &App) -> bool {
        self.0.read(cx).focus.is_focused(window) && window.last_input_was_keyboard()
    }

    fn set(&self, cx: &mut App, change: impl FnOnce(&mut Interaction) -> bool) {
        self.0.update(cx, |interaction, cx| {
            if change(interaction) {
                cx.notify();
            }
        });
    }

    fn set_hovered(&self, hovered: bool, cx: &mut App) {
        self.set(cx, |interaction| {
            std::mem::replace(&mut interaction.hovered, hovered) != hovered
        });
    }

    fn set_pressed(&self, pressed: bool, cx: &mut App) {
        self.set(cx, |interaction| {
            std::mem::replace(&mut interaction.pressed, pressed) != pressed
        });
    }
}

pub(crate) trait Interactive: Sized {
    fn choice(self, group: &ChoiceGroup, index: usize, cx: &App) -> Self;
    fn track_pointer(self, state: &InteractionState) -> Self;
    fn focus_stop(self, state: &InteractionState, cx: &App) -> Self;
}

impl Interactive for Stateful<Div> {
    fn choice(self, group: &ChoiceGroup, index: usize, cx: &App) -> Self {
        let clicked = group.clone();
        self.track_focus(&group.focus_stop_of(index, cx))
            .on_click(move |_, window, cx| clicked.select(index, window, cx))
            .on_key_down(group.key_handler(index))
    }

    fn track_pointer(self, state: &InteractionState) -> Self {
        let (hover, press, release, leave) = (state.clone(), state.clone(), state.clone(), state.clone());
        self.on_hover(move |hovered, _, cx| hover.set_hovered(*hovered, cx))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| press.set_pressed(true, cx))
            .capture_any_mouse_up(move |_, _, cx| release.set_pressed(false, cx))
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| leave.set_pressed(false, cx))
    }

    fn focus_stop(self, state: &InteractionState, cx: &App) -> Self {
        self.track_focus(&state.focus(cx).tab_index(0).tab_stop(true))
    }
}

#[derive(Clone)]
pub(crate) struct ChoiceGroup {
    id: ElementId,
    states: Rc<[InteractionState]>,
    selected: Option<usize>,
    on_select: Option<Handler<usize>>,
}

impl ChoiceGroup {
    pub(crate) fn new(
        id: &ElementId,
        count: usize,
        selected: Option<usize>,
        on_select: Option<Handler<usize>>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let states = (0..count)
            .map(|index| InteractionState::of(&item_id(id, index), window, cx))
            .collect();
        Self {
            id: id.clone(),
            states,
            selected,
            on_select,
        }
    }

    pub(crate) fn id(&self, index: usize) -> ElementId {
        item_id(&self.id, index)
    }

    pub(crate) fn state(&self, index: usize) -> &InteractionState {
        &self.states[index]
    }

    pub(crate) fn is_selected(&self, index: usize) -> bool {
        self.selected == Some(index)
    }

    pub(crate) fn focus_stop_of(&self, index: usize, cx: &App) -> FocusHandle {
        self.state(index)
            .focus(cx)
            .tab_index(0)
            .tab_stop(self.is_tab_stop(index))
    }

    pub(crate) fn key_handler(&self, index: usize) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + use<> {
        let group = self.clone();
        move |event, window, cx| group.step_from(index, event, window, cx)
    }

    fn is_tab_stop(&self, index: usize) -> bool {
        self.selected
            .filter(|selected| *selected < self.states.len())
            .unwrap_or(0)
            == index
    }

    fn select(&self, index: usize, window: &mut Window, cx: &mut App) {
        if let Some(handler) = &self.on_select {
            handler(&index, window, cx);
        }
    }

    fn step_from(&self, index: usize, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let next = Step::along_row(event).and_then(|step| step.from(Some(index), |_| true, self.states.len()));
        if let Some(next) = next {
            cx.stop_propagation();
            let focus = self.states[next].focus(cx);
            self.select(next, window, cx);
            window.defer(cx, move |window, cx| focus.focus(window, cx));
        }
    }
}

fn item_id(group: &ElementId, index: usize) -> ElementId {
    (group.clone(), index.to_string()).into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Previous,
    Next,
    First,
    Last,
}

impl Step {
    pub(crate) fn along_row(event: &KeyDownEvent) -> Option<Self> {
        match Self::plain_key(event)? {
            "left" | "up" => Some(Self::Previous),
            "right" | "down" => Some(Self::Next),
            other => Self::to_end(other),
        }
    }

    pub(crate) fn along_column(event: &KeyDownEvent) -> Option<Self> {
        match Self::plain_key(event)? {
            "up" => Some(Self::Previous),
            "down" => Some(Self::Next),
            other => Self::to_end(other),
        }
    }

    fn plain_key(event: &KeyDownEvent) -> Option<&str> {
        (!event.keystroke.modifiers.modified()).then_some(event.keystroke.key.as_str())
    }

    fn to_end(key: &str) -> Option<Self> {
        match key {
            "home" => Some(Self::First),
            "end" => Some(Self::Last),
            _ => None,
        }
    }

    pub(crate) fn from(
        self,
        current: Option<usize>,
        is_available: impl Fn(usize) -> bool,
        count: usize,
    ) -> Option<usize> {
        let wrapped = |start: usize, forward: bool| {
            (0..count)
                .map(|offset| {
                    if forward {
                        (start + offset) % count
                    } else {
                        (start + count - offset) % count
                    }
                })
                .find(|index| is_available(*index))
        };
        if count == 0 {
            return None;
        }
        match (self, current) {
            (Self::Next, Some(index)) => wrapped((index + 1) % count, true),
            (Self::Previous, Some(index)) => wrapped((index + count - 1) % count, false),
            (Self::Next, None) | (Self::First, _) => wrapped(0, true),
            (Self::Previous, None) | (Self::Last, _) => wrapped(count - 1, false),
        }
    }
}

#[cfg(test)]
#[path = "../tests/control.rs"]
mod tests;
