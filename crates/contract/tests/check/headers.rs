use serde_json::json;

use super::*;

#[test]
fn only_required_headers_are_checked() {
    let root = json!({"H": {"required": true}});
    let received = ReceivedResponse {
        method: "GET",
        status: 200,
        headers: &[],
        body: &[],
    };
    let optional = json!({"headers": {"X-A": {}, "Content-Type": {"required": true}}});
    assert_eq!(check(&root, &optional, &received), None);
    let referenced = json!({"headers": {"X-B": {"$ref": "#/H"}}});
    let failed = check(&root, &referenced, &received).unwrap();
    assert_eq!(failed.outcome, CheckOutcome::Failed);
    assert_eq!(failed.details, ["X-B is missing"]);
}
