use kitten_spec::Method;

use super::{delete, duplicate};
use crate::state::OperationKey;
use crate::support::{SPEC, at, book_visit, get_cat, spec};

#[test]
fn deleting_the_only_operation_removes_its_path() {
    let mut document = spec(SPEC);
    delete(&mut document, &book_visit()).unwrap();
    assert!(document.get(&at("/paths/~1visits")).is_none());
    assert!(document.text().contains("# local"));
}

#[test]
fn deleting_one_of_two_operations_keeps_the_path() {
    let mut document = spec(SPEC);
    document.add_operation("/visits", Method::Get).unwrap();
    delete(&mut document, &book_visit()).unwrap();
    assert!(document.get(&at("/paths/~1visits/get")).is_some());
    assert!(document.get(&at("/paths/~1visits/post")).is_none());
}

#[test]
fn a_copy_gets_its_own_path_id_and_summary() {
    let text = SPEC.replace(
        "summary: Book a visit",
        "summary: Book a visit\n      operationId: book",
    );
    let mut document = spec(&text);
    let first = duplicate(&mut document, &book_visit()).unwrap().unwrap();
    let second = duplicate(&mut document, &book_visit()).unwrap().unwrap();
    assert_eq!(first, OperationKey::new(Method::Post, "/visits/copy"));
    assert_eq!(second, OperationKey::new(Method::Post, "/visits/copy-2"));
    let copy = document.get(&at("/paths/~1visits~1copy-2/post")).unwrap();
    assert_eq!(copy["operationId"], "bookCopy2");
    assert_eq!(copy["summary"], "Book a visit (copy)");
}

#[test]
fn a_copy_keeps_the_parameters_of_its_path() {
    let mut document = spec(SPEC);
    let shared = serde_json::json!([{ "name": "trace", "in": "header", "schema": { "type": "string" } }]);
    document
        .set(&at("/paths/~1cats~1{catId}/parameters"), shared.clone())
        .unwrap();
    duplicate(&mut document, &get_cat()).unwrap();
    let copied = document.get(&at("/paths/~1cats~1{catId}~1copy/parameters"));
    assert_eq!(copied, Some(&shared));
}
