const NAME_HINTS: [&str; 13] = [
    "authorization",
    "authentication",
    "xauth",
    "cookie",
    "token",
    "secret",
    "session",
    "apikey",
    "accesskey",
    "subscriptionkey",
    "password",
    "passwd",
    "credential",
];

pub fn is_credential_name(name: &str) -> bool {
    let letters = name.chars().filter(|character| character.is_alphanumeric());
    let plain = letters.collect::<String>().to_ascii_lowercase();
    NAME_HINTS.iter().any(|hint| plain.contains(hint))
}

#[cfg(test)]
#[path = "../tests/credential_name.rs"]
mod tests;
