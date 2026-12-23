use super::*;

#[test]
fn only_web_pages_open() {
    assert!(is_page("https://example.com/notes"));
    for link in ["file:///etc/passwd", "javascript:alert(1)", "steam://run/1", "notes.md"] {
        assert!(!is_page(link), "{link}");
    }
}
