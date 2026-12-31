#![deny(unused_must_use)]
use super::{AppError, AppResponse, unwind};
use crate::control_plane::exit::ExitCoordinator;
use crate::control_plane::task_supervisor::{self, TaskLifetime, TaskOutcome};
use crate::runtime_log::operation_trace::Operation;
use std::{
    cell::RefCell,
    future::Future,
    panic::UnwindSafe,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
pub(crate) use tauri::ipc::{CommandArg, CommandItem};
use tauri::ipc::{InvokeError, InvokeResponseBody, IpcResponse};
use tauri::{Manager, Runtime};

pub(crate) mod private;

pub(crate) struct Invoke<R: Runtime = tauri::Wry> {
    pub message: tauri::ipc::InvokeMessage<R>,
    pub resolver: Resolver<R>,
    pub acl: Option<Vec<tauri::utils::acl::resolved::ResolvedCommand>>,
}

#[derive(Default)]
struct RequestContext {
    trace: Option<Arc<Operation>>,
    primary: Mutex<Option<AppError>>,
    transferred: AtomicBool,
    consumed: AtomicBool,
}
impl RequestContext {
    fn failure(&self) -> Option<AppError> {
        self.primary.lock().ok().and_then(|primary| primary.clone())
    }

    fn retain_failure(&self, failure: AppError) -> AppError {
        match self.failure() {
            Some(primary) if primary.error_id() == failure.error_id() => failure,
            Some(mut primary) => {
                primary.handling_failed(failure);
                primary
            }
            None => failure,
        }
    }
}
thread_local! { static SYNC_CONTEXT: RefCell<Option<Arc<RequestContext>>> = const { RefCell::new(None) }; }
tokio::task_local! { static ASYNC_CONTEXT: Arc<RequestContext>; }

fn current_context() -> Option<Arc<RequestContext>> {
    ASYNC_CONTEXT
        .try_with(Arc::clone)
        .ok()
        .or_else(|| SYNC_CONTEXT.with(|slot| slot.borrow().clone()))
}

pub(crate) fn operation() -> Option<Arc<Operation>> {
    current_context()?.trace.clone()
}

pub(crate) fn remember_failure(error: &AppError) {
    if let Some(context) = current_context()
        && let Ok(mut primary) = context.primary.lock()
    {
        *primary = Some(error.clone());
    }
}

struct ContextGuard(Option<Arc<RequestContext>>);
impl Drop for ContextGuard {
    fn drop(&mut self) {
        SYNC_CONTEXT.with(|slot| *slot.borrow_mut() = self.0.take());
    }
}

pub(crate) fn invoke<R: Runtime>(
    invoke: tauri::ipc::Invoke<R>,
    handler: impl FnOnce(Invoke<R>) -> bool + UnwindSafe,
) -> bool {
    let operation = invoke.message.command().to_owned();
    let _duration = crate::runtime_log::host_diagnostics::crashes::activity("action", &operation);
    let app = invoke.message.webview().app_handle().clone();
    let context = Arc::new(RequestContext {
        trace: Operation::begin(
            &operation,
            invoke
                .message
                .headers()
                .get("x-sdable-request")
                .and_then(|v| v.to_str().ok()),
            invoke.message.webview().label() == "main",
        ),
        ..RequestContext::default()
    });
    let resolver = Resolver {
        inner: invoke.resolver,
        app,
        operation,
        context: Arc::clone(&context),
    };
    let emergency = resolver.clone();
    let _guard = ContextGuard(SYNC_CONTEXT.with(|slot| slot.replace(Some(context))));
    let mut owned = std::panic::AssertUnwindSafe(Some(Invoke {
        message: invoke.message,
        resolver,
        acl: invoke.acl,
    }));
    match unwind::sync("nativeCommand", move || {
        handler(owned.take().expect("single invocation"))
    }) {
        Ok(handled) => handled,
        Err(error) => {
            if !emergency.context.transferred.load(Ordering::Acquire) {
                emergency.reject_failure(error);
            } else {
                task_supervisor::report(&emergency.app, error);
            }
            true
        }
    }
}

pub(crate) struct Resolver<R: Runtime> {
    inner: tauri::ipc::InvokeResolver<R>,
    app: tauri::AppHandle<R>,
    operation: String,
    context: Arc<RequestContext>,
}
impl<R: Runtime> Clone for Resolver<R> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            app: self.app.clone(),
            operation: self.operation.clone(),
            context: Arc::clone(&self.context),
        }
    }
}
impl<R: Runtime> Resolver<R> {
    pub(crate) fn respond_async_serialized<F>(self, work: F)
    where
        F: Future<Output = Result<InvokeResponseBody, InvokeError>> + Send + 'static,
    {
        let owner = match task_supervisor::supervisor(&self.app) {
            Ok(owner) => owner,
            Err(error) => {
                self.reject_failure(error);
                return;
            }
        };
        let context = Arc::clone(&self.context);
        let finish = self.clone();
        let lifetime = if matches!(
            self.operation.as_str(),
            "resolve_app_exit"
                | "return_from_app_update"
                | "install_app_update"
                | "restart_after_uncertain_install"
                | "force_quit_app"
                | "request_preparation_exit"
                | "get_app_exit_request"
                | "get_startup_diagnostics"
                | "read_host_diagnostics"
                | "read_operation_trace"
                | "record_page_trace"
                | "reveal_operation_trace"
                | "get_startup_preparation"
        ) {
            TaskLifetime::Shutdown
        } else {
            TaskLifetime::Work
        };
        let continuation = matches!(
            self.operation.as_str(),
            "get_agent_interaction"
                | "get_agent_permission_attention"
                | "respond_agent_interaction"
                | "open_agent_interaction_url"
                | "stop_change_execution"
                | "stop_accept_change"
                | "stop_project_execution"
                | "retry_preview_bundle_cleanup"
        );
        let command = self.operation.clone();
        // Keep the command future out of the nested observation and supervision frames.
        let work = Box::pin(work);
        let work = ASYNC_CONTEXT.scope(Arc::clone(&context), async move {
            if let Some(trace) = &context.trace {
                trace.dispatch();
            }
            let result =
                crate::runtime_log::host_diagnostics::crashes::observed("action", &command, work)
                    .await;
            if let Some(trace) = &context.trace {
                trace.executed();
            }
            TaskOutcome::with_primary(result, context.failure())
        });
        let settle = move |outcome| async move {
            match outcome {
                Ok(result) => finish.respond_serialized(result),
                Err(error) => finish.reject_failure(error),
            }
            Ok(())
        };
        let submitted = if lifetime == TaskLifetime::Shutdown || continuation {
            owner
                .submit("nativeCommand", lifetime, work, settle)
                .map_err(sdable_core::error::ErrorInput::from)
        } else {
            match self.app.try_state::<Arc<ExitCoordinator>>() {
                Some(exit) => owner.submit_top_level(&exit, "nativeCommand", work, settle),
                None => Err(
                    sdable_core::error::ErrorScope::named("hostTaskAdmissionFailed")
                        .message("application exit coordinator is unavailable")
                        .into(),
                ),
            }
        };
        match submitted {
            Ok(()) => {
                self.context.transferred.store(true, Ordering::Release);
            }
            Err(error) => match super::NotAdmitted::in_input(&error) {
                Some(result) => {
                    self.respond_serialized(Err(InvokeError(serde_json::json!(result))))
                }
                None => self.reject_failure(super::transport_error(
                    sdable_core::error::ErrorScope::named("hostTaskAdmissionFailed"),
                    error,
                )),
            },
        }
    }

    pub(crate) fn respond<T: IpcResponse>(self, value: Result<T, InvokeError>) {
        let result = value.and_then(serialize_response);
        self.respond_serialized(result);
    }

    pub(crate) fn reject<T: serde::Serialize>(self, error: T) {
        self.invoke_error(InvokeError::from(error));
    }

    pub(crate) fn invoke_error(self, error: InvokeError) {
        self.respond_serialized(Err(error));
    }

    fn respond_serialized(self, value: Result<InvokeResponseBody, InvokeError>) {
        if self.context.consumed.swap(true, Ordering::AcqRel) {
            return;
        }
        let emergency = self.clone();
        // Only the outer envelope can indicate a command failure. A successful
        // history projection may itself serialize an earlier CommandError.
        let (outcome, fault) = if self.context.trace.is_some() {
            match &value {
                Err(error) => classify_reply(&error.0, true),
                Ok(InvokeResponseBody::Json(body))
                    if self.context.failure().is_some()
                        || body.len() <= 1024 && body.contains("\"kind\"") =>
                {
                    serde_json::from_str(body)
                        .map(|value| classify_reply(&value, false))
                        .unwrap_or(("returned", None))
                }
                _ => ("returned", None),
            }
        } else {
            ("returned", None)
        };
        if let Err(mut failure) = unwind::sync(
            "nativeReplyDelivery",
            std::panic::AssertUnwindSafe(|| {
                self.inner.respond(value.map(tauri::ipc::Response::new));
            }),
        ) {
            failure = emergency.context.retain_failure(failure);
            if let Some(context) = failure.context.as_object_mut() {
                context.insert("command".into(), emergency.operation.into());
                context.insert("replyDelivery".into(), "unconfirmed".into());
            }
            if let Some(trace) = &emergency.context.trace {
                trace.finish("unconfirmed", Some(&failure));
            }
            task_supervisor::report(&emergency.app, failure);
        } else if let Some(trace) = &emergency.context.trace {
            trace.reply(outcome, fault);
        }
    }

    fn reject_failure(self, mut failure: AppError) {
        failure = self.context.retain_failure(failure);
        if let Some(context) = failure.context.as_object_mut() {
            context.insert("command".into(), self.operation.clone().into());
        }
        crate::runtime_log::host_diagnostics::record(&mut failure);
        if let Ok(mut primary) = self.context.primary.lock() {
            *primary = Some(failure.clone());
        }
        let response = minimal_failure(&failure);
        self.respond_serialized(Err(InvokeError(serde_json::json!(response))));
    }
}

fn classify_reply(
    value: &serde_json::Value,
    rejected: bool,
) -> (
    &'static str,
    Option<crate::runtime_log::operation_trace::Fault>,
) {
    if matches!(
        value["kind"].as_str(),
        Some("notAdmitted" | "gitMaterialChanged")
    ) && value.get("code").is_none()
    {
        return ("refused", None);
    }
    if let Some(code) = value["code"].as_u64().filter(|code| *code != 0)
        && value["message"].is_string()
        && let Some(data) = value.get("data")
    {
        return (
            "failed",
            Some(crate::runtime_log::operation_trace::Fault::from_data(
                code, data, &mut 12,
            )),
        );
    }
    (if rejected { "failed" } else { "returned" }, None)
}

fn serialize_response<T: IpcResponse>(value: T) -> Result<InvokeResponseBody, InvokeError> {
    value.body().map_err(|error| {
        let failure = sdable_core::error::ErrorScope::named("responseSerialization").source(error);
        let mut failure = match current_context() {
            Some(context) => context.retain_failure(failure),
            None => failure,
        };
        crate::runtime_log::host_diagnostics::record(&mut failure);
        remember_failure(&failure);
        InvokeError(serde_json::json!(minimal_failure(&failure)))
    })
}

pub(crate) fn minimal_failure(error: &AppError) -> AppResponse {
    AppResponse::Completed(super::ResponseEnvelope {
        code: error.code.get(),
        data: error.minimal_diagnostic_data(),
        message: "Host execution failed; inspect diagnostics before retrying".into(),
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod admission_tests;
