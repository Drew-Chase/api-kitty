mod document;
mod edit;
mod error;
mod files;
mod history;
mod model;
mod name;
mod pointer;
mod problems;
mod refactor;
mod references;
mod syntax;

pub use document::{DiskChange, Document, parse_value};
pub use error::SpecError;
pub use model::{
    MediaType, Method, NamedSchema, OpenApiVersion, Operation, Parameter, ParameterLocation, RequestBody, Response,
    SecurityKind, SecurityRequirement, SecurityScheme, Server, ServerVariable,
};
pub use name::NAME_KEY;
pub use pointer::Pointer;
pub use problems::{Fix, Problem, Severity};
pub use syntax::Format;

#[cfg(test)]
#[path = "../tests/whisker_cafe.rs"]
mod whisker_cafe;

#[cfg(test)]
#[path = "../tests/random_edits.rs"]
mod random_edits;

#[cfg(test)]
#[path = "../tests/hostile_input.rs"]
mod hostile_input;
