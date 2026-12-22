//! Tokens, fonts and pixel drawing, all read from `.design`.

use std::{borrow::Cow, collections::HashMap};

use gpui_kit::{prelude::*, *};

const TOKENS: &str = include_str!("../../../.design/tokens.json");
const PIXEL: &[u8] = include_bytes!("../../../.design/assets/fonts/PixelifySans.ttf");
const MONO: &[u8] = include_bytes!("../../../.design/assets/fonts/JetBrainsMono.ttf");

pub const CODE_FONT: &str = "JetBrains Mono";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum UiFont {
    Pixel,
    Mono,
    System,
}

impl UiFont {
    pub fn next(self) -> Self {
        match self {
            Self::Pixel => Self::Mono,
            Self::Mono => Self::System,
            Self::System => Self::Pixel,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pixel => "Pixel",
            Self::Mono => "Clear mono",
            Self::System => "System",
        }
    }

    fn family(self) -> &'static str {
        match self {
            Self::Pixel => "Pixelify Sans",
            Self::Mono => CODE_FONT,
            Self::System => ".SystemUIFont",
        }
    }

    fn size(self) -> f32 {
        match self {
            Self::Pixel => 16.,
            Self::Mono => 13.,
            Self::System => 14.,
        }
    }
}

pub struct Look {
    pub dark: bool,
    pub font: UiFont,
    colors: [HashMap<String, Hsla>; 2],
}

impl Global for Look {}

impl Look {
    pub fn install(cx: &mut App) {
        cx.text_system()
            .add_fonts(vec![Cow::Borrowed(PIXEL), Cow::Borrowed(MONO)])
            .expect("design fonts load");
        cx.set_global(Look {
            dark: true,
            font: UiFont::Pixel,
            colors: [read_colors("dark"), read_colors("light")],
        });
    }
}

fn read_colors(theme: &str) -> HashMap<String, Hsla> {
    let tokens: serde_json::Value = serde_json::from_str(TOKENS).expect("tokens.json parses");
    tokens["color"][theme]
        .as_object()
        .expect("theme exists")
        .iter()
        .map(|(name, hex)| (name.clone(), hex_color(hex.as_str().expect("color is text"))))
        .collect()
}

fn hex_color(hex: &str) -> Hsla {
    rgb(u32::from_str_radix(hex.trim_start_matches('#'), 16).expect("hex color")).into()
}

/// A color token from the current theme.
pub fn c(cx: &App, name: &str) -> Hsla {
    let look = cx.global::<Look>();
    *look.colors[usize::from(!look.dark)]
        .get(name)
        .unwrap_or_else(|| panic!("no color token named {name}"))
}

/// The pixel box: four bars that stop 2px short of each corner.
/// `strip` is the darker line inside the bottom edge of a raised button.
pub fn pixel_box(fill_color: Hsla, border: Hsla, strip: Option<Hsla>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let s = px(2.);
            let (x, y, w, h) = (b.origin.x, b.origin.y, b.size.width, b.size.height);
            let mut bar = |x, y, w, h, color| window.paint_quad(fill(Bounds::new(point(x, y), size(w, h)), color));
            // Four separate bars, so a see-through fill has no border color under it
            bar(x + s, y, w - s * 2., s, border);
            bar(x + s, y + h - s, w - s * 2., s, border);
            bar(x, y + s, s, h - s * 2., border);
            bar(x + w - s, y + s, s, h - s * 2., border);
            bar(x + s, y + s, w - s * 2., h - s * 2., fill_color);
            if let Some(strip) = strip {
                bar(x + s, y + h - s * 2., w - s * 2., s, strip);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Paints an SVG from `.design` as filled rectangles, one per run of pixels.
pub fn sprite(svg: &'static str, width: f32, height: f32, tint: Option<Hsla>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let view: Vec<f32> = attr(svg, "viewBox").split(' ').filter_map(|n| n.parse().ok()).collect();
            let unit = b.size.width / view[2];
            for rect in svg.split("<rect ").skip(1) {
                let n = |name| attr(rect, name).parse::<f32>().unwrap_or(0.);
                let color = tint.unwrap_or_else(|| hex_color(attr(rect, "fill")));
                let at = point(b.origin.x + unit * n("x"), b.origin.y + unit * n("y"));
                window.paint_quad(fill(Bounds::new(at, size(unit * n("width"), unit * n("height"))), color));
            }
        },
    )
    .flex_none()
    .w(px(width))
    .h(px(height))
}

fn attr<'a>(text: &'a str, name: &str) -> &'a str {
    let key = format!("{name}=\"");
    let start = text
        .match_indices(&key)
        .find(|(at, _)| *at == 0 || text.as_bytes()[at - 1] == b' ')
        .map(|(at, _)| at + key.len())
        .expect("attribute exists");
    text[start..].split('"').next().expect("attribute closes")
}

macro_rules! icon {
    ($name:literal, $color:expr) => {
        $crate::look::sprite(
            include_str!(concat!("../../../.design/assets/icons/", $name, ".svg")),
            16.,
            16.,
            Some($color),
        )
    };
}
pub(crate) use icon;

/// Interface text in the chosen font. Pixelify's digits are ambiguous, so
/// digits are split into their own JetBrains Mono runs.
pub fn ui(text: impl Into<SharedString>, color: Hsla, cx: &App) -> Div {
    let font = cx.global::<Look>().font;
    sized_ui(text, color, font.size(), cx)
}

pub fn sized_ui(text: impl Into<SharedString>, color: Hsla, text_size: f32, cx: &App) -> Div {
    let text: SharedString = text.into();
    let choice = cx.global::<Look>().font;
    let mut runs: Vec<(bool, usize)> = Vec::new();
    for ch in text.chars() {
        let digit = choice == UiFont::Pixel && ch.is_ascii_digit();
        match runs.last_mut() {
            Some((kind, len)) if *kind == digit => *len += ch.len_utf8(),
            _ => runs.push((digit, ch.len_utf8())),
        }
    }
    let runs = runs
        .into_iter()
        .map(|(digit, len)| TextRun {
            len,
            font: Font {
                weight: FontWeight::MEDIUM,
                ..font(if digit { CODE_FONT } else { choice.family() })
            },
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        })
        .collect();
    div()
        .flex_none()
        .whitespace_nowrap()
        .text_size(px(text_size))
        .line_height(px(text_size * 1.25))
        .child(StyledText::new(text).with_runs(runs))
}

pub fn code(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .flex_none()
        .whitespace_nowrap()
        .font_family(CODE_FONT)
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(color)
        .child(text.into())
}

pub fn button(id: &'static str, label: impl Into<SharedString>, primary: bool, cx: &App) -> gpui_kit::base::ObservedElement<Stateful<Div>> {
    let (face, border, strip, ink) = if primary {
        ("primary", "primaryShade", "primaryShade", "onPrimary")
    } else {
        ("raised", "control", "border", "text")
    };
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(px(32.))
        .px(px(14.))
        .cursor_pointer()
        .child(pixel_box(c(cx, face), c(cx, border), Some(c(cx, strip))))
        .child(ui(label, c(cx, ink), cx))
        .test_support()
}
