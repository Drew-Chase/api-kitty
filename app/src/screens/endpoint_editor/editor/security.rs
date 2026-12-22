use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use kitten_ui::prelude::*;
use serde_json::Value;

use super::{EndpointEditorPanel, Section, section_header};
use crate::screens::endpoint_editor::edits::security::{
    self as edits, SecurityMode, own_security, scopes_of, toggle_scope, with_choice, with_scheme, without_choice,
    without_scheme,
};
use crate::screens::endpoint_editor::model::{FormModel, SchemeUse, SecurityRow, shorten};

const MOST_ROWS: usize = 50;

impl EndpointEditorPanel {
    pub(super) fn security(&self, model: &FormModel, _: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let row = &model.security;
        let schemes = self.scheme_names(cx);
        let own = own_security(row.inherited.as_ref(), schemes.first().map(String::as_str));
        let current = SecurityMode::ALL.iter().position(|mode| *mode == row.mode);
        let before = row.written.clone();
        let can_choose = own.is_some();
        let mode = Select::new("security-mode", "Security", current)
            .options(
                SecurityMode::ALL
                    .map(|mode| SelectOption::new(mode.title()).disabled(mode == SecurityMode::Own && !can_choose)),
            )
            .on_select(cx.listener(move |panel, index: &usize, _, cx| {
                let mode = SecurityMode::ALL[*index];
                if SecurityMode::of(before.as_ref()) == mode {
                    return;
                }
                let after = match mode {
                    SecurityMode::Inherited => None,
                    SecurityMode::Open => Some(Value::Array(Vec::new())),
                    SecurityMode::Own => own.clone(),
                };
                panel.write_security(before.clone(), after, cx);
            }));
        let explained = match (row.mode, row.choices.is_empty(), schemes.is_empty()) {
            (SecurityMode::Open, ..) => Some("Anyone can send this request."),
            (_, true, true) => Some("This spec has no security schemes yet. Add one under Servers."),
            (SecurityMode::Inherited, true, false) => Some("The spec asks for no credentials."),
            (SecurityMode::Inherited, false, _) => Some("The spec asks for one of these:"),
            (SecurityMode::Own, ..) => Some("A request needs one of these:"),
        };
        let rows = row.choices.iter().take(MOST_ROWS).enumerate();
        let rows: Vec<_> = rows
            .map(|(index, choice)| self.security_choice(index, choice, row, &schemes, cx))
            .collect();
        let add = (row.mode == SecurityMode::Own).then(|| {
            let menu = self.scheme_menu(&schemes, row, with_choice, cx);
            line()
                .child(MenuButton::icon("add-security", Icon::Plus, "Add another way to sign in").menu(menu))
                .child(note("Add another way").color(cx.colors().muted))
        });
        div()
            .flex_none()
            .child(section_header("Security", cx).child(spacer()).child(mode))
            .children(self.failure_in(Section::Security, cx))
            .child(
                column()
                    .p(px(12.))
                    .line_below(cx)
                    .children(explained.map(|text| note(text).wrap().color(cx.colors().muted)))
                    .children(rows)
                    .children(add),
            )
    }

    fn security_choice(
        &self,
        index: usize,
        choice: &[SchemeUse],
        row: &SecurityRow,
        schemes: &[String],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_own = row.mode == SecurityMode::Own;
        let mut parts = line().flex_wrap();
        if choice.is_empty() {
            parts = parts.child(code("No credentials"));
        }
        for (position, scheme) in choice.iter().take(MOST_ROWS).enumerate() {
            let chip = Chip::new(shorten(&scheme.name));
            let id = ("scheme", index * MOST_ROWS + position);
            let chip = match row.written.clone().filter(|_| is_own && choice.len() > 1) {
                Some(written) => {
                    let name = scheme.name.clone();
                    chip.on_remove(
                        id,
                        cx.listener(move |panel, _, _, cx| {
                            let after = without_scheme(&written, index, &name);
                            panel.write_security(Some(written.clone()), Some(after), cx);
                        }),
                    )
                }
                None => chip.icon(Icon::Lock),
            };
            parts = parts
                .children((position > 0).then(|| note("and").color(cx.colors().muted)))
                .child(chip)
                .children(self.scopes(index, position, scheme, row, cx));
        }
        let Some(written) = row.written.clone().filter(|_| is_own) else {
            return parts.into_any_element();
        };
        let unused: Vec<_> = schemes
            .iter()
            .filter(|name| choice.iter().all(|used| used.name != **name))
            .cloned()
            .collect();
        let also = (!unused.is_empty()).then(|| {
            let menu = self.scheme_menu(&unused, row, move |written, name| with_scheme(written, index, name), cx);
            MenuButton::icon(("also-require", index), Icon::Plus, "Also require another credential").menu(menu)
        });
        let is_only = row.choices.len() == 1;
        let remove = IconButton::new(("remove-security", index), Icon::Trash, "Remove this way to sign in")
            .disabled(is_only)
            .on_click(cx.listener(move |panel, _, _, cx| {
                let after = without_choice(&written, index);
                panel.write_security(Some(written.clone()), Some(after), cx);
            }));
        parts.children(also).child(spacer()).child(remove).into_any_element()
    }

    fn scopes(
        &self,
        index: usize,
        position: usize,
        scheme: &SchemeUse,
        row: &SecurityRow,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let used = (!scheme.scopes.is_empty()).then(|| shorten(&scheme.scopes.join(", ")));
        let written = row.written.clone().filter(|_| row.mode == SecurityMode::Own);
        let known = match (&written, &self.document) {
            (Some(_), Some(document)) => scopes_of(document.read(cx).spec(), &scheme.name),
            _ => Vec::new(),
        };
        let Some(written) = written.filter(|_| !known.is_empty()) else {
            return used.map(|used| note(used).color(cx.colors().muted).into_any_element());
        };
        let items = known.into_iter().take(MOST_ROWS).map(|scope| {
            let (written, name) = (written.clone(), scheme.name.clone());
            MenuItem::new(shorten(&scope))
                .checked(scheme.scopes.contains(&scope))
                .on_select(cx.listener(move |panel, _, _, cx| {
                    let after = toggle_scope(&written, index, &name, &scope);
                    panel.write_security(Some(written.clone()), Some(after), cx);
                }))
        });
        let menu = Menu::new().items(items.collect::<Vec<_>>());
        let shown = used.unwrap_or_else(|| "No scopes".to_owned());
        let button = MenuButton::field(
            ("scopes", index * MOST_ROWS + position),
            format!("Scopes of {}", shorten(&scheme.name)),
            note(shown).truncate(),
        );
        Some(button.menu(menu).into_any_element())
    }

    fn scheme_menu(
        &self,
        schemes: &[String],
        row: &SecurityRow,
        change: impl Fn(&Value, &str) -> Value + Clone + 'static,
        cx: &mut Context<Self>,
    ) -> Menu {
        let written = row.written.clone().unwrap_or_default();
        let items = schemes.iter().take(MOST_ROWS).map(|name| {
            let (name, written, change) = (name.clone(), written.clone(), change.clone());
            MenuItem::new(shorten(&name))
                .icon(Icon::Lock)
                .on_select(cx.listener(move |panel, _, _, cx| {
                    let after = change(&written, &name);
                    panel.write_security(Some(written.clone()), Some(after), cx);
                }))
        });
        Menu::new().items(items.collect::<Vec<_>>())
    }

    fn scheme_names(&self, cx: &Context<Self>) -> Vec<String> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        let schemes = &document.read(cx).outline().security_schemes;
        schemes.iter().map(|scheme| scheme.name.clone()).collect()
    }

    fn write_security(&mut self, before: Option<Value>, after: Option<Value>, cx: &mut Context<Self>) {
        self.act(
            Section::Security,
            move |spec, key| edits::write(spec, key, before.as_ref(), after),
            cx,
        );
    }
}
