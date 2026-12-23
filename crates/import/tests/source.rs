use serde_json::json;

use super::*;
use crate::support::{at, fixture, import, notes, open};

fn name_of(imported: &Imported) -> Option<String> {
    imported.document.name()
}

#[test]
fn every_source_passes_its_name_on() {
    for (origin, name) in [
        (Origin::BrunoFolder(fixture("bruno-yaml")), "Whisker Café"),
        (Origin::BrunoFolder(fixture("bruno-bru")), "Litter Box"),
        (Origin::File(fixture("insomnia-5.yaml")), "Naps"),
    ] {
        assert_eq!(name_of(&only(origin)).as_deref(), Some(name));
    }
    for loaded in open(Origin::File(fixture("insomnia-4.json"))) {
        let imported = import(&loaded);
        assert_eq!(name_of(&imported).as_deref(), Some(loaded.name()));
        assert!(!imported.document.can_undo());
    }
}

#[test]
fn a_collection_knows_where_it_came_from() {
    let postman = open(Origin::File(fixture("postman.json")));
    assert!(postman[0].is_from_postman());
    assert_eq!(name_of(&import(&postman[0])).as_deref(), Some(postman[0].name()));
    assert!(!open(Origin::File(fixture("insomnia-5.yaml")))[0].is_from_postman());

    let folder = fixture("bruno-bru");
    assert_eq!(Origin::BrunoFolder(folder.clone()).folder(), Some(&*folder));
    assert_eq!(Origin::File(folder.join("bruno.json")).folder(), Some(&*folder));
    assert_eq!(Origin::Postman("1-a".to_owned()).folder(), None);
    let workspace = "wrk_1".to_owned();
    assert_eq!(Origin::InsomniaData { folder, workspace }.folder(), None);
}

fn only(origin: Origin) -> Imported {
    let loaded = open(origin);
    assert_eq!(loaded.len(), 1);
    import(&loaded[0])
}

#[test]
fn a_bruno_yaml_collection_becomes_a_spec() {
    let imported = only(Origin::BrunoFolder(fixture("bruno-yaml")));
    assert_eq!(at(&imported, "/info/title"), "Whisker Café");
    assert_eq!(at(&imported, "/info/version"), "2.1.0");
    assert_eq!(
        at(&imported, "/info/description"),
        "Orders for cats. The old key was [removed]."
    );
    assert_eq!(
        at(&imported, "/servers"),
        &json!([
            { "url": "https://whisker.example/api", "description": "Production" },
            { "url": "http://localhost:3000/api" },
            { "url": "https://test.whisker.example/api" }
        ])
    );
    let paths = at(&imported, "/paths").as_object().unwrap();
    let paths: Vec<&str> = paths.keys().map(String::as_str).collect();
    assert_eq!(paths, ["/cats", "/cats/{catId}", "/photos/{photo}"]);
    assert_eq!(at(&imported, "/security"), &json!([{ "bearerAuth": [] }]));
    assert_eq!(imported.report.requests, 4);
    assert_eq!(imported.report.endpoints, 3);
}

#[test]
fn a_bruno_request_keeps_its_parameters_and_saved_responses() {
    let imported = only(Origin::BrunoFolder(fixture("bruno-yaml")));
    let get = at(&imported, "/paths/~1cats~1{catId}/get");
    assert_eq!(get["tags"], json!(["Cats"]));
    assert_eq!(get["operationId"], "getCat");
    assert_eq!(
        get["parameters"],
        json!([
            { "name": "catId", "in": "path", "required": true, "schema": { "type": "integer" }, "example": 42 },
            { "name": "full", "in": "query", "required": true, "schema": { "type": "boolean" }, "example": true },
            { "name": "page", "in": "query", "schema": { "type": "integer" }, "example": 2 },
            { "name": "api_key", "in": "query", "required": true, "schema": { "type": "string", "format": "password" } },
            { "name": "X-Client", "in": "header", "required": true, "schema": { "type": "string" }, "example": "kitten" }
        ])
    );
    let found = &get["responses"]["200"]["content"]["application/json"];
    assert_eq!(found["example"]["access_token"], "");
    assert_eq!(found["schema"]["properties"]["weight"]["type"], "number");
    assert_eq!(found["schema"]["properties"]["owner"], json!({}));
    assert_eq!(get["responses"]["404"]["description"], "No such cat");
}

#[test]
fn requests_to_the_same_endpoint_are_joined() {
    let imported = only(Origin::BrunoFolder(fixture("bruno-yaml")));
    let post = at(&imported, "/paths/~1cats/post");
    let body = &post["requestBody"]["content"]["application/json"];
    assert_eq!(
        body["examples"],
        json!({
            "Create cat": { "value": { "name": "Miso", "friend": 42, "password": "" } },
            "Create kitten": { "value": { "name": "Mochi", "age": 1 } }
        })
    );
    assert_eq!(body["schema"]["properties"]["age"], json!({ "type": "integer" }));
    assert_eq!(post["security"], json!([{}, { "bearerAuth": [] }]));
}

#[test]
fn a_file_upload_keeps_its_file_field_and_its_key_stays_out() {
    let imported = only(Origin::BrunoFolder(fixture("bruno-yaml")));
    let put = at(&imported, "/paths/~1photos~1{photo}/put");
    let form = &put["requestBody"]["content"]["multipart/form-data"];
    assert_eq!(
        form["schema"]["properties"]["picture"],
        json!({ "type": "string", "format": "binary" })
    );
    assert_eq!(form["example"], json!({ "picture": "", "caption": "A cat" }));
    assert_eq!(
        at(&imported, "/components/securitySchemes/apiKeyAuth"),
        &json!({ "type": "apiKey", "name": "X-Api-Key", "in": "header" })
    );
}

#[test]
fn the_report_says_what_was_left_out() {
    let imported = only(Origin::BrunoFolder(fixture("bruno-yaml")));
    let notes = notes(&imported);
    for expected in [
        "SecretLeftOut | Collection | sign-in details",
        "SecretLeftOut | Collection | the variable sessionThing",
        "SecretLeftOut | Upload | sign-in details",
        "SecretLeftOut | Cats / Get cat | api_key in the query",
        "SecretLeftOut | Cats / Create cat | password in the request body",
        "SecretLeftOut | Cats / Get cat | access_token in the saved response",
        "NotImported | Cats / Create cat | Scripts",
        "NotImported | Live | A WebSocket request",
        "Combined | Cats / Create kitten | Joined with \"Create cat\", which has the same method and path",
    ] {
        assert!(
            notes.iter().any(|note| note.starts_with(expected)),
            "{expected} in {notes:#?}"
        );
    }
    let unreadable = notes.iter().find(|note| note.contains("| Broken |")).unwrap();
    assert!(unreadable.contains("The file can't be read"));
}

#[test]
fn a_bruno_bru_collection_becomes_a_spec() {
    let imported = only(Origin::BrunoFolder(fixture("bruno-bru")));
    assert_eq!(at(&imported, "/info/title"), "Litter Box");
    assert_eq!(at(&imported, "/info/description"), "Everything about the box.");
    assert_eq!(
        at(&imported, "/servers"),
        &json!([{ "url": "http://localhost:8000/api", "description": "Local" }, { "url": "https://litter.example/api" }])
    );
    let clean = at(&imported, "/paths/~1box~1{id}~1clean/post");
    assert_eq!(clean["tags"], json!(["The box"]));
    assert_eq!(clean["description"], "Cleans the box.\n\n- twice");
    assert_eq!(clean["parameters"][0]["example"], 7);
    assert_eq!(clean["parameters"][2]["name"], "slow");
    assert_eq!(clean["parameters"][2].get("required"), None);
    assert_eq!(clean["parameters"][3]["description"], "Where the call comes from");
    assert_eq!(
        clean["requestBody"]["content"]["application/json"]["example"],
        json!({ "scoop": { "size": 3 }, "secret": "" })
    );
    assert_eq!(
        clean["responses"]["201"]["content"]["application/json"]["example"],
        json!({ "clean": true })
    );
    assert_eq!(at(&imported, "/security"), &json!([{ "basicAuth": [] }]));
    let login = at(&imported, "/paths/~1login/post");
    assert_eq!(login["security"], json!([]));
    assert_eq!(
        login["requestBody"]["content"]["application/x-www-form-urlencoded"]["example"],
        json!({ "user": "miso", "password": "" })
    );
    assert!(notes(&imported).contains(&"NotImported | Stream | A gRPC request".to_owned()));
}

#[test]
fn a_postman_export_becomes_a_spec() {
    let imported = only(Origin::File(fixture("postman.json")));
    assert_eq!(at(&imported, "/info/description"), "Snacks");
    assert_eq!(
        at(&imported, "/components/securitySchemes/oauth2/flows/clientCredentials"),
        &json!({ "tokenUrl": "https://id.example/token", "scopes": { "read": "", "write": "" } })
    );
    let list = at(&imported, "/paths/~1v1~1treats/get");
    assert_eq!(list["parameters"][0]["description"], "How many");
    let items = &list["responses"]["200"]["content"]["application/json"]["schema"]["items"]["properties"];
    assert_eq!(items["tags"], json!({ "type": "array", "items": { "type": "string" } }));
    assert_eq!(items["price"], json!({ "type": "number" }));
    let elsewhere = at(&imported, "/paths/~1hook/post");
    assert_eq!(elsewhere["servers"], json!([{ "url": "https://other.example" }]));
    assert_eq!(
        elsewhere["requestBody"]["content"]["application/xml"]["example"],
        "<a password=\"\"/>"
    );
    assert_eq!(
        at(
            &imported,
            "/paths/~1graphql/post/requestBody/content/application~1json/example"
        ),
        &json!({ "query": "query { cats }", "variables": { "n": 1 } })
    );
    let notes = notes(&imported);
    assert!(notes.contains(&"NotImported | Odd | The method PURGE, which OpenAPI can't describe".to_owned()));
}

#[test]
fn paths_that_differ_only_in_a_name_share_one_entry() {
    let imported = only(Origin::File(fixture("postman.json")));
    let treat = at(&imported, "/paths/~1v1~1treats~1{treatId}");
    assert_eq!(treat["put"]["parameters"][0]["name"], "treatId");
    assert_eq!(treat["put"]["security"], json!([]));
    assert_eq!(
        treat["put"]["requestBody"]["content"]["application/json"]["example"]["sign"],
        ""
    );
}

#[test]
fn an_insomnia_5_export_becomes_a_spec() {
    let imported = only(Origin::File(fixture("insomnia-5.yaml")));
    assert_eq!(at(&imported, "/info/description"), "Where cats sleep");
    assert_eq!(
        at(&imported, "/servers"),
        &json!([
            { "url": "http://localhost:9000", "description": "Home" },
            { "url": "https://naps.example", "description": "Work" }
        ])
    );
    let add = at(&imported, "/paths/~1naps/post");
    assert_eq!(
        add["requestBody"]["content"]["application/json"]["example"],
        json!({ "where": "sofa", "id": "<uuid tag>", "jwt": "" })
    );
    assert_eq!(add.get("security"), None);
    assert_eq!(at(&imported, "/paths/~1naps~1{nap-id}/delete/parameters/0/example"), 3);
    let notes = notes(&imported);
    assert!(
        notes.contains(&"NotImported | Beds / Talk | A gRPC request".to_owned()),
        "{notes:#?}"
    );
    assert!(notes.contains(&"NotImported | Beds / Add nap | Scripts".to_owned()));
}

#[test]
fn an_insomnia_4_export_can_hold_several_documents() {
    let loaded = open(Origin::File(fixture("insomnia-4.json")));
    let names: Vec<&str> = loaded.iter().map(Loaded::name).collect();
    assert_eq!(names, ["Toys", "Designed"]);
    let toys = import(&loaded[0]);
    assert_eq!(at(&toys, "/servers/0/url"), "https://toys.example");
    assert_eq!(at(&toys, "/paths/~1mice/post/tags"), &json!(["Mice"]));
    let designed = import(&loaded[1]);
    assert!(designed.document.text().starts_with("# kept\nopenapi: 3.0.3\n"));
}

#[test]
fn insomnia_is_scanned_without_an_account() {
    let listing = find_insomnia(&fixture("insomnia-data")).unwrap();
    assert!(listing.is_installed);
    assert_eq!(listing.collections.len(), 1);
    assert_eq!(listing.collections[0].name, "Purrs");
    assert_eq!(listing.collections[0].detail, "Home · 1 request");
    let imported = only(listing.collections[0].origin.clone());
    assert_eq!(at(&imported, "/servers/0/url"), "https://purr.example");
    assert_eq!(at(&imported, "/paths/~1purr/get/parameters/0").get("example"), None);
}

#[test]
fn an_app_that_is_not_there_has_an_empty_listing() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(find_bruno(folder.path()), Listing::default());
    assert_eq!(find_insomnia(folder.path()).unwrap(), Listing::default());
}

#[test]
fn choosing_a_file_inside_a_bruno_collection_opens_the_whole_collection() {
    for name in [
        "bruno-bru/bruno.json",
        "bruno-bru/Login.bru",
        "bruno-yaml/opencollection.yml",
    ] {
        let loaded = open(Origin::File(fixture(name)));
        assert!(import(&loaded[0]).report.requests > 1, "{name}");
    }
}

#[test]
fn a_bundled_bruno_collection_is_one_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("bundle.yml");
    let text = "opencollection: 1.0.0\ninfo: { name: Bundle }\nitems:\n  - info: { name: A, type: folder }\n    items:\n      - info: { name: Ping, type: http }\n        http: { method: get, url: 'https://a.example/ping' }\n";
    std::fs::write(&path, text).unwrap();
    let imported = only(Origin::File(path));
    assert_eq!(at(&imported, "/paths/~1ping/get/tags"), &json!(["A"]));
}

#[test]
fn files_that_are_not_collections_are_refused() {
    let folder = tempfile::tempdir().unwrap();
    let refuse = |name: &str, text: &str| {
        let path = folder.path().join(name);
        std::fs::write(&path, text).unwrap();
        load(&Origin::File(path)).err().unwrap()
    };
    assert!(matches!(refuse("a.json", "{}"), ImportError::Unrecognized(_)));
    assert!(matches!(refuse("b.json", "{"), ImportError::Malformed { .. }));
    assert!(matches!(refuse("c.yaml", "a: [\n"), ImportError::Malformed { .. }));
    let nested = format!("{}{}", "{\"a\":".repeat(5_000), "}".repeat(5_000));
    assert!(matches!(refuse("d.json", &nested), ImportError::Malformed { .. }));
    let missing = load(&Origin::BrunoFolder(folder.path().join("gone")));
    assert!(matches!(missing.err().unwrap(), ImportError::Unrecognized(_)));
}
