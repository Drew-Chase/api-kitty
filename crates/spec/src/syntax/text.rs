pub(crate) fn skip_space_and_comments(text: &str, mut offset: usize) -> usize {
    let bytes = text.as_bytes();
    while let Some(byte) = bytes.get(offset) {
        offset = match byte {
            b' ' | b'\t' | b'\r' | b'\n' => offset + 1,
            b'#' => line_end(text, offset),
            _ if text[offset..].starts_with('\u{feff}') => offset + '\u{feff}'.len_utf8(),
            _ => break,
        };
    }
    offset
}

pub(crate) fn skip_space(text: &str, offset: usize) -> usize {
    text.len() - text[offset..].trim_start().len()
}

pub(crate) fn line_start(text: &str, offset: usize) -> usize {
    text[..offset].rfind('\n').map_or(0, |position| position + 1)
}

pub(crate) fn line_end(text: &str, offset: usize) -> usize {
    let Some(position) = text[offset..].find('\n') else {
        return text.len();
    };
    let end = offset + position;
    let has_carriage_return = position > 0 && text.as_bytes()[end - 1] == b'\r';
    end - usize::from(has_carriage_return)
}

pub(crate) fn next_line(text: &str, offset: usize) -> Option<usize> {
    text[offset..].find('\n').map(|position| offset + position + 1)
}

pub(crate) fn column(text: &str, offset: usize) -> usize {
    before_on_line(text, offset).chars().count()
}

pub(crate) fn before_on_line(text: &str, offset: usize) -> &str {
    text[line_start(text, offset)..offset].trim_start_matches('\u{feff}')
}

pub(crate) fn starts_its_line(text: &str, offset: usize) -> bool {
    text[line_start(text, offset)..offset].trim().is_empty()
}

pub(crate) fn same_line(text: &str, from: usize, to: usize) -> bool {
    !text[from..to].contains('\n')
}

pub(crate) fn indentation(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}
