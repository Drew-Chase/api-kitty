use kitten_spec::Method;

use super::{Level, ParameterId, Part, Place, endpoint_at, shared_name};
use crate::state::OperationKey;
use crate::support::{at, spec};

const SPEC: &str = "\
openapi: 3.1.0
paths:
  /cats:
    parameters:
      - $ref: '#/components/parameters/Page'
    get:
      parameters:
        - { name: a, in: query }
        - { name: b, in: query }
      responses:
        '200': { $ref: '#/components/responses/Cats', description: Here }
        '404': { $ref: '#/components/responses/Cats' }
  /dogs:
    $ref: '#/components/pathItems/Dogs'
components:
  parameters:
    Page: { name: page, in: query }
  responses:
    Cats: { description: Everywhere }
  pathItems:
    Dogs:
      get: { responses: {} }
";

fn cats() -> OperationKey {
    OperationKey::new(Method::Get, "/cats")
}

fn query(level: Level, index: usize, name: &str) -> Place {
    let (name, location) = (name.to_owned(), "query".to_owned());
    let id = ParameterId {
        level,
        index,
        name,
        location,
    };
    Place::new(&cats(), Part::Parameter(id))
}

#[test]
fn a_parameter_is_found_after_others_moved_it() {
    let mut spec = spec(SPEC);
    let place = query(Level::Endpoint, 1, "b");
    assert_eq!(place.written_at(&spec), Some(at("/paths/~1cats/get/parameters/1")));
    spec.remove(&at("/paths/~1cats/get/parameters/0")).unwrap();
    assert_eq!(place.written_at(&spec), Some(at("/paths/~1cats/get/parameters/0")));
    spec.remove(&at("/paths/~1cats/get/parameters/0")).unwrap();
    assert_eq!(place.written_at(&spec), None);
}

#[test]
fn a_shared_parameter_resolves_to_its_component() {
    let spec = spec(SPEC);
    let place = query(Level::Path, 0, "page");
    let written = place.written_at(&spec).unwrap();
    let resolved = place.resolved_at(&spec).unwrap();
    assert_eq!(written, at("/paths/~1cats/parameters/0"));
    assert_eq!(resolved, at("/components/parameters/Page"));
    assert_eq!(shared_name(&written, &resolved).as_deref(), Some("Page"));
    assert_eq!(shared_name(&written, &written), None);
}

#[test]
fn a_description_beside_a_reference_wins_in_3_1_only() {
    let own = Place::new(&cats(), Part::Response("200".into()));
    let shared = Place::new(&cats(), Part::Response("404".into()));
    let written = at("/paths/~1cats/get/responses/200/description");
    let component = at("/components/responses/Cats/description");
    let newer = spec(SPEC);
    assert_eq!(own.field_at(&newer, "description"), Some(written));
    assert_eq!(shared.field_at(&newer, "description"), Some(component.clone()));
    let older = spec(&SPEC.replace("3.1.0", "3.0.3"));
    assert_eq!(own.field_at(&older, "description"), Some(component));
}

#[test]
fn a_shared_path_is_followed() {
    let key = OperationKey::new(Method::Get, "/dogs");
    assert_eq!(
        endpoint_at(&spec(SPEC), &key),
        Some(at("/components/pathItems/Dogs/get"))
    );
}
