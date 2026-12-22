pub mod kind;
pub mod label;
pub mod link;
pub mod summary;
pub mod tree;
pub mod usage;
pub mod value;

const LONGEST_TEXT: usize = 160;

pub fn clip(text: &str) -> String {
    let mut characters = text.chars();
    let mut clipped: String = characters.by_ref().take(LONGEST_TEXT).collect();
    if characters.next().is_some() {
        clipped.push('…');
    }
    clipped
}
