use std::sync::{Arc, LazyLock};

use gpui_kit::{
    AnyElement, App, Font, FontFeatures, FontWeight, Hsla, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, StyledText, TextRun, UnderlineStyle, Window, div, font, prelude::FluentBuilder, px,
};

use crate::{
    fonts,
    theme::{InterfaceFont, Theme},
};

const LARGE_TEXT: f32 = 22.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TextRole {
    Display,
    Heading,
    Subheading,
    Label,
    Code,
    Note,
}

impl TextRole {
    fn is_interface(self) -> bool {
        !matches!(self, Self::Code | Self::Note)
    }

    fn size(self, interface_font: InterfaceFont) -> f32 {
        match self {
            Self::Display => 40.,
            Self::Heading => 22.,
            Self::Subheading => interface_font.control_size(),
            Self::Label => interface_font.label_size(),
            Self::Code => 13.,
            Self::Note => 12.,
        }
    }

    fn line_height(self) -> f32 {
        match self {
            Self::Display => 44.,
            Self::Heading => 28.,
            Self::Subheading | Self::Label | Self::Code | Self::Note => 20.,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Overflow {
    Visible,
    Truncate,
    Wrap,
}

pub fn display(content: impl Into<SharedString>) -> Text {
    Text::new(content, TextRole::Display)
}

pub fn heading(content: impl Into<SharedString>) -> Text {
    Text::new(content, TextRole::Heading)
}

pub fn subheading(content: impl Into<SharedString>) -> Text {
    Text::new(content, TextRole::Subheading)
}

pub fn label(content: impl Into<SharedString>) -> Text {
    Text::new(content, TextRole::Label)
}

pub fn code(content: impl Into<SharedString>) -> Text {
    Text::new(content, TextRole::Code)
}

pub fn note(content: impl Into<SharedString>) -> Text {
    Text::new(content, TextRole::Note)
}

#[derive(Clone, IntoElement)]
pub struct Text {
    content: SharedString,
    role: TextRole,
    color: Option<Hsla>,
    size: Option<f32>,
    interface_font: Option<InterfaceFont>,
    bold: bool,
    underlined: bool,
    overflow: Overflow,
}

impl Text {
    fn new(content: impl Into<SharedString>, role: TextRole) -> Self {
        Self {
            content: content.into(),
            role,
            color: None,
            size: None,
            interface_font: None,
            bold: false,
            underlined: false,
            overflow: Overflow::Visible,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn size(mut self, pixels: f32) -> Self {
        self.size = Some(pixels);
        self
    }

    pub fn in_font(mut self, interface_font: InterfaceFont) -> Self {
        self.interface_font = Some(interface_font);
        self
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub fn underlined(mut self) -> Self {
        self.underlined = true;
        self
    }

    pub fn truncate(mut self) -> Self {
        self.overflow = Overflow::Truncate;
        self
    }

    pub fn wrap(mut self) -> Self {
        self.overflow = Overflow::Wrap;
        self
    }

    fn weight(&self) -> FontWeight {
        match (self.bold, self.role.is_interface()) {
            (true, _) => FontWeight::BOLD,
            (false, true) => FontWeight::MEDIUM,
            (false, false) => FontWeight::NORMAL,
        }
    }

    fn runs(&self, interface_font: InterfaceFont, color: Hsla) -> Vec<TextRun> {
        let weight = self.weight();
        let underline = self.underlined.then(|| UnderlineStyle {
            thickness: px(1.),
            color: Some(color),
            wavy: false,
        });
        let run = |len, family| TextRun {
            len,
            font: weighted(family, weight),
            color,
            background_color: None,
            underline,
            strikethrough: None,
        };
        if !self.role.is_interface() {
            return vec![run(self.content.len(), fonts::MONO)];
        }
        match interface_font {
            InterfaceFont::Pixel => digit_runs(&self.content)
                .into_iter()
                .map(|(kind, len)| run(len, kind.family()))
                .collect(),
            other => vec![run(self.content.len(), other.family())],
        }
    }
}

impl RenderOnce for Text {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let interface_font = self.interface_font.unwrap_or(Theme::global(cx).interface_font);
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        let size = self.size.unwrap_or_else(|| self.role.size(interface_font));
        let runs = self.runs(interface_font, color);
        let overflow = self.overflow;
        let content = self.content.clone();
        let layer = move || -> AnyElement {
            div()
                .map(|layer| match overflow {
                    Overflow::Visible => layer.whitespace_nowrap(),
                    Overflow::Truncate => layer.w_full().truncate(),
                    Overflow::Wrap => layer.w_full().whitespace_normal(),
                })
                .child(StyledText::new(content.clone()).with_runs(runs.clone()))
                .into_any_element()
        };
        div()
            .relative()
            .text_size(px(size))
            .line_height(px(self.role.line_height().max(size)))
            .map(|text| match overflow {
                Overflow::Visible => text.flex_none(),
                Overflow::Truncate | Overflow::Wrap => text.min_w_0(),
            })
            .child(layer())
            .children(thickening(self.bold, size).map(|shift| {
                div()
                    .absolute()
                    .top_0()
                    .left(px(shift))
                    .right(px(-shift))
                    .child(layer())
            }))
    }
}

pub(crate) fn weighted(family: &'static str, weight: FontWeight) -> Font {
    Font {
        weight,
        features: without_ligatures(),
        ..font(family)
    }
}

fn without_ligatures() -> FontFeatures {
    static FEATURES: LazyLock<FontFeatures> =
        LazyLock::new(|| FontFeatures(Arc::new(vec![("calt".to_owned(), 0), ("liga".to_owned(), 0)])));
    FEATURES.clone()
}

fn thickening(bold: bool, size: f32) -> Option<f32> {
    let shift = if size >= LARGE_TEXT { 1. } else { 0.5 };
    (bold && fonts::DRAWS_ONLY_DEFAULT_WEIGHT).then_some(shift)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunKind {
    Letters,
    Digits,
}

impl RunKind {
    fn of(character: char) -> Self {
        if character.is_ascii_digit() {
            Self::Digits
        } else {
            Self::Letters
        }
    }

    fn family(self) -> &'static str {
        match self {
            Self::Letters => fonts::PIXEL,
            Self::Digits => fonts::MONO,
        }
    }
}

fn digit_runs(text: &str) -> Vec<(RunKind, usize)> {
    let mut runs: Vec<(RunKind, usize)> = Vec::new();
    for character in text.chars() {
        let kind = RunKind::of(character);
        match runs.last_mut() {
            Some((last, len)) if *last == kind => *len += character.len_utf8(),
            _ => runs.push((kind, character.len_utf8())),
        }
    }
    runs
}

#[cfg(test)]
#[path = "../tests/text.rs"]
mod tests;
