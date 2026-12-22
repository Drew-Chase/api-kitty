use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::{Auth, HttpError, Secret};

pub(crate) fn authorization_value(auth: &Auth) -> Option<String> {
    match auth {
        Auth::Basic { username, password } => Some(basic_value(username, password)),
        Auth::Bearer(token) => Some(format!("Bearer {}", token.expose())),
        Auth::Header { .. } | Auth::Query { .. } | Auth::Cookie { .. } => None,
    }
}

fn basic_value(username: &Secret, password: &Secret) -> String {
    let pair = format!("{}:{}", username.expose(), password.expose());
    format!("Basic {}", STANDARD.encode(pair))
}

pub(crate) fn cookie_header(auth: &[Auth]) -> Result<Option<String>, HttpError> {
    let mut pairs = Vec::new();
    for entry in auth {
        if let Auth::Cookie { name, value } = entry {
            if name.contains([';', '=']) || value.expose().contains(';') {
                return Err(HttpError::InvalidHeaderValue("Cookie".to_owned()));
            }
            pairs.push(format!("{name}={}", value.expose()));
        }
    }
    Ok((!pairs.is_empty()).then(|| pairs.join("; ")))
}

#[cfg(test)]
#[path = "../tests/auth.rs"]
mod tests;
