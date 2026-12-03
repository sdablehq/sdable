use super::*;
use serde::{Deserialize, Serialize};
use std::panic::{AssertUnwindSafe, catch_unwind};

pub const SOURCE_LIMIT: usize = 64;
pub const SOURCE_TEXT_LIMIT: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticLoss {
    pub reason: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omitted_count: Option<usize>,
}
impl DiagnosticLoss {
    fn at(reason: &str, path: String) -> Self {
        Self {
            reason: reason.into(),
            path,
            omitted_count: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticSourceSnapshot {
    pub name: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_os_error: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub io_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<Value>,
}

pub(super) struct Capture {
    pub sources: Vec<DiagnosticSourceSnapshot>,
    pub losses: Vec<DiagnosticLoss>,
    pub inherited: Option<ScopedError>,
    pub handling: Vec<ErrorInput>,
}

struct BoundedText {
    text: String,
    omitted_bytes: usize,
}
impl fmt::Write for BoundedText {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let available = SOURCE_TEXT_LIMIT.saturating_sub(self.text.len());
        let mut end = available.min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        self.text.push_str(&text[..end]);
        self.omitted_bytes = self.omitted_bytes.saturating_add(text.len() - end);
        Ok(())
    }
}

fn guarded<T>(callback: impl FnOnce() -> T) -> Option<T> {
    match catch_unwind(AssertUnwindSafe(callback)) {
        Ok(value) => Some(value),
        Err(payload) => {
            std::mem::forget(payload);
            None
        }
    }
}

pub(super) fn capture(source: &(dyn Error + 'static)) -> Capture {
    let mut result = Capture {
        sources: Vec::new(),
        losses: Vec::new(),
        inherited: None,
        handling: Vec::new(),
    };
    let mut current = Some(source);
    let mut seen = Vec::new();
    while let Some(source) = current {
        let path = format!("$.sources[{}]", result.sources.len());
        if seen
            .iter()
            .any(|prior| std::ptr::eq::<dyn Error>(*prior, source))
        {
            result.losses.push(DiagnosticLoss::at("cycle", path));
            break;
        }
        if result.sources.len() >= SOURCE_LIMIT {
            result.losses.push(DiagnosticLoss::at("sourceLimit", path));
            break;
        }
        seen.push(source);
        if let Some(typed) = source.downcast_ref::<ScopedError>() {
            if !result.sources.is_empty() && typed.transported.is_none() {
                result.sources.push(DiagnosticSourceSnapshot {
                    name: "Error".into(),
                    message: typed.technical_detail.clone(),
                    raw_os_error: None,
                    io_kind: None,
                    code: Some(typed.code.get()),
                    error_id: typed.error_id.clone(),
                    context: Some(typed.context.clone()),
                });
            }
            result.inherited = Some(typed.clone());
            break;
        }
        if let Some(node) = source.downcast_ref::<ErrorNode>() {
            result.handling.extend(node.handling_errors.iter().cloned());
        }
        let mut text = BoundedText {
            text: String::new(),
            omitted_bytes: 0,
        };
        let display = guarded(|| fmt::write(&mut text, format_args!("{source}")));
        if !matches!(display, Some(Ok(()))) {
            result.losses.push(DiagnosticLoss::at(
                "displayFailed",
                format!("{path}.message"),
            ));
        }
        if text.omitted_bytes > 0 {
            result.losses.push(DiagnosticLoss {
                reason: "textLimit".into(),
                path: format!("{path}.message"),
                omitted_count: Some(text.omitted_bytes),
            });
        }
        if text.text.is_empty() && !matches!(display, Some(Ok(()))) {
            text.text = "Native error detail unavailable".into();
        }
        let io = source.downcast_ref::<std::io::Error>();
        result.sources.push(DiagnosticSourceSnapshot {
            name: if io.is_some() { "IOError" } else { "Error" }.into(),
            message: text.text,
            raw_os_error: io.and_then(std::io::Error::raw_os_error),
            io_kind: io.map(|io| format!("{:?}", io.kind())),
            code: None,
            error_id: None,
            context: source
                .downcast_ref::<super::OperationRejection>()
                .and_then(|refusal| refusal.data.clone()),
        });
        match guarded(|| source_payload(source)) {
            Some(next) => current = next,
            None => {
                result
                    .losses
                    .push(DiagnosticLoss::at("sourceFailed", format!("{path}.source")));
                break;
            }
        }
    }
    result
}

#[cfg(test)]
mod tests;
