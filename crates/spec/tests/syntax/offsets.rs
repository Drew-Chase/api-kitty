use super::CharacterOffsets;

fn expected(text: &str, character: usize) -> usize {
    text.char_indices()
        .nth(character)
        .map_or(text.len(), |(offset, _)| offset)
}

#[test]
fn offsets_are_right_in_any_order() {
    for text in ["plain ".repeat(200), "é🐈a\n".repeat(300), "a".repeat(256) + "é"] {
        let count = text.chars().count();
        let offsets = CharacterOffsets::new(&text);
        let forwards = 0..count + 3;
        let backwards = (0..count + 3).rev();
        let jumping = (0..count + 3).map(|index| index * 7919 % (count + 3));
        for character in forwards.chain(backwards).chain(jumping) {
            assert_eq!(
                offsets.byte_offset(character),
                expected(&text, character),
                "{character}"
            );
        }
    }
}
