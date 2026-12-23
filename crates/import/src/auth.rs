use crate::collection::{Auth, AuthKind, KeyPlace, OAuth2, OAuth2Flow};

const SECRET_FIELDS: [&str; 18] = [
    "token",
    "password",
    "passphrase",
    "secret",
    "clientsecret",
    "accesstoken",
    "refreshtoken",
    "identitytoken",
    "idtoken",
    "secretkey",
    "secretaccesskey",
    "sessiontoken",
    "consumersecret",
    "tokensecret",
    "accesstokensecret",
    "privatekey",
    "authkey",
    "clienttoken",
];

pub(crate) fn read(kind: &str, fields: &[(String, String)]) -> Auth {
    let kind = plain(kind);
    let find = |names: &[&str]| {
        let found = fields.iter().find(|(name, _)| names.contains(&plain(name).as_str()));
        found.map(|(_, value)| value.clone()).unwrap_or_default()
    };
    let secrets = fields
        .iter()
        .filter(|(name, _)| SECRET_FIELDS.contains(&plain(name).as_str()))
        .map(|(_, value)| value.clone());
    match kind.as_str() {
        "" | "inherit" => Auth::default(),
        "none" | "noauth" => Auth::none(),
        "basic" => Auth::basic(find(&["username"]), find(&["password"])),
        "bearer" => Auth::new(AuthKind::Bearer, secrets),
        "digest" => Auth::new(AuthKind::Digest, secrets),
        "apikey" => {
            let kind = AuthKind::ApiKey {
                name: find(&["key"]),
                place: key_place(&find(&["placement", "addto", "in"])),
            };
            Auth::new(kind, [find(&["value"])])
        }
        "oauth2" => {
            let settings = OAuth2 {
                flow: flow(&find(&["granttype", "flow"])),
                authorization_url: find(&["authorizationurl", "authurl"]),
                token_url: find(&["accesstokenurl"]),
                scope: find(&["scope"]),
            };
            Auth::new(AuthKind::OAuth2(settings), secrets)
        }
        other => Auth::new(AuthKind::Unsupported(readable(other)), secrets),
    }
}

fn plain(name: &str) -> String {
    let letters = name.chars().filter(|character| character.is_ascii_alphanumeric());
    letters.collect::<String>().to_ascii_lowercase()
}

fn key_place(text: &str) -> KeyPlace {
    let text = text.to_ascii_lowercase();
    if text.contains("query") {
        KeyPlace::Query
    } else if text.contains("cookie") {
        KeyPlace::Cookie
    } else {
        KeyPlace::Header
    }
}

fn flow(text: &str) -> OAuth2Flow {
    let text = plain(text);
    if text.contains("clientcredentials") {
        OAuth2Flow::ClientCredentials
    } else if text.contains("password") {
        OAuth2Flow::Password
    } else if text.contains("implicit") {
        OAuth2Flow::Implicit
    } else {
        OAuth2Flow::AuthorizationCode
    }
}

fn readable(kind: &str) -> String {
    match kind {
        "awsv4" | "iam" => "AWS Signature",
        "ntlm" => "NTLM",
        "hawk" => "Hawk",
        "oauth1" => "OAuth 1",
        "wsse" => "WSSE",
        "edgegrid" | "akamaiedgegrid" => "Akamai EdgeGrid",
        "netrc" => "Netrc",
        "asap" => "Atlassian ASAP",
        "singletoken" => "Single token",
        _ => "An unknown kind of",
    }
    .to_owned()
}

#[cfg(test)]
#[path = "../tests/auth.rs"]
mod tests;
