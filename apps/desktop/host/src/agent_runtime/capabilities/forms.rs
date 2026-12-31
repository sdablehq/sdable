use super::*;
use sdable_core::error::ErrorInput;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FormSchema {
    #[serde(rename = "type")]
    pub kind: String,
    pub properties: BTreeMap<String, FormField>,
    #[serde(default)]
    pub required: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FormField {
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub description: Option<String>,
    #[serde(rename = "enum")]
    pub choices: Option<Vec<String>>,
    pub min_length: Option<usize>,
    pub max_length: Option<usize>,
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_items: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_items: Option<usize>,
    #[serde(rename = "default", skip_serializing_if = "Option::is_none")]
    pub initial: Option<Value>,
}
impl FormSchema {
    pub fn validate(&self) -> Result<(), ErrorInput> {
        if self.kind != "object" || !(1..=12).contains(&self.properties.len()) {
            return Err("Form requires 1–12 flat fields".into());
        }
        let unique: BTreeSet<_> = self.required.iter().collect();
        if unique.len() != self.required.len()
            || self
                .required
                .iter()
                .any(|id| !self.properties.contains_key(id))
        {
            return Err("Invalid required form fields".into());
        }
        for (id, field) in &self.properties {
            if !text_valid(id, 64)
                || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                || !text_valid(&field.title, 200)
                || field
                    .description
                    .as_ref()
                    .is_some_and(|s| !text_valid(s, 1000))
            {
                return Err("Invalid form field identity or description".into());
            }
            if field.kind != "array" && (field.min_items.is_some() || field.max_items.is_some()) {
                return Err("Item bounds require a multi-select field".into());
            }
            if let Some(choices) = &field.choices {
                let distinct: BTreeSet<_> = choices.iter().collect();
                if !(1..=30).contains(&choices.len())
                    || distinct.len() != choices.len()
                    || choices.iter().any(|v| !text_valid(v, 200))
                {
                    return Err("Invalid form enum".into());
                }
            }
            match field.kind.as_str() {
                "array" => {
                    let count = field
                        .choices
                        .as_ref()
                        .ok_or("Missing multi-select choices")?
                        .len();
                    let maximum = count.min(field.max_items.unwrap_or(count));
                    if field.min_items.unwrap_or(0).max(1) > maximum
                        || field.min_length.is_some()
                        || field.max_length.is_some()
                        || field.minimum.is_some()
                        || field.maximum.is_some()
                    {
                        return Err("Invalid multi-select bounds".into());
                    }
                }
                "string" => {
                    if field.minimum.is_some()
                        || field.maximum.is_some()
                        || field.min_length.unwrap_or(0) > field.max_length.unwrap_or(4000)
                        || field.max_length.unwrap_or(4000) > 4000
                    {
                        return Err("Invalid string bounds".into());
                    }
                    if let Some(choices) = &field.choices {
                        for choice in choices {
                            field.validate_value(&Value::String(choice.clone()))?;
                        }
                    }
                }
                "number" | "integer" => {
                    if field.choices.is_some()
                        || field.min_length.is_some()
                        || field.max_length.is_some()
                        || field
                            .minimum
                            .zip(field.maximum)
                            .is_some_and(|(min, max)| min > max)
                    {
                        return Err("Invalid numeric bounds".into());
                    }
                }
                "boolean"
                    if field.choices.is_none()
                        && field.minimum.is_none()
                        && field.maximum.is_none()
                        && field.min_length.is_none()
                        && field.max_length.is_none() => {}
                _ => return Err("Unsupported form field type or constraints".into()),
            }
            if let Some(initial) = &field.initial {
                field.validate_value(initial)?;
            }
        }
        Ok(())
    }
    pub fn validate_content(&self, content: &Value) -> Result<(), ErrorInput> {
        let values = content
            .as_object()
            .ok_or("Form content must be an object")?;
        if self.required.iter().any(|key| !values.contains_key(key)) {
            return Err("Missing required form field".into());
        }
        for (key, value) in values {
            let field = self.properties.get(key).ok_or("Unknown form field")?;
            if field.kind == "array" && value.as_array().is_some_and(Vec::is_empty) {
                return Err("Select at least one choice or omit the optional field".into());
            }
            field.validate_value(value)?;
        }
        Ok(())
    }
}
impl FormField {
    fn validate_value(&self, value: &Value) -> Result<(), ErrorInput> {
        let valid = match self.kind.as_str() {
            "array" => value.as_array().is_some_and(|values| {
                self.choices.as_ref().is_some_and(|choices| {
                    let mut seen = BTreeSet::new();
                    values.len() >= self.min_items.unwrap_or(0)
                        && values.len()
                            <= self.max_items.unwrap_or(choices.len()).min(choices.len())
                        && values.iter().all(|item| {
                            item.as_str().is_some_and(|choice| {
                                seen.insert(choice) && choices.iter().any(|v| v == choice)
                            })
                        })
                })
            }),
            "string" => value.as_str().is_some_and(|s| {
                s.chars().count() >= self.min_length.unwrap_or(0)
                    && s.chars().count() <= self.max_length.unwrap_or(4000)
                    && self
                        .choices
                        .as_ref()
                        .is_none_or(|items| items.iter().any(|item| item == s))
            }),
            "number" | "integer" => value.as_f64().is_some_and(|n| {
                n.is_finite()
                    && (self.kind != "integer" || n.fract() == 0.0)
                    && self.minimum.is_none_or(|min| n >= min)
                    && self.maximum.is_none_or(|max| n <= max)
            }),
            "boolean" => value.is_boolean(),
            _ => false,
        };
        if valid {
            Ok(())
        } else {
            Err(sdable_core::error::ErrorInput::message(format!(
                "Invalid value for form field {}",
                self.title
            )))
        }
    }
}
