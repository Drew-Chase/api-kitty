use super::*;

#[test]
fn templates_become_plain_variables() {
    for (text, expected) in [
        ("{{ _.a.b }}/{{c}}", "{{a.b}}/{{c}}"),
        ("{{ _['x-y'] }}", "{{x-y}}"),
        ("{{ _[\\\"x-y\\\"] }}", "{{x-y}}"),
        ("{% uuid 'v4' %}", "{{uuid tag}}"),
        ("{% x '50%' %}!", "{{x tag}}!"),
        ("plain", "plain"),
    ] {
        assert_eq!(plain(text), expected);
    }
}
