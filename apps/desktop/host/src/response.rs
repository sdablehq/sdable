pub(crate) mod native;
mod runtime;
pub(crate) mod unwind;
pub(crate) use runtime::runtime_failure;
use sdable_core::session_context::OutputLocale;
use serde::Serialize;
use serde_json::Value;
#[cfg(test)]
use serde_json::json;

pub use sdable_core::error::ScopedError as AppError;

#[derive(Debug, Clone)]
pub enum CommandError {
    Failure(AppError),
    NotAdmitted(NotAdmitted),
    GitMaterialChanged(GitMaterialChange, ErrorInput),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitMaterialChange {
    kind: &'static str,
    pub(crate) detail: String,
}

impl GitMaterialChange {
    pub(crate) fn from_input(error: &ErrorInput) -> Option<Self> {
        crate::git::GitMaterialError::material_change(error).map(|detail| Self {
            kind: "gitMaterialChanged",
            detail: detail.to_owned(),
        })
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NotAdmitted {
    NotAdmitted { reason: ClosingReason },
}
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ClosingReason {
    ApplicationClosing,
}
impl NotAdmitted {
    pub(crate) const APPLICATION_CLOSING: Self = Self::NotAdmitted {
        reason: ClosingReason::ApplicationClosing,
    };
    pub(crate) fn in_input(error: &ErrorInput) -> Option<Self> {
        error.find_source::<Self>().copied()
    }
}
impl std::fmt::Display for NotAdmitted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Request was not executed because the application is closing")
    }
}
impl std::error::Error for NotAdmitted {}
impl CommandError {
    #[cfg(test)]
    pub(crate) fn failure(&self) -> &AppError {
        match self {
            Self::Failure(error) => error,
            _ => panic!("expected real failure"),
        }
    }
    #[cfg(test)]
    pub(crate) fn into_failure(self) -> AppError {
        match self {
            Self::Failure(error) => error,
            _ => panic!("expected real failure"),
        }
    }

    pub(crate) fn capture(scope: ErrorScope, error: impl Into<ErrorInput>) -> Self {
        let error = error.into();
        match NotAdmitted::in_input(&error) {
            Some(result) => Self::NotAdmitted(result),
            None => match GitMaterialChange::from_input(&error) {
                Some(change) => Self::GitMaterialChanged(change, error),
                None => Self::Failure(transport_error(scope, error)),
            },
        }
    }
}

impl serde::Serialize for CommandError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Failure(error) => {
                AppResponse::failure(OutputLocale::EnUs, error.clone()).serialize(serializer)
            }
            Self::NotAdmitted(result) => result.serialize(serializer),
            Self::GitMaterialChanged(result, _) => result.serialize(serializer),
        }
    }
}

#[macro_export]
macro_rules! command_error_scope {
    ($scope:literal, $error:ty, async $body:block) => {{
        let result: Result<_, $error> = (async $body).await;
        result.map_err(|error| $crate::response::CommandError::capture(sdable_core::error::ErrorScope::named($scope), error))
    }};
    ($scope:literal, $error:ty, $body:block) => {{
        let result: Result<_, $error> = (|| $body)();
        result.map_err(|error| $crate::response::CommandError::capture(sdable_core::error::ErrorScope::named($scope), error))
    }};
    ($scope:literal, async $body:block) => {
        $crate::command_error_scope!($scope, sdable_core::error::ErrorInput, async $body)
    };
    ($scope:literal, $body:block) => {
        $crate::command_error_scope!($scope, sdable_core::error::ErrorInput, $body)
    };
}

use sdable_core::error::{ErrorInput, ErrorScope};

pub(crate) fn transport_error(scope: ErrorScope, error: impl Into<ErrorInput>) -> AppError {
    let input = error.into();
    if let Some(typed) = input.as_error().downcast_ref::<AppError>() {
        return typed.clone();
    }
    scope.capture(input)
}

pub(crate) fn diagnostic(scope: &'static str, error: impl Into<ErrorInput>) -> Value {
    serde_json::json!(AppResponse::from_scoped_result::<(), _>(
        ErrorScope::named(scope),
        OutputLocale::EnUs,
        Err(error)
    ))
}

pub(crate) fn error_from_response(value: &Value) -> Option<AppError> {
    let code = serde_json::from_value(value.get("code")?.clone()).ok()?;
    let data = value.get("data")?.clone();
    let detail = data
        .get("technicalDetail")
        .and_then(Value::as_str)
        .or_else(|| value.get("message").and_then(Value::as_str))
        .unwrap_or("Operation failed");
    Some(AppError::from_diagnostics(code, data.clone(), detail))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[serde(untagged)]
pub enum AppResponse {
    Completed(ResponseEnvelope),
    NotAdmitted(NotAdmitted),
    GitMaterialChanged(GitMaterialChange),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseEnvelope {
    pub code: u32,
    pub data: Value,
    pub message: String,
}

impl AppResponse {
    #[cfg(test)]
    pub(crate) fn completed(&self) -> &ResponseEnvelope {
        match self {
            Self::Completed(envelope) => envelope,
            _ => panic!("expected completed response"),
        }
    }

    pub fn from_result<T: Serialize>(locale: OutputLocale, result: Result<T, AppError>) -> Self {
        match result {
            Ok(data) => match serde_json::to_value(data) {
                Ok(data) => Self::Completed(ResponseEnvelope {
                    code: crate::i18n::CODE_OK,
                    data,
                    message: crate::i18n::response_message(locale, crate::i18n::CODE_OK).into(),
                }),
                Err(error) => Self::failure(
                    locale,
                    ErrorScope::named("responseSerialization").source(error),
                ),
            },
            Err(error) => Self::failure(locale, error),
        }
    }

    pub fn from_scoped_result<T: Serialize, E: Into<ErrorInput>>(
        scope: ErrorScope,
        locale: OutputLocale,
        result: Result<T, E>,
    ) -> Self {
        match result {
            Ok(value) => Self::from_result(locale, Ok(value)),
            Err(error) => {
                let error = error.into();
                match NotAdmitted::in_input(&error) {
                    Some(result) => Self::NotAdmitted(result),
                    None => match GitMaterialChange::from_input(&error) {
                        Some(change) => Self::GitMaterialChanged(change),
                        None => Self::failure(locale, transport_error(scope, error)),
                    },
                }
            }
        }
    }

    pub fn failure(locale: OutputLocale, error: AppError) -> Self {
        native::remember_failure(&error);
        Self::Completed(ResponseEnvelope {
            code: error.code.get(),
            data: failure_data(&error),
            message: crate::i18n::response_message(locale, error.code.get()).into(),
        })
    }
}

pub(crate) fn failure_data(error: &AppError) -> Value {
    let mut data = error.diagnostic_data();
    let input = ErrorInput::from(error.clone());
    if let Some(reason) = crate::agents::session_access_reason(&input) {
        data["sessionAccessBlocked"] = serde_json::json!({"reason": reason});
        data["reportable"] =
            serde_json::json!(!crate::agents::is_expected_session_access_block(&input));
    }
    data
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod module_error_tests;

#[cfg(test)]
mod session_access_tests;
