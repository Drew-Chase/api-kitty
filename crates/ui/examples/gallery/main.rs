mod controls;
mod data;
mod docking;
mod editors;
mod feedback;

use gpui_kit::{
    AnyView, App, AppContext, Context, IntoElement, ParentElement, Render, Styled, TaskExt, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, prelude::FluentBuilder, px, size,
};
use kitten_ui::{
    dock,
    frame::{self, RailButton, WindowButtons},
    prelude::*,
    scroll,
    segmented::Choice,
    theme::Theme,
    toast,
};

struct Page {
    title: &'static str,
    icon: Icon,
    view: AnyView,
    fills_window: bool,
}

struct Gallery {
    pages: Vec<Page>,
    current: usize,
}

impl Gallery {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let page = |title, icon, view, fills_window| Page {
            title,
            icon,
            view,
            fills_window,
        };
        let pages = vec![
            page(
                "Controls",
                Icon::Paw,
                cx.new(|cx| controls::Controls::new(window, cx)).into(),
                false,
            ),
            page(
                "Data",
                Icon::Inbox,
                cx.new(|cx| data::Data::new(window, cx)).into(),
                false,
            ),
            page(
                "Editors",
                Icon::Code,
                cx.new(|cx| editors::Editors::new(window, cx)).into(),
                true,
            ),
            page(
                "Feedback",
                Icon::Warn,
                cx.new(|_| feedback::Feedback::default()).into(),
                false,
            ),
            page(
                "Docking",
                Icon::Layout,
                cx.new(|cx| docking::Docking::new(window, cx)).into(),
                true,
            ),
        ];
        Self { pages, current: 0 }
    }

    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = Theme::global(cx);
        let font = InterfaceFont::ALL.iter().position(|font| *font == theme.interface_font);
        frame::title_bar(cx)
            .gap(px(12.))
            .child(logo())
            .child(subheading("kitten").size(20.))
            .child(
                MenuBar::new("menus")
                    .menu("File", file_menu())
                    .menu("Edit", Menu::new().item(MenuItem::new("Undo").shortcut("Ctrl+Z"))),
            )
            .child(spacer())
            .child(
                Switch::new("motion", theme.reduce_motion)
                    .label("Less motion")
                    .on_change(|on, _, cx| Theme::update(cx, |theme| theme.reduce_motion = *on)),
            )
            .child(
                Switch::new("mascot", theme.show_mascot)
                    .label("Mascot")
                    .on_change(|on, _, cx| Theme::update(cx, |theme| theme.show_mascot = *on)),
            )
            .child(
                Select::new("font", "Interface font", font)
                    .options(InterfaceFont::ALL.map(InterfaceFont::name))
                    .width(px(150.))
                    .on_select(|index, _, cx| {
                        let font = InterfaceFont::ALL[*index];
                        Theme::update(cx, |theme| theme.interface_font = font);
                    }),
            )
            .child(theme_choice(theme.appearance))
            .child(WindowButtons::new(|_, _, cx| cx.quit()))
    }

    fn rail(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let buttons = self.pages.iter().enumerate().map(|(index, page)| {
            RailButton::new(page.title, page.icon, page.title)
                .selected(index == self.current)
                .on_click(cx.listener(move |gallery, _, _, cx| {
                    gallery.current = index;
                    cx.notify();
                }))
        });
        frame::rail(cx).children(buttons.collect::<Vec<_>>())
    }
}

fn theme_choice(appearance: Appearance) -> impl IntoElement {
    let selected = if appearance.is_dark() { 0 } else { 1 };
    SegmentedControl::new("appearance", "Theme", Some(selected))
        .choice(Choice::new("Dark"))
        .choice(Choice::new("Light"))
        .on_select(|index, _, cx| {
            let appearance = if *index == 0 {
                Appearance::Dark
            } else {
                Appearance::Light
            };
            Theme::update(cx, |theme| theme.appearance = appearance);
        })
}

fn file_menu() -> Menu {
    Menu::new()
        .item(
            MenuItem::new("New spec")
                .icon(Icon::Plus)
                .shortcut("Ctrl+N")
                .on_select(|_, _, _| ()),
        )
        .item(
            MenuItem::new("Open")
                .icon(Icon::Folder)
                .shortcut("Ctrl+O")
                .on_select(|_, _, _| ()),
        )
        .item(MenuItem::new("Save").icon(Icon::Save).shortcut("Ctrl+S").disabled(true))
        .separator()
        .item(MenuItem::new("Close spec").icon(Icon::Close).on_select(|_, _, _| ()))
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = &self.pages[self.current];
        frame::root(cx)
            .child(self.title_bar(cx))
            .child(
                frame::body()
                    .child(self.rail(cx))
                    .child(div().flex_1().min_w_0().h_full().map(|stage| {
                        if page.fills_window {
                            stage.child(page.view.clone())
                        } else {
                            stage.child(scroll::vertical(page.title).size_full().child(page.view.clone()))
                        }
                    })),
            )
            .child(
                frame::status_bar(cx)
                    .child(note("whisker-cafe.yaml"))
                    .child(note("Saved").color(cx.colors().ok))
                    .child(spacer())
                    .child(note(page.title)),
            )
            .child(toast::layer(cx))
    }
}

fn open(cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(1280.), px(800.)), cx)),
        titlebar: Some(TitlebarOptions {
            title: Some("Kitten UI gallery".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, |window, cx| {
        window.on_window_should_close(cx, |_, cx| {
            cx.quit();
            true
        });
        cx.new(|cx| Gallery::new(window, cx))
    })
    .detach_and_log_err(cx);
}

fn main() {
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        kitten_ui::init(cx);
        dock::register_face::<docking::SamplePanel>(cx);
        open(cx);
    });
}
