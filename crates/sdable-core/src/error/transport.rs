use super::*;

impl ScopedError {
    pub fn minimal_diagnostic_data(&self) -> Value {
        let mut data = diagnostic_object(&self.diagnostic_data());
        data["projectionIncomplete"] = json!(true);
        array_field(
            data.as_object_mut().expect("object above"),
            "diagnosticLosses",
        )
        .push(json!({"reason":"emergencyProjection", "path":"$"}));
        data
    }

    pub fn from_diagnostics(code: ErrorCode, data: Value, detail: impl Into<String>) -> Self {
        let error_id = data
            .get("errorId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .map(str::to_string);
        let context = data.get("context").cloned().unwrap_or_else(|| json!({}));
        let source = data
            .get("sources")
            .and_then(Value::as_array)
            .and_then(|sources| source_chain(sources))
            .map(|source| Arc::new(source) as Arc<dyn Error + Send + Sync>);
        Self {
            code,
            technical_detail: detail.into(),
            context,
            source,
            captured_sources: Vec::new(),
            diagnostic_losses: Vec::new(),
            scopes: Vec::new(),
            handling_errors: Vec::new(),
            transported: Some(data),
            error_id,
        }
    }

    pub(super) fn transported_diagnostics(&self) -> Option<Value> {
        let original = self.transported.as_ref()?;
        let added_sources = self.transport_wrappers();
        let augmented = !self.scopes.is_empty()
            || !self.handling_errors.is_empty()
            || !added_sources.is_empty()
            || !self.diagnostic_losses.is_empty()
            || self.context
                != original
                    .get("context")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
        if !augmented {
            return Some(original.clone());
        }
        let mut data = diagnostic_object(original);
        let object = data.as_object_mut().expect("object established above");
        if object.contains_key("context") || self.context != json!({}) {
            object.insert("context".into(), self.context.clone());
        }
        self.append_scopes(object);
        if !self.handling_errors.is_empty() {
            array_field(object, "handlingErrors").extend(self.handling_errors.iter().map(|error| json!({
                "code":error.code,"data":error.diagnostic_data(),"message":error.technical_detail
            })));
        }
        if !self.diagnostic_losses.is_empty() {
            array_field(object, "diagnosticLosses")
                .extend(self.diagnostic_losses.iter().map(|loss| json!(loss)));
            object.insert("projectionIncomplete".into(), json!(true));
        }
        if !added_sources.is_empty() {
            array_field(object, "sources").splice(0..0, added_sources);
        }
        Some(data)
    }

    fn append_scopes(&self, object: &mut serde_json::Map<String, Value>) {
        if self.scopes.is_empty() {
            return;
        }
        let scopes = array_field(object, "scopes");
        for scope in &self.scopes {
            let descriptor = scope.descriptor();
            let item = json!({"module":descriptor.domain,"scenario":descriptor.scenario});
            if scopes.last() != Some(&item) {
                scopes.push(item);
            }
        }
    }

    fn transport_wrappers(&self) -> Vec<Value> {
        self.captured_sources
            .iter()
            .map(|source| json!(source))
            .collect()
    }
}

fn diagnostic_object(original: &Value) -> Value {
    if !original.is_object() {
        return json!({"upstreamData": original});
    }
    let mut data = original.clone();
    if ["scopes", "handlingErrors", "sources", "diagnosticLosses"]
        .iter()
        .any(|key| original.get(key).is_some_and(|value| !value.is_array()))
    {
        data["upstreamData"] = original.clone();
    }
    data
}

fn array_field<'a>(
    object: &'a mut serde_json::Map<String, Value>,
    key: &str,
) -> &'a mut Vec<Value> {
    let entry = object.entry(key).or_insert_with(|| json!([]));
    if !entry.is_array() {
        *entry = json!([]);
    }
    entry.as_array_mut().expect("array established above")
}

#[derive(Debug)]
struct DiagnosticSource {
    message: String,
    cause: Option<Box<DiagnosticSource>>,
}
impl fmt::Display for DiagnosticSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl Error for DiagnosticSource {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.cause.as_deref().map(|source| source as &dyn Error)
    }
}
fn source_chain(sources: &[Value]) -> Option<DiagnosticSource> {
    let mut cause = None;
    for source in sources.iter().take(128).rev() {
        if let Some(message) = source.get("message").and_then(Value::as_str) {
            cause = Some(Box::new(DiagnosticSource {
                message: message.into(),
                cause,
            }));
        }
    }
    cause.map(|source| *source)
}

#[cfg(test)]
mod tests;
