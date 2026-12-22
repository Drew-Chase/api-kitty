use serde_json::Value;

pub(super) fn find(operation: &Value, status: u16) -> Option<&Value> {
    let responses = operation.get("responses")?.as_object()?;
    let range = format!("{}XX", status / 100);
    responses
        .get(&status.to_string())
        .or_else(|| {
            responses
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(&range))
                .map(|(_, response)| response)
        })
        .or_else(|| responses.get("default"))
}

#[cfg(test)]
#[path = "../../tests/check/status.rs"]
mod tests;
