use kitten_contract::{Check, CheckOutcome};

use super::*;

#[test]
fn a_long_list_of_problems_is_cut_short() {
    let check = Check {
        title: "Body".to_owned(),
        outcome: CheckOutcome::Failed,
        details: vec!["x".repeat(2000); 150],
    };
    let details = details_of(&check);
    assert_eq!(details.len(), MOST_DETAILS + 1);
    assert_eq!(details[MOST_DETAILS], "And 50 more.");
    assert!(details[0].len() <= LONGEST_DETAIL + 3);
}
