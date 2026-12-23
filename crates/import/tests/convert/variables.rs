use super::*;

fn scope<'a>(variables: &'a [Variable], secret: &'a HashSet<String>) -> Scope<'a> {
    Scope::new(secret).with(variables)
}

#[test]
fn text_is_split_at_its_variables() {
    assert_eq!(
        pieces("a{{ b }}/{{c}}{{"),
        [
            Piece::Text("a"),
            Piece::Variable("b"),
            Piece::Text("/"),
            Piece::Variable("c"),
            Piece::Text("{{")
        ]
    );
    assert_eq!(pieces("{\"a\":{\"b\":1}}"), [Piece::Text("{\"a\":{\"b\":1}}")]);
    assert_eq!(
        pieces("{{{a}}}é"),
        [Piece::Text("{"), Piece::Variable("a"), Piece::Text("}é")]
    );
    assert!(pieces("").is_empty());
}

#[test]
fn later_layers_win_and_disabled_values_are_kept_apart() {
    let secret = HashSet::new();
    let outer = [Variable::new("a", "1"), Variable::new("b", "{{a}}!")];
    let off = Variable {
        enabled: false,
        ..Variable::new("a", "3")
    };
    let inner = [Variable::new("a", "2"), off];
    let scope = scope(&outer, &secret).with(&inner);
    assert_eq!(scope.resolve("{{b}}"), Lookup::Known("2!".to_owned()));
    assert_eq!(scope.disabled_values("a"), ["3"]);
    assert_eq!(scope.resolve("{{gone}}"), Lookup::Missing);
}

#[test]
fn a_value_built_from_a_secret_is_secret() {
    let secret = HashSet::from(["key".to_owned()]);
    let variables = [Variable::new("key", "x"), Variable::new("url", "http://a/{{key}}")];
    assert_eq!(scope(&variables, &secret).resolve("{{url}}"), Lookup::Secret);
}

#[test]
fn loops_and_values_that_grow_without_end_stop() {
    let secret = HashSet::new();
    let looped = [Variable::new("a", "{{b}}"), Variable::new("b", "{{a}}")];
    assert_eq!(scope(&looped, &secret).resolve("{{a}}"), Lookup::Missing);
    let names = ["a", "b", "c", "d", "e", "f", "g"];
    let growing: Vec<Variable> = names
        .windows(2)
        .map(|pair| Variable::new(pair[0], format!("{{{{{}}}}}", pair[1]).repeat(1_000)))
        .chain([Variable::new("g", "x".repeat(1_000))])
        .collect();
    assert_eq!(scope(&growing, &secret).resolve("{{a}}"), Lookup::Missing);
}
