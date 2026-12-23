const ELLIPSIS: char = '…';

pub fn shorten_path(path: &str, max_chars: usize) -> String {
    if path.chars().count() <= max_chars {
        return path.to_owned();
    }
    let name_start = path.rfind(['/', '\\']).unwrap_or(0);
    let name = &path[name_start..];
    let name_chars = name.chars().count();
    if name_chars + 2 > max_chars {
        let kept = max_chars.saturating_sub(1);
        return format!("{ELLIPSIS}{}", last_chars(path, kept));
    }
    let head_chars = max_chars - name_chars - 1;
    format!("{}{ELLIPSIS}{name}", first_chars(path, head_chars))
}

pub fn end_of_path(path: &str, max_chars: usize) -> String {
    if path.chars().count() <= max_chars {
        return path.to_owned();
    }
    format!("{ELLIPSIS}{}", last_chars(path, max_chars.saturating_sub(1)))
}

fn first_chars(text: &str, count: usize) -> String {
    text.chars().take(count).collect()
}

fn last_chars(text: &str, count: usize) -> String {
    let mut kept: Vec<char> = text.chars().rev().take(count).collect();
    kept.reverse();
    kept.into_iter().collect()
}

#[cfg(test)]
#[path = "../../../tests/screens/welcome/path.rs"]
mod tests;
