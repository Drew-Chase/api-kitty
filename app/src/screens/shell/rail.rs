use gpui_kit::{Context, IntoElement, ParentElement};
use kitten_storage::ThemeChoice;
use kitten_ui::{
    frame::{self, RailButton},
    prelude::*,
    theme::Theme,
};

use super::Shell;
use super::menus::view_title;
use crate::commands::OpenSettings;
use crate::state::View;

fn view_caption(view: View) -> &'static str {
    match view {
        View::Send => "Send",
        View::Endpoints => "Endpoints",
        View::Schemas => "Schemas",
        View::Source => "Source",
        View::Servers => "Servers",
    }
}

fn view_icon(view: View) -> Icon {
    match view {
        View::Send => Icon::Send,
        View::Endpoints => Icon::Pencil,
        View::Schemas => Icon::Braces,
        View::Source => Icon::Code,
        View::Servers => Icon::Globe,
    }
}

impl Shell {
    pub(super) fn rail(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let workspace = self.state.workspace.read(cx);
        let (current, has_document) = (workspace.view(), workspace.active_document().is_some());
        let views = View::ALL.map(|view| {
            let workspace = self.state.workspace.clone();
            RailButton::new(view.name(), view_icon(view), view_title(view))
                .caption(view_caption(view))
                .selected(has_document && view == current)
                .disabled(!has_document)
                .on_click(move |_, _, cx| workspace.update(cx, |workspace, cx| workspace.show_view(view, cx)))
        });
        let settings = RailButton::new("settings-button", Icon::Gear, "Settings")
            .caption("Settings")
            .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx));
        frame::rail(cx)
            .children(views)
            .child(spacer())
            .child(self.theme_button(cx))
            .child(settings)
    }

    fn theme_button(&self, cx: &Context<Self>) -> RailButton {
        let settings = self.state.settings.clone();
        let (icon, label, choice) = if Theme::global(cx).appearance.is_dark() {
            (Icon::Sun, "Use the light theme", ThemeChoice::Light)
        } else {
            (Icon::Moon, "Use the dark theme", ThemeChoice::Dark)
        };
        RailButton::new("theme", icon, label)
            .caption("Theme")
            .on_click(move |_, _, cx| {
                settings.update(cx, |settings, cx| {
                    settings.update(|settings| settings.theme = choice, cx)
                });
            })
    }
}
