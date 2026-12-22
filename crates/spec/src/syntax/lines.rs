#[derive(Clone, Debug)]
pub(crate) struct LineIndex {
    starts: Vec<usize>,
    length: usize,
}

impl LineIndex {
    pub fn new(text: &str) -> Self {
        let after_breaks = text.match_indices('\n').map(|(offset, _)| offset + 1);
        Self {
            starts: std::iter::once(0).chain(after_breaks).collect(),
            length: text.len(),
        }
    }

    pub fn line_at(&self, offset: usize) -> usize {
        self.starts.partition_point(|start| *start <= offset)
    }

    pub fn contains(&self, line: usize) -> bool {
        let ends_after_break = self.starts.last() == Some(&self.length) && self.starts.len() > 1;
        let count = self.starts.len() - usize::from(ends_after_break);
        (1..=count).contains(&line)
    }
}
