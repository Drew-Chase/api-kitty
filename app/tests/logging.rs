use tracing::Level;

use super::targets;

#[test]
fn only_the_app_can_be_made_more_talkative() {
    let targets = targets(Some("trace"));
    assert!(targets.would_enable("kitten_http::client", &Level::TRACE));
    assert!(!targets.would_enable("h2::codec", &Level::INFO));
    assert!(targets.would_enable("h2::codec", &Level::WARN));
}

#[test]
fn directives_for_other_libraries_are_ignored() {
    let targets = targets(Some("h2=trace"));
    assert!(!targets.would_enable("h2", &Level::DEBUG));
    assert!(targets.would_enable("api_kitten", &Level::INFO));
}
