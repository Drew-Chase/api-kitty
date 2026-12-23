mod choosing;
mod placing;
mod report;
mod view;

use std::collections::HashSet;

use gpui_kit::{
    Context, DismissEvent, Entity, EventEmitter, ListAlignment, ListState, Subscription, UniformListScrollHandle,
    Window,
    component::input::{InputEvent, InputState},
    px,
};
use kitten_import::{Listed, NoteKind, PostmanRegion};
use kitten_spec::Format;
use kitten_ui::text_field::{password_state, text_state};

use crate::state::{AppState, Import, ImportStep, Search};
use report::{Line, lines};

const FORMATS: [(Format, &str); 2] = [(Format::Yaml, "YAML"), (Format::Json, "JSON")];
const REGIONS: [(PostmanRegion, &str); 2] = [(PostmanRegion::UnitedStates, "US"), (PostmanRegion::Europe, "EU")];
const OVERDRAW: f32 = 400.;

pub struct ImportDialog {
    import: Entity<Import>,
    filter: Entity<InputState>,
    key: Entity<InputState>,
    needs_key: bool,
    region: usize,
    format: usize,
    rows: UniformListScrollHandle,
    places: UniformListScrollHandle,
    report: ListState,
    lines: Vec<Line>,
    expanded: HashSet<(usize, NoteKind)>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<DismissEvent> for ImportDialog {}

impl ImportDialog {
    pub fn new(state: &AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let import = state.new_import(cx);
        let filter = text_state("", "Search collections", window, cx);
        let key = password_state("", "Postman API key", window, cx);
        let subscriptions = [
            cx.observe(&import, |dialog, _, cx| dialog.follow_import(cx)),
            cx.subscribe(&filter, |_, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&key, |dialog, _, event, cx| match event {
                InputEvent::Change => {
                    dialog.needs_key = false;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => dialog.look_in_postman(cx),
                _ => {}
            }),
        ];
        Self {
            import,
            filter,
            key,
            needs_key: false,
            region: 0,
            format: 0,
            rows: UniformListScrollHandle::new(),
            places: UniformListScrollHandle::new(),
            report: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            lines: Vec::new(),
            expanded: HashSet::new(),
            _subscriptions: subscriptions,
        }
    }

    fn follow_import(&mut self, cx: &mut Context<Self>) {
        if self.import.read(cx).step() == ImportStep::Finished {
            self.list_results(cx);
        }
        cx.notify();
    }

    fn list_results(&mut self, cx: &mut Context<Self>) {
        self.lines = lines(self.import.read(cx).results(), &self.expanded);
        self.report.reset(self.lines.len());
    }

    fn toggle_group(&mut self, result: usize, kind: NoteKind, cx: &mut Context<Self>) {
        if !self.expanded.remove(&(result, kind)) {
            self.expanded.insert((result, kind));
        }
        let top = self.report.logical_scroll_top();
        self.list_results(cx);
        self.report.scroll_to(top);
        cx.notify();
    }

    fn start_again(&mut self, cx: &mut Context<Self>) {
        self.expanded.clear();
        self.import.update(cx, Import::start_again);
    }

    fn look_in_postman(&mut self, cx: &mut Context<Self>) {
        let key = self.key.read(cx).value();
        if key.trim().is_empty() {
            self.needs_key = true;
            cx.notify();
            return;
        }
        if *self.import.read(cx).search() == Search::Running {
            return;
        }
        let (region, _) = REGIONS[self.region];
        self.import
            .update(cx, |import, cx| import.look_in_postman(&key, region, cx));
    }

    fn format(&self) -> Format {
        FORMATS[self.format].0
    }

    fn shown(&self, cx: &Context<Self>) -> Vec<Listed> {
        let wanted = self.filter.read(cx).value().trim().to_lowercase();
        let matches = |text: &str| text.to_lowercase().contains(&wanted);
        let collections = self.import.read(cx).collections().iter();
        collections
            .filter(|listed| matches(&listed.name) || matches(&listed.detail))
            .cloned()
            .collect()
    }
}
