use super::*;
use crate::support::{SPEC, book_visit, get_cat, snapshot};

fn blocks_for(text: &str, key: &OperationKey) -> Vec<Block> {
    let snapshot = snapshot(text);
    of(&snapshot.outline, snapshot.document.value(), key)
}

#[test]
fn describes_parameters_bodies_and_responses() {
    let blocks = blocks_for(SPEC, &get_cat());
    assert!(matches!(&blocks[0], Block::Title { path, .. } if path == "/cats/{catId}"));
    assert!(blocks.contains(&Block::Section("Parameters")));
    assert!(blocks.iter().any(|block| matches!(
        block,
        Block::Parameter { name, required: true, location: "path", .. } if name == "catId"
    )));
    assert!(blocks.iter().any(|block| matches!(
        block,
        Block::Content { schemas, .. } if schemas == &["Cat"]
    )));
    let blocks = blocks_for(SPEC, &book_visit());
    assert!(blocks.contains(&Block::Section("Request body")));
    assert!(blocks.contains(&Block::Response {
        status: "201".to_owned()
    }));
}

#[test]
fn a_missing_schema_gets_no_link_and_a_missing_operation_says_so() {
    let broken = SPEC.replace("    Cat:\n", "    Dog:\n");
    let blocks = blocks_for(&broken, &get_cat());
    assert!(
        blocks
            .iter()
            .all(|block| !matches!(block, Block::Content { schemas, .. } if !schemas.is_empty()))
    );
    let gone = OperationKey::new(kitten_spec::Method::Put, "/nowhere");
    assert_eq!(
        blocks_for(SPEC, &gone),
        [Block::Paragraph("This endpoint is no longer in the spec.".to_owned())]
    );
}
