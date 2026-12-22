use crate::{
    Pointer, SpecError,
    syntax::{Child, Collection, Kind, Node, Parsed},
};

#[derive(Clone, Copy)]
pub(super) struct Place<'a> {
    pub owner: Option<(&'a Collection, usize)>,
    pub node: &'a Node,
    pub inside_shared: bool,
    pub is_shared: bool,
}

impl<'a> Place<'a> {
    pub fn child(&self) -> Option<&'a Child> {
        self.owner.map(|(collection, index)| &collection.children[index])
    }
}

pub(super) enum Missing {
    NotFound,
    Merged,
    BehindAlias,
}

impl Missing {
    pub fn into_error(self, at: &Pointer) -> SpecError {
        match self {
            Self::NotFound => SpecError::NotFound(at.clone()),
            Self::Merged | Self::BehindAlias => SpecError::Shared(at.clone()),
        }
    }
}

pub(super) fn locate<'a>(parsed: &'a Parsed, at: &Pointer) -> Result<Place<'a>, Missing> {
    let is_shared = |node: &Node| {
        node.anchor
            .is_some_and(|anchor| parsed.aliased_anchors.contains(&anchor))
    };
    let mut place = Place {
        owner: None,
        node: &parsed.root,
        inside_shared: false,
        is_shared: is_shared(&parsed.root),
    };
    let last = at.segments().len().saturating_sub(1);
    for (depth, segment) in at.segments().iter().enumerate() {
        let collection = match &place.node.kind {
            Kind::Alias(_) => return Err(Missing::BehindAlias),
            Kind::Collection(collection) => collection,
            Kind::Scalar(_) => return Err(Missing::NotFound),
        };
        let index = collection.position(segment).ok_or(match collection.has_merge() {
            true if depth == last => Missing::Merged,
            true => Missing::BehindAlias,
            false => Missing::NotFound,
        })?;
        let node = &collection.children[index].node;
        place = Place {
            owner: Some((collection, index)),
            node,
            inside_shared: place.inside_shared || place.is_shared,
            is_shared: is_shared(node),
        };
    }
    Ok(place)
}
