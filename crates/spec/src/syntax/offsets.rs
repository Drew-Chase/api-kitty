const CHARACTERS_PER_CHECKPOINT: usize = 256;

pub(super) struct CharacterOffsets<'a> {
    text: &'a str,
    checkpoints: Option<Vec<usize>>,
}

impl<'a> CharacterOffsets<'a> {
    pub fn new(text: &'a str) -> Self {
        let checkpoints = (!text.is_ascii()).then(|| {
            text.char_indices()
                .step_by(CHARACTERS_PER_CHECKPOINT)
                .map(|(offset, _)| offset)
                .collect()
        });
        Self { text, checkpoints }
    }

    pub fn byte_offset(&self, character: usize) -> usize {
        let Some(checkpoints) = &self.checkpoints else {
            return character.min(self.text.len());
        };
        let Some(&checkpoint) = checkpoints.get(character / CHARACTERS_PER_CHECKPOINT) else {
            return self.text.len();
        };
        self.text[checkpoint..]
            .char_indices()
            .nth(character % CHARACTERS_PER_CHECKPOINT)
            .map_or(self.text.len(), |(offset, _)| checkpoint + offset)
    }
}
