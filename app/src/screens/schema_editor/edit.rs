mod keywords;
mod kinds;
mod properties;
mod schemas;
mod values;

use kitten_spec::{Document, OpenApiVersion, Pointer, SpecError};
use serde_json::Value;
use thiserror::Error;

use super::model::kind::Schema;

pub use keywords::{Keyword, set_flag, set_keyword, set_nullable};
pub use kinds::{NewType, change_type};
pub use properties::{NewProperty, add_property, remove_property, rename_property, set_required};
pub use schemas::{Deletion, add_schema, delete_schema, rename_schema, schema_pointer};
pub use values::{add_allowed_value, remove_allowed_value};

pub type Edited<T> = Result<Result<T, Refusal>, SpecError>;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum Refusal {
    #[error("This changed in the spec while you were editing it, so your change was not made. Check it and try again.")]
    Outdated,
    #[error("This is no longer in the spec.")]
    Gone,
    #[error("Enter a name.")]
    NoName,
    #[error("There is already a property called \"{0}\". Choose another name.")]
    PropertyExists(String),
    #[error("There is already a schema called \"{0}\". Choose another name.")]
    SchemaExists(String),
    #[error("Use only letters, numbers, dots, dashes and underscores in a schema name.")]
    BadSchemaName,
    #[error("\"{0}\" isn't written as a list here. Fix it in the source view first.")]
    NotAList(&'static str),
    #[error("\"{0}\" is already an allowed value.")]
    ValueExists(String),
}

macro_rules! accept {
    ($checked:expr) => {
        match $checked {
            Ok(value) => value,
            Err(refusal) => return Ok(Err(refusal)),
        }
    };
}
pub(super) use accept;

pub fn version_of(spec: &Document) -> OpenApiVersion {
    spec.version().unwrap_or(OpenApiVersion::V3_1)
}

fn keywords_at<'a>(spec: &'a Document, at: &Pointer) -> Result<&'a Schema, Refusal> {
    spec.get(at).and_then(Value::as_object).ok_or(Refusal::Gone)
}

fn list_at<'a>(schema: &'a Schema, keyword: &'static str) -> Result<&'a [Value], Refusal> {
    match schema.get(keyword) {
        Some(Value::Array(values)) => Ok(values),
        Some(_) => Err(Refusal::NotAList(keyword)),
        None => Ok(&[]),
    }
}

fn remove_from_list(
    spec: &mut Document,
    list: &Pointer,
    count: usize,
    unwanted: impl DoubleEndedIterator<Item = usize>,
) -> Result<(), SpecError> {
    let unwanted: Vec<usize> = unwanted.collect();
    if unwanted.is_empty() {
        return Ok(());
    }
    if unwanted.len() == count {
        return spec.remove(list);
    }
    unwanted
        .into_iter()
        .rev()
        .try_for_each(|index| spec.remove(&list.child(index)))
}

fn positions<'a>(
    values: &'a [Value],
    wanted: impl Fn(&Value) -> bool + 'a,
) -> impl DoubleEndedIterator<Item = usize> + 'a {
    let found = values.iter().enumerate().filter(move |(_, value)| wanted(value));
    found.map(|(index, _)| index)
}

#[cfg(test)]
#[path = "../../../tests/screens/schema_editor/edit/mod.rs"]
pub(super) mod tests;
