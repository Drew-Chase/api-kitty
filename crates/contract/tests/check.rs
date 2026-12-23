use serde_json::{Value, json};

use super::*;

fn root() -> Value {
    json!({"components": {
        "schemas": {"Visit": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string", "readOnly": true}}}},
        "responses": {"Napping": {"description": "That cat is napping", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Problm"}}}}}
    }})
}

fn operation() -> Value {
    json!({"responses": {
        "201": {"content": {"application/json": {"schema": {"$ref": "#/components/schemas/Visit"}}}, "headers": {"Location": {"required": true}}},
        "204": {"description": "Nothing"},
        "409": {"$ref": "#/components/responses/Napping"}
    }})
}

fn report(status: u16, headers: &[(&str, &str)], body: &str) -> ResponseReport {
    report_for("GET", status, headers, body)
}

fn report_for(method: &str, status: u16, headers: &[(&str, &str)], body: &str) -> ResponseReport {
    let headers: Vec<(String, String)> = headers
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    let received = ReceivedResponse {
        method,
        status,
        headers: &headers,
        body: body.as_bytes(),
    };
    check_response(&root(), &operation(), &received, Dialect::OpenApi3_0)
}

fn titles(report: &ResponseReport) -> Vec<&str> {
    report.checks.iter().map(|check| check.title.as_str()).collect()
}

#[test]
fn a_good_response_passes_every_check() {
    let headers = [
        ("Content-Type", "application/json; charset=utf-8"),
        ("location", "/v/1"),
    ];
    let report = report(201, &headers, r#"{"id": "visit_1"}"#);
    assert!(report.described);
    assert_eq!(
        titles(&report),
        [
            "Status 201 is described in the spec",
            "Body matches the Visit schema",
            "Content type matches",
            "Required headers are present"
        ]
    );
    assert!(report.checks.iter().all(|check| check.outcome == CheckOutcome::Passed));
}

#[test]
fn problems_are_listed_under_their_check() {
    let report = report(201, &[("content-type", "application/json")], "{}");
    assert_eq!(report.checks[1].title, "Body doesn't match the Visit schema");
    assert_eq!(report.checks[1].details, ["id: is missing, but the spec requires it"]);
    assert_eq!(report.checks[3].details, ["Location is missing"]);
}

#[test]
fn an_unknown_status_is_not_described() {
    let report = report(500, &[], "{}");
    assert!(!report.described);
    assert_eq!(titles(&report), ["Status 500 is not in the spec"]);
    assert_eq!(report.checks[0].outcome, CheckOutcome::Failed);
}

#[test]
fn a_broken_reference_skips_the_body() {
    let report = report(409, &[("content-type", "application/json")], "{}");
    assert_eq!(report.checks[1].outcome, CheckOutcome::Skipped);
    assert!(report.checks[1].title.contains("Problm"));
}

#[test]
fn an_undescribed_body_is_noted() {
    assert_eq!(report(204, &[], "").checks.len(), 1);
    assert_eq!(report(204, &[], "x").checks[1].outcome, CheckOutcome::Skipped);
}

#[test]
fn a_response_that_refers_nowhere_is_still_described() {
    let operation = json!({"responses": {"200": {"$ref": "#/components/responses/Missing"}}});
    let received = ReceivedResponse {
        method: "GET",
        status: 200,
        headers: &[],
        body: &[],
    };
    let report = check_response(&root(), &operation, &received, Dialect::OpenApi3_1);
    assert!(report.described);
    assert_eq!(report.checks[1].outcome, CheckOutcome::Skipped);
}

#[test]
fn a_head_response_may_leave_out_its_body_and_content_type() {
    let head = |headers: &[(&str, &str)]| report_for("HEAD", 201, headers, "");
    let bare = head(&[("location", "/v/1")]);
    assert!(bare.checks.iter().all(|check| check.outcome != CheckOutcome::Failed));
    assert_eq!(bare.checks[1].outcome, CheckOutcome::Skipped);

    let wrong_type = head(&[("location", "/v/1"), ("content-type", "text/html")]);
    assert_eq!(wrong_type.checks[2].title, "Content type doesn't match");
    let json = [("location", "/v/1"), ("content-type", "application/json")];
    assert_eq!(report(201, &json, "").checks[1].details, ["The body is empty"]);
    assert!(
        head(&json)
            .checks
            .iter()
            .all(|check| check.outcome != CheckOutcome::Failed)
    );
}
