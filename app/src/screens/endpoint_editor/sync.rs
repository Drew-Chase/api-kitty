use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Sync {
    written: Option<Value>,
    baseline: String,
    sent: Option<Option<Value>>,
    conflict: Option<Option<Value>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refresh {
    Keep,
    Show(String),
}

impl Sync {
    pub fn new(written: Option<Value>, shown_as: String) -> Self {
        Self {
            written,
            baseline: shown_as,
            sent: None,
            conflict: None,
        }
    }

    pub fn is_edited(&self, typed: &str) -> bool {
        typed != self.baseline
    }

    pub fn has_conflict(&self) -> bool {
        self.conflict.is_some()
    }

    pub fn is_lossless(&self) -> bool {
        match &self.written {
            None => self.baseline.is_empty(),
            Some(Value::Array(_) | Value::Object(_)) => false,
            written => text_of(written.as_ref()) == self.baseline,
        }
    }

    pub fn expected(&self) -> Option<Value> {
        self.sent.clone().unwrap_or_else(|| self.written.clone())
    }

    pub fn is_sent(&self, typed: &str) -> bool {
        self.sent.as_ref().is_some_and(|sent| text_of(sent.as_ref()) == typed)
    }

    pub fn sending(&mut self, after: Option<Value>) {
        self.sent = Some(after);
    }

    pub fn finished(&mut self) {
        self.sent = None;
    }

    pub fn refresh(&mut self, now: Option<Value>, typed: &str) -> Refresh {
        if now == self.written {
            self.conflict = None;
            return Refresh::Keep;
        }
        let text = text_of(now.as_ref());
        if !self.is_edited(typed) {
            return self.show(now);
        }
        if text == typed || self.sent.as_ref() == Some(&now) {
            self.written = now;
            self.baseline = text;
            self.conflict = None;
            return Refresh::Keep;
        }
        self.conflict = Some(now);
        Refresh::Keep
    }

    pub fn shown_as(&mut self, text: String) {
        self.baseline = text;
    }

    pub fn keep_typed(&mut self) {
        if let Some(now) = self.conflict.take() {
            self.baseline = text_of(now.as_ref());
            self.written = now;
        }
    }

    pub fn take_theirs(&mut self) -> Refresh {
        match self.conflict.take() {
            Some(now) => self.show(now),
            None => Refresh::Show(text_of(self.written.as_ref())),
        }
    }

    fn show(&mut self, now: Option<Value>) -> Refresh {
        let text = text_of(now.as_ref());
        self.written = now;
        self.baseline = text.clone();
        self.conflict = None;
        Refresh::Show(text)
    }
}

pub fn text_of(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null | Value::Array(_) | Value::Object(_)) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/endpoint_editor/sync.rs"]
mod tests;
