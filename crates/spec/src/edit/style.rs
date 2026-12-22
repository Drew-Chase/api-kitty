use crate::{
    Format,
    syntax::{Child, Kind, Layout, Node, ScalarStyle, Shape, text},
};

#[derive(Clone, Debug)]
pub(super) struct Style {
    pub newline: &'static str,
    pub step: usize,
    pub sequence_offset: usize,
    pub quote: Quote,
    pub notation: Notation,
    pub is_cautious: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Quote {
    Single,
    Double,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Notation {
    Yaml,
    Json { indent: String, spacing: Spacing },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Spacing {
    Lines,
    OneLine,
    Minified,
}

impl Style {
    pub fn detect(text: &str, format: Format, root: &Node) -> Self {
        let habits = Habits::of(text, root);
        let step = habits.step.unwrap_or(2);
        Self {
            newline: newline(text),
            step,
            sequence_offset: habits.sequence_offset.unwrap_or(step),
            quote: if habits.double_quoted > habits.single_quoted {
                Quote::Double
            } else {
                Quote::Single
            },
            notation: if format == Format::Json || looks_like_json(root) {
                json_notation(text, root)
            } else {
                Notation::Yaml
            },
            is_cautious: false,
        }
    }

    pub fn cautious(&self) -> Self {
        Self {
            is_cautious: true,
            ..self.clone()
        }
    }
}

#[derive(Default)]
struct Habits {
    step: Option<usize>,
    sequence_offset: Option<usize>,
    single_quoted: usize,
    double_quoted: usize,
}

impl Habits {
    fn of(text: &str, root: &Node) -> Self {
        let mut habits = Self::default();
        habits.observe(text, root);
        habits
    }

    fn observe(&mut self, text: &str, node: &Node) {
        match &node.kind {
            Kind::Scalar(scalar) => self.observe_quote(scalar.style),
            Kind::Collection(collection) => collection.children.iter().for_each(|child| {
                child.key.iter().for_each(|key| self.observe_quote(key.style));
                self.observe_indentation(text, child);
                self.observe(text, &child.node);
            }),
            Kind::Alias(_) => {}
        }
    }

    fn observe_quote(&mut self, style: ScalarStyle) {
        match style {
            ScalarStyle::SingleQuoted => self.single_quoted += 1,
            ScalarStyle::DoubleQuoted => self.double_quoted += 1,
            ScalarStyle::Plain | ScalarStyle::Block => {}
        }
    }

    fn observe_indentation(&mut self, text: &str, child: &Child) {
        let Some(inner) = child.node.collection() else { return };
        let is_known = match inner.shape {
            Shape::Mapping => self.step.is_some(),
            Shape::Sequence => self.sequence_offset.is_some(),
        };
        if is_known || inner.layout != Layout::Block || child.key.is_none() {
            return;
        }
        let Some(first) = inner.children.first() else { return };
        let offset = text::column(text, first.start).checked_sub(text::column(text, child.start));
        match inner.shape {
            Shape::Mapping => self.step = offset.filter(|step| *step > 0),
            Shape::Sequence => self.sequence_offset = offset,
        }
    }
}

fn newline(text: &str) -> &'static str {
    let first_break = text.find('\n').unwrap_or_default();
    if text[..first_break].ends_with('\r') {
        "\r\n"
    } else {
        "\n"
    }
}

fn looks_like_json(root: &Node) -> bool {
    root.collection().is_some_and(|root| {
        let keys = root.children.iter().filter_map(|child| child.key.as_ref());
        root.layout == Layout::Flow
            && keys
                .map(|key| key.style)
                .all(|style| style == ScalarStyle::DoubleQuoted)
    })
}

fn json_notation(text: &str, root: &Node) -> Notation {
    let first = root.collection().and_then(|root| root.children.first());
    let before_first = first.map(|child| text::before_on_line(text, child.start));
    let indent = before_first.filter(|before| !before.is_empty() && before.trim().is_empty());
    let spacing = match first {
        Some(_) if text.trim().contains('\n') => Spacing::Lines,
        Some(child) if text[child.value_from..].starts_with(' ') => Spacing::OneLine,
        Some(_) => Spacing::Minified,
        None => Spacing::Lines,
    };
    Notation::Json {
        indent: indent.unwrap_or("  ").to_owned(),
        spacing,
    }
}
