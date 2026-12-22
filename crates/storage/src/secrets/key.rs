use crate::SpecKey;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SecretKey {
    pub spec: SpecKey,
    pub scheme: String,
    pub field: String,
}

impl SecretKey {
    pub(crate) fn account(&self) -> String {
        serde_json::json!([self.spec.as_str(), self.scheme, self.field]).to_string()
    }
}

#[cfg(test)]
#[path = "../../tests/secrets/key.rs"]
mod tests;
