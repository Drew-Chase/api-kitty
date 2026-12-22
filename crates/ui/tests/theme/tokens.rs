use super::Tokens;

#[test]
fn the_embedded_tokens_load() {
    let tokens = Tokens::embedded();
    assert_eq!(tokens.font.code, 13.);
    assert_ne!(tokens.color.dark.bg, tokens.color.light.bg);
}

#[test]
fn an_unknown_color_is_refused() {
    let json = super::EMBEDDED.replacen("\"bg\"", "\"wallpaper\": \"#000000\", \"bg\"", 1);
    assert!(Tokens::parse(&json).is_err());
}
