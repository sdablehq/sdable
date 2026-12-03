use super::exit_failure;
use crate::response::{AppError, AppResponse};
use sdable_core::{error::ErrorInput, session_context::OutputLocale};

pub(super) type ExitResource = crate::control_plane::shutdown::CloseResource;

impl ExitResource {
    pub(super) fn project_failure(
        project: &str,
        target: &str,
        resource: &str,
        service: Option<&str>,
    ) -> Self {
        Self {
            project: project.into(),
            target: target.into(),
            resource: resource.into(),
            service: service.map(str::to_owned),
        }
    }

    pub(super) fn preview(project: &str, attempt: &str, service: &str) -> Self {
        Self::project_failure(project, "attemptServices", attempt, Some(service))
    }
}

struct Failure {
    resource: Option<ExitResource>,
    summary: String,
    error: AppError,
}

#[derive(Default)]
pub(super) struct ExitFailures(Vec<Failure>);

impl ExitFailures {
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn record(
        &mut self,
        resource: Option<ExitResource>,
        summary: String,
        error: ErrorInput,
    ) {
        let error = exit_failure(error.context(summary.clone()));
        if let Some(existing) = self.0.iter_mut().find(|failure| {
            resource
                .as_ref()
                .is_some_and(|key| failure.resource.as_ref() == Some(key))
        }) {
            existing.error.handling_failed(error);
        } else {
            self.0.push(Failure {
                resource,
                summary,
                error,
            });
        }
    }

    #[cfg(test)]
    pub(super) fn pending(&mut self, resource: ExitResource, summary: String) {
        if let Some(existing) = self
            .0
            .iter_mut()
            .find(|failure| failure.resource.as_ref() == Some(&resource))
        {
            existing.error =
                exit_failure(ErrorInput::from(existing.error.clone()).context(summary));
        } else {
            self.record(
                Some(resource),
                summary.clone(),
                ErrorInput::message(summary),
            );
        }
    }

    pub(super) fn observe<T>(&mut self, result: Result<T, ErrorInput>, context: &str) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                let error = error.context(context);
                if let Some(primary) = self.0.first_mut() {
                    primary.error.handling_failed(exit_failure(error));
                } else {
                    self.record(None, context.into(), error);
                }
                None
            }
        }
    }

    pub(super) fn into_result(
        self,
        stopped_project_count: usize,
        connection_recovery: Vec<String>,
    ) -> super::AppExitResult {
        let (failures, diagnostics) = self.into_parts();
        super::AppExitResult {
            stopped_project_count,
            failures,
            notices: Vec::new(),
            diagnostics,
            connection_recovery,
        }
    }

    pub(super) fn into_parts(self) -> (Vec<String>, Vec<AppResponse>) {
        self.0
            .into_iter()
            .map(|failure| {
                (
                    failure.summary,
                    AppResponse::failure(OutputLocale::EnUs, failure.error),
                )
            })
            .unzip()
    }
}

#[cfg(test)]
mod tests;
