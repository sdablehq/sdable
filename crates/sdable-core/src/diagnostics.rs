pub mod diagnostic_contract;
mod snapshot;
mod transport;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
pub use snapshot::{DiagnosticLoss, DiagnosticSourceSnapshot};
use std::{collections::BTreeMap, error::Error, fmt, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct ErrorCode(u32);

impl ErrorCode {
    pub const fn new(value: u32) -> Self {
        assert!(
            value >= 10_001 && value <= 99_999,
            "error code must be five digits"
        );
        Self(value)
    }

    pub const fn get(self) -> u32 {
        self.0
    }

    pub const fn domain(self) -> u32 {
        self.0 / 10_000
    }

    pub const fn is_valid(self) -> bool {
        self.0 >= 10_001 && self.0 <= 99_999
    }
}

impl<'de> Deserialize<'de> for ErrorCode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = u32::deserialize(deserializer)?;
        if !(10_001..=99_999).contains(&value) {
            return Err(serde::de::Error::custom(
                "error code must be a five-digit registered domain code",
            ));
        }
        Ok(Self(value))
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ErrorDescriptor {
    pub code: ErrorCode,
    pub domain: String,
    pub scenario: String,
    pub recoverable: bool,
    pub message: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct OperationRejection {
    pub message: String,
    pub data: Option<Value>,
    pub source: Option<Arc<dyn Error + Send + Sync>>,
}
impl fmt::Display for OperationRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl OperationRejection {
    pub fn from_source(source: impl Error + Send + Sync + 'static) -> Self {
        Self::from_input(ErrorInput::source(source))
    }

    pub fn from_input(source: ErrorInput) -> Self {
        Self {
            message: source.as_error().to_string(),
            data: None,
            source: Some(source.into_error()),
        }
    }
}
impl Error for OperationRejection {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_deref()
            .map(|source| source as &(dyn Error + 'static))
    }
}

impl ErrorDescriptor {
    pub fn message(&'static self, detail: impl Into<String>) -> ScopedError {
        ScopedError::with_descriptor(self.code, detail, Some(self))
    }

    pub fn rejection(&'static self, message: impl Into<String>) -> ScopedError {
        self.source(OperationRejection {
            message: message.into(),
            data: None,
            source: None,
        })
    }

    pub fn source(&'static self, source: impl Error + Send + Sync + 'static) -> ScopedError {
        self.source_shared(Arc::new(source))
    }

    fn source_shared(&'static self, source: Arc<dyn Error + Send + Sync>) -> ScopedError {
        let mut error = self.message("Native error detail unavailable");
        let captured = snapshot::capture(source.as_ref());
        if let Some(mut inherited) = captured.inherited {
            inherited.captured_sources.splice(0..0, captured.sources);
            inherited.diagnostic_losses.extend(captured.losses);
            if source.downcast_ref::<ScopedError>().is_none() {
                inherited.source = Some(source);
            }
            for failure in captured.handling {
                inherited.handling_failed(self.capture(failure));
            }
            return self.propagate(inherited);
        }
        if let Some(first) = captured.sources.first() {
            error.technical_detail = first.message.clone();
        }
        error.captured_sources = captured.sources;
        error.diagnostic_losses = captured.losses;
        error.source = Some(source);
        for failure in captured.handling {
            error.handling_failed(self.capture(failure));
        }
        error
    }

    pub fn propagate(&'static self, mut error: ScopedError) -> ScopedError {
        if error
            .scopes
            .last()
            .is_none_or(|scope| scope.code != self.code)
        {
            error.scopes.push(self);
        }
        error
    }

    pub fn capture(&'static self, error: impl Into<ErrorInput>) -> ScopedError {
        let input = error.into();
        if let Some(message) = input.as_message() {
            return self.message(message);
        }
        self.source_shared(input.inner)
    }
}

#[must_use = "propagate the failure, capture it at its owner, or handle it explicitly"]
#[derive(Debug, Clone)]
pub struct ErrorInput {
    inner: Arc<dyn Error + Send + Sync>,
}

impl ErrorInput {
    pub fn message(detail: impl Into<String>) -> Self {
        Self::source(ErrorNode {
            detail: detail.into(),
            cause: None,
            handling_errors: Vec::new(),
        })
    }

    pub fn source(error: impl Error + Send + Sync + 'static) -> Self {
        Self {
            inner: Arc::new(error),
        }
    }

    pub fn as_error(&self) -> &(dyn Error + Send + Sync + 'static) {
        self.inner.as_ref()
    }

    pub fn into_error(self) -> Arc<dyn Error + Send + Sync> {
        self.inner
    }

    pub fn as_message(&self) -> Option<&str> {
        self.inner
            .downcast_ref::<ErrorNode>()
            .filter(|node| node.cause.is_none() && node.handling_errors.is_empty())
            .map(|node| node.detail.as_str())
    }

    pub fn combined(detail: impl Into<String>, errors: Vec<Self>) -> Self {
        let detail = detail.into();
        let mut errors = errors.into_iter();
        let cause = errors.next();
        let detail = cause
            .as_ref()
            .and_then(|primary| {
                primary
                    .inner
                    .downcast_ref::<ErrorNode>()
                    .map(|node| node.detail.as_str())
                    .or_else(|| {
                        primary
                            .inner
                            .downcast_ref::<OperationRejection>()
                            .map(|refusal| refusal.message.as_str())
                    })
                    .or_else(|| {
                        primary
                            .inner
                            .downcast_ref::<ScopedError>()
                            .map(|error| error.technical_detail.as_str())
                    })
            })
            .map_or(detail.clone(), |primary| format!("{detail}: {primary}"));
        Self::source(ErrorNode {
            detail,
            cause,
            handling_errors: errors.collect(),
        })
    }

    pub fn is_rejection(&self) -> bool {
        self.operation_rejection().is_some()
    }

    pub fn operation_rejection(&self) -> Option<&OperationRejection> {
        let rejection = self.find_source::<OperationRejection>()?;
        (!self.has_handling_failure()).then_some(rejection)
    }

    pub fn has_handling_failure(&self) -> bool {
        self.source_chain().iter().any(|source| {
            source
                .downcast_ref::<ScopedError>()
                .is_some_and(|error| !error.handling_errors.is_empty())
                || source
                    .downcast_ref::<ErrorNode>()
                    .is_some_and(|error| !error.handling_errors.is_empty())
        })
    }

    pub fn find_source<T: Error + 'static>(&self) -> Option<&T> {
        self.source_chain()
            .into_iter()
            .find_map(|source| source.downcast_ref::<T>())
    }

    fn source_chain(&self) -> Vec<&(dyn Error + 'static)> {
        let mut current: Option<&(dyn Error + 'static)> = Some(self.as_error());
        let mut seen: Vec<&(dyn Error + 'static)> = Vec::new();
        while let Some(source) = current {
            if seen
                .iter()
                .any(|prior| std::ptr::eq::<dyn Error>(*prior, source))
            {
                break;
            }
            seen.push(source);
            current = source_payload(source);
        }
        seen
    }

    pub fn context(self, detail: impl Into<String>) -> Self {
        Self::source(ErrorNode {
            detail: detail.into(),
            cause: Some(self),
            handling_errors: Vec::new(),
        })
    }
}

#[derive(Debug)]
struct ErrorNode {
    detail: String,
    cause: Option<ErrorInput>,
    handling_errors: Vec<ErrorInput>,
}

impl fmt::Display for ErrorNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail)
    }
}
impl Error for ErrorNode {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.cause
            .as_ref()
            .map(|cause| cause.as_error() as &dyn Error)
    }
}
impl From<&'static str> for ErrorInput {
    fn from(value: &'static str) -> Self {
        Self::message(value)
    }
}
impl From<ScopedError> for ErrorInput {
    fn from(value: ScopedError) -> Self {
        Self::source(value)
    }
}
macro_rules! source_inputs {
    ($($kind:ty),+ $(,)?) => { $(impl From<$kind> for ErrorInput {
        fn from(value: $kind) -> Self { Self::source(value) }
    })+ };
}
source_inputs!(
    std::io::Error,
    serde_json::Error,
    rusqlite::Error,
    std::time::SystemTimeError,
    std::string::FromUtf8Error,
    std::str::Utf8Error,
    std::num::ParseIntError,
    std::num::TryFromIntError,
    std::sync::mpsc::RecvTimeoutError,
    std::sync::mpsc::RecvError,
);
impl From<Box<dyn Error + Send + Sync>> for ErrorInput {
    fn from(value: Box<dyn Error + Send + Sync>) -> Self {
        Self {
            inner: Arc::from(value),
        }
    }
}

#[must_use = "propagate this occurrence or report/handle it without replacing its identity"]
#[derive(Debug, Clone)]
pub struct ScopedError {
    pub code: ErrorCode,
    pub technical_detail: String,
    pub context: Value,
    source: Option<Arc<dyn Error + Send + Sync>>,
    captured_sources: Vec<DiagnosticSourceSnapshot>,
    diagnostic_losses: Vec<DiagnosticLoss>,
    scopes: Vec<&'static ErrorDescriptor>,
    handling_errors: Vec<ScopedError>,
    transported: Option<Value>,
    error_id: Option<String>,
}

impl ScopedError {
    pub(crate) fn with_descriptor(
        code: ErrorCode,
        detail: impl Into<String>,
        descriptor: Option<&'static ErrorDescriptor>,
    ) -> Self {
        let scopes = descriptor.into_iter().collect();
        Self {
            code,
            technical_detail: detail.into(),
            context: json!({}),
            source: None,
            captured_sources: Vec::new(),
            diagnostic_losses: Vec::new(),
            scopes,
            handling_errors: Vec::new(),
            transported: None,
            error_id: Some(uuid::Uuid::new_v4().to_string()),
        }
    }

    pub fn error_id(&self) -> Option<&str> {
        self.error_id.as_deref()
    }

    pub fn handling_failed(&mut self, mut error: ScopedError) {
        if error
            .error_id()
            .is_some_and(|id| self.error_id() == Some(id))
        {
            for handling in error.handling_errors.drain(..) {
                self.handling_failed(handling);
            }
            return;
        }
        if let Some(index) = error.error_id().and_then(|id| {
            self.handling_errors
                .iter()
                .position(|prior| prior.error_id() == Some(id))
        }) {
            let existing = &mut self.handling_errors[index];
            for handling in error.handling_errors.drain(..) {
                existing.handling_failed(handling);
            }
            return;
        }
        self.handling_errors.push(error);
    }

    pub fn diagnostic_data(&self) -> Value {
        if let Some(data) = self.transported_diagnostics() {
            return data;
        }
        let mut data = serde_json::Map::new();
        if let Some(error_id) = self.error_id() {
            data.insert("errorId".into(), json!(error_id));
        }
        data.insert("context".into(), self.context.clone());
        data.insert("handlingErrors".into(), json!(self.handling_errors.iter().map(|error| json!({"code": error.code, "data": error.diagnostic_data(), "message": error.technical_detail})).collect::<Vec<_>>()));
        if let Some(scope) = self.scopes.first() {
            data.insert("module".into(), json!(scope.domain));
            data.insert("scenario".into(), json!(scope.scenario));
        }
        data.insert(
            "scopes".into(),
            json!(
                self.scopes
                    .iter()
                    .map(|descriptor| {
                        json!({"module": descriptor.domain, "scenario": descriptor.scenario})
                    })
                    .collect::<Vec<_>>()
            ),
        );
        data.insert("sources".into(), json!(self.captured_sources));
        if !self.diagnostic_losses.is_empty() {
            data.insert("diagnosticLosses".into(), json!(self.diagnostic_losses));
            data.insert("projectionIncomplete".into(), json!(true));
        }
        data.insert("technicalDetail".into(), json!(self.technical_detail));
        Value::Object(data)
    }
}

fn source_payload<'a>(error: &'a (dyn Error + 'static)) -> Option<&'a (dyn Error + 'static)> {
    error
        .downcast_ref::<std::io::Error>()
        .and_then(|error| error.get_ref().map(|error| error as &dyn Error))
        .or_else(|| error.source())
}

impl fmt::Display for ScopedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.technical_detail)
    }
}
impl Error for ScopedError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_deref()
            .map(|source| source as &(dyn Error + 'static))
    }
}
