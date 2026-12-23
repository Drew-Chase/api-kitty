use serde_json::json;

use super::*;
use crate::support::import;

#[test]
fn folders_that_contain_each_other_end() {
    let records = Records::new([
        json!({ "_id": "w", "_type": "workspace", "name": "Loop" }),
        json!({ "_id": "a", "_type": "request_group", "parentId": "w", "name": "A" }),
        json!({ "_id": "b", "_type": "request_group", "parentId": "b", "name": "B" }),
        json!({ "_id": "r", "_type": "request", "parentId": "b", "name": "R", "url": "/r" }),
        json!({ "_id": "b", "_type": "request_group", "parentId": "a", "name": "B" }),
    ]);
    assert_eq!(records.requests_in("w"), 1);
    let imported = import(&records.load(&records.workspaces[0]));
    assert_eq!(imported.report.endpoints, 1);
}
