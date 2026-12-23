use std::cell::Cell;

const CHARACTERS_PER_CHECKPOINT: usize = 256;

pub(super) struct CharacterOffsets<'a> {
    text: &'a str,
    checkpoints: Option<Vec<usize>>,
    last: Cell<Position>,
}

#[derive(Clone, Copy, Default)]
struct Position {
    character: usize,
    byte: usize,
}

impl<'a> CharacterOffsets<'a> {
    pub fn new(text: &'a str) -> Self {
        let checkpoints = (!text.is_ascii()).then(|| {
            text.char_indices()
                .step_by(CHARACTERS_PER_CHECKPOINT)
                .map(|(offset, _)| offset)
                .collect()
        });
        Self {
            text,
            checkpoints,
            last: Cell::default(),
        }
    }

    pub fn byte_offset(&self, character: usize) -> usize {
        let Some(checkpoints) = &self.checkpoints else {
            return character.min(self.text.len());
        };
        let index = character / CHARACTERS_PER_CHECKPOINT;
        let Some(&byte) = checkpoints.get(index) else {
            return self.text.len();
        };
        let checkpoint = Position {
            character: index * CHARACTERS_PER_CHECKPOINT,
            byte,
        };
        let last = self.last.get();
        let is_closer = (checkpoint.character..=character).contains(&last.character);
        let from = if is_closer { last } else { checkpoint };
        let byte = self.text[from.byte..]
            .char_indices()
            .nth(character - from.character)
            .map_or(self.text.len(), |(offset, _)| from.byte + offset);
        self.last.set(Position { character, byte });
        byte
    }
}

#[cfg(test)]
#[path = "../../tests/syntax/offsets.rs"]
mod tests;
