use super::closest;

#[test]
fn small_mistakes_are_recognised() {
    let names = ["Cat", "Problem", "Visit", "VisitInput"];
    let suggest = |name| closest(name, names.into_iter());
    assert_eq!(suggest("Problm"), Some("Problem"));
    assert_eq!(suggest("visit"), Some("Visit"));
    assert_eq!(suggest("VistInput"), Some("VisitInput"));
    assert_eq!(suggest("Treat"), None);
    assert_eq!(suggest(""), None);
}
