#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub start: usize,
    pub end: usize,
    pub anchor: Option<usize>,
    pub kind: Kind,
}

#[derive(Clone, Debug)]
pub(crate) enum Kind {
    Scalar(Scalar),
    Alias(usize),
    Collection(Collection),
}

#[derive(Clone, Debug)]
pub(crate) struct Scalar {
    pub text: String,
    pub style: ScalarStyle,
    pub forced_string: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScalarStyle {
    Plain,
    SingleQuoted,
    DoubleQuoted,
    Block,
}

#[derive(Clone, Debug)]
pub(crate) struct Collection {
    pub shape: Shape,
    pub layout: Layout,
    pub children: Vec<Child>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Mapping,
    Sequence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    Block,
    Flow,
    UnbracedPair,
}

#[derive(Clone, Debug)]
pub(crate) struct Child {
    pub start: usize,
    pub key: Option<Key>,
    pub value_from: usize,
    pub has_colon: bool,
    pub node: Node,
}

#[derive(Clone, Debug)]
pub(crate) struct Key {
    pub text: String,
    pub start: usize,
    pub end: usize,
    pub style: ScalarStyle,
}

impl Node {
    pub fn absent(at: usize) -> Self {
        let scalar = Scalar {
            text: String::new(),
            style: ScalarStyle::Plain,
            forced_string: false,
        };
        Self {
            start: at,
            end: at,
            anchor: None,
            kind: Kind::Scalar(scalar),
        }
    }

    pub fn is_absent(&self) -> bool {
        self.start == self.end && matches!(self.kind, Kind::Scalar(_))
    }

    pub fn collection(&self) -> Option<&Collection> {
        match &self.kind {
            Kind::Collection(collection) => Some(collection),
            _ => None,
        }
    }

    pub fn scalar_style(&self) -> Option<ScalarStyle> {
        match &self.kind {
            Kind::Scalar(scalar) if !self.is_absent() => Some(scalar.style),
            _ => None,
        }
    }

    pub fn is_block(&self) -> bool {
        match &self.kind {
            Kind::Scalar(scalar) => scalar.style == ScalarStyle::Block,
            Kind::Collection(collection) => collection.layout == Layout::Block,
            Kind::Alias(_) => false,
        }
    }
}

impl Collection {
    pub fn position(&self, segment: &str) -> Option<usize> {
        match self.shape {
            Shape::Mapping => self.children.iter().position(|child| child.key_text() == Some(segment)),
            Shape::Sequence => crate::pointer::array_index(segment).filter(|index| *index < self.children.len()),
        }
    }

    pub fn has_merge(&self) -> bool {
        self.children.iter().any(Child::is_merge)
    }
}

impl Child {
    pub fn key_text(&self) -> Option<&str> {
        self.key.as_ref().map(|key| key.text.as_str())
    }

    pub fn end(&self) -> usize {
        self.node.end.max(self.value_from)
    }

    pub fn is_merge(&self) -> bool {
        let named_merge = |key: &Key| key.text == "<<" && key.style == ScalarStyle::Plain;
        let is_scalar = matches!(self.node.kind, Kind::Scalar(_));
        self.key.as_ref().is_some_and(named_merge) && !is_scalar
    }
}
