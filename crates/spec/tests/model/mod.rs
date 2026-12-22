use serde_json::json;

use crate::{
    Document, Format, Method, ParameterLocation, SecurityKind, SecurityRequirement,
    whisker_cafe::{at, yaml},
};

fn requirement(scheme: &str) -> SecurityRequirement {
    SecurityRequirement {
        scheme: scheme.to_owned(),
        scopes: Vec::new(),
    }
}

#[test]
fn operations_are_listed_in_file_order() {
    let ids: Vec<_> = yaml()
        .operations()
        .into_iter()
        .filter_map(|operation| operation.operation_id)
        .collect();
    assert_eq!(
        ids,
        [
            "listCats",
            "addCat",
            "getCat",
            "bookVisit",
            "moveVisit",
            "cancelVisit",
            "listTreats"
        ]
    );
}

#[test]
fn an_operation_is_read_in_full() {
    let operation = yaml().operation(&at("/paths/~1visits~1{visitId}/put")).unwrap();
    assert_eq!(
        (operation.method, operation.path.as_str()),
        (Method::Put, "/visits/{visitId}")
    );
    assert_eq!(operation.summary.as_deref(), Some("Move a visit"));
    assert_eq!(operation.tags, ["visits"]);
    assert_eq!(operation.parameters[0].example, Some(json!("visit_8f21")));
    assert!(operation.parameters[0].required);
    assert_eq!(operation.parameters[1].location, ParameterLocation::Query);
    assert!(!operation.parameters[1].required);
    let body = operation.request_body.unwrap();
    assert!(body.required);
    assert_eq!(body.content[0].name, "application/json");
    assert_eq!(operation.responses[1].status, "404");
    assert_eq!(operation.responses[1].pointer, at("/components/responses/NotFound"));
    assert_eq!(operation.responses[1].description, "Nothing has that id");
    assert_eq!(operation.security, [[requirement("cafeToken")]]);
}

#[test]
fn shared_parameters_and_security_are_included() {
    let document = yaml();
    let get_cat = document.operation(&at("/paths/~1cats~1{catId}/get")).unwrap();
    assert_eq!(get_cat.parameters[0].pointer, at("/paths/~1cats~1{catId}/parameters/0"));
    let list_cats = document.operation(&at("/paths/~1cats/get")).unwrap();
    assert_eq!(list_cats.parameters[0].pointer, at("/components/parameters/Limit"));
    assert_eq!(list_cats.responses[0].content[0].examples[0].0, "two");
    let add_cat = document.operation(&at("/paths/~1cats/post")).unwrap();
    assert_eq!(add_cat.security, [[requirement("cafeToken"), requirement("staffKey")]]);
    assert!(
        document
            .operation(&at("/paths/~1treats/get"))
            .unwrap()
            .security
            .is_empty()
    );
    assert_eq!(document.operation(&at("/paths/~1cats")), None);
}

#[test]
fn an_operation_overrides_a_shared_parameter() {
    let text = "paths:\n  /a/{b}:\n    parameters:\n    - {name: b, in: path}\n    get:\n      parameters:\n      - {name: b, in: path, description: own}\n      - {name: b, in: query}\n";
    let operation = Document::parse(text, Format::Yaml).unwrap().operations().remove(0);
    assert_eq!(operation.parameters.len(), 2);
    assert_eq!(operation.parameters[0].description.as_deref(), Some("own"));
}

#[test]
fn servers_tags_schemas_and_security_schemes_are_listed() {
    let document = yaml();
    let servers = document.servers();
    assert_eq!(servers[0].url, "http://localhost:4000");
    assert_eq!(servers[1].variables[0].default, "eu");
    assert_eq!(servers[1].variables[0].allowed, ["eu", "us"]);
    assert_eq!(document.tags(), ["cats", "visits", "treats"]);
    assert_eq!(document.schemas().len(), 7);
    let schemes = document.security_schemes();
    let bearer = SecurityKind::Bearer {
        format: Some("JWT".to_owned()),
    };
    assert_eq!(schemes[0].kind, bearer);
    let api_key = SecurityKind::ApiKey {
        location: ParameterLocation::Header,
        name: "X-Staff-Key".to_owned(),
    };
    assert_eq!(schemes[1].kind, api_key);
}
