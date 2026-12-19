use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Field {
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub default: Value,
    pub description: Option<String>,
    pub group: Option<String>,
    pub order: Option<u16>,
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    pub step: Option<f64>,
    pub max_length: Option<usize>,
    pub format: Option<String>,
    #[serde(rename = "enum")]
    pub choices: Option<Vec<String>>,
}

impl Field {
    fn accepts(&self, v: &Value) -> bool {
        match self.kind.as_str() {
            "string" => v.as_str().is_some_and(|s| {
                s.chars().count() <= self.max_length.unwrap_or(256)
                    && self
                        .choices
                        .as_ref()
                        .is_none_or(|list| list.iter().any(|item| item == s))
                    && (self.format.as_deref() != Some("color")
                        || s.len() == 7
                            && s.starts_with('#')
                            && s[1..].bytes().all(|c| c.is_ascii_hexdigit()))
            }),
            "boolean" => v.is_boolean(),
            "integer" | "number" => v.as_f64().is_some_and(|n| {
                let low = self.minimum.unwrap_or(-1e9);
                let high = self.maximum.unwrap_or(1e9);
                n >= low
                    && n <= high
                    && (self.kind != "integer" || v.is_i64())
                    && self.step.is_none_or(|step| {
                        let index = (n - self.minimum.unwrap_or(0.0)) / step;
                        (index - index.round()).abs() < 1e-6
                    })
            }),
            _ => false,
        }
    }
    fn valid(&self) -> bool {
        let numeric = matches!(self.kind.as_str(), "integer" | "number");
        let text = self.kind == "string";
        !self.title.trim().is_empty()
            && self.title.chars().count() <= 80
            && self
                .max_length
                .is_none_or(|max| text && max > 0 && max <= 2048)
            && self.choices.as_ref().is_none_or(|a| {
                text && self.format.is_none()
                    && !a.is_empty()
                    && a.len() <= 128
                    && a.iter().all(|s| self.accepts(&Value::String(s.clone())))
            })
            && self.format.as_ref().is_none_or(|f| {
                (text && f == "color")
                    || (numeric
                        && f == "slider"
                        && self.minimum.is_some()
                        && self.maximum.is_some()
                        && self.step.is_some())
            })
            && [self.minimum, self.maximum, self.step]
                .into_iter()
                .flatten()
                .all(|n| numeric && n.abs() <= 1e9 && (self.kind != "integer" || n.fract() == 0.0))
            && self.step.is_none_or(|n| n > 0.0)
            && self.minimum.unwrap_or(-1e9) < self.maximum.unwrap_or(1e9)
            && self.accepts(&self.default)
    }
}

impl super::Manifest {
    pub fn check_fields(&self) -> Result<()> {
        ensure!(
            self.settings.len() + self.options.len() <= 64,
            "At most 64 settings"
        );
        for (name, field) in &self.settings {
            ensure!(
                !self.options.contains_key(name)
                    && !name.is_empty()
                    && name.len() <= 64
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                    && field.valid(),
                "plugin.json: invalid setting or default for {name}"
            );
        }
        Ok(())
    }
    pub fn validate_settings(&self, values: &BTreeMap<String, Value>) -> Result<()> {
        ensure!(
            values.len() == self.settings.len() + self.options.len(),
            "Settings changed. Review this instance in Settings."
        );
        for (name, value) in values {
            ensure!(
                self.settings.get(name).is_some_and(|s| s.accepts(value))
                    || self
                        .options
                        .get(name)
                        .is_some_and(|a| a.iter().any(|s| value == s)),
                "Invalid setting: {name}. Check Settings."
            );
        }
        Ok(())
    }
}
