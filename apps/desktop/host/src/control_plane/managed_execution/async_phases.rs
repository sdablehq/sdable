use super::*;

impl ManagedExecution<'_> {
    pub(crate) async fn step_async<T: Send + 'static>(
        &mut self,
        key: &str,
        work: impl std::future::Future<Output = Result<T, ScopedError>>,
    ) -> Result<T, ScopedError> {
        self.step_result_async(key, async { work.await.map(StepResult::Completed) })
            .await
    }

    pub(crate) async fn step_with_async<T: Send + 'static>(
        &mut self,
        key: &str,
        work: impl for<'borrow> FnOnce(
            &'borrow mut Self,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<T, ScopedError>> + Send + 'borrow>,
        >,
    ) -> Result<T, ScopedError> {
        let start = key.to_owned();
        self.receipt_batch("Action receipt step", move |owner| owner.start_step(&start))
            .await?;
        let result = work(self).await.map(StepResult::Completed);
        let key = key.to_owned();
        self.receipt_result(result, None, move |owner, result, _| {
            owner.settle_step(&key, result)
        })
        .await
    }

    pub(crate) async fn step_result_async<T: Send + 'static>(
        &mut self,
        key: &str,
        work: impl std::future::Future<Output = Result<StepResult<T>, ScopedError>>,
    ) -> Result<T, ScopedError> {
        let start = key.to_owned();
        self.receipt_batch("Action receipt step", move |owner| owner.start_step(&start))
            .await?;
        let result = work.await;
        let key = key.to_owned();
        self.receipt_result(result, None, move |owner, result, _| {
            owner.settle_step(&key, result)
        })
        .await
    }

    pub(crate) async fn execute_async<T: Send + 'static>(
        mut self,
        work: impl for<'borrow> FnOnce(
            &'borrow mut Self,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<T, ScopedError>> + Send + 'borrow>,
        >,
        result: impl FnOnce(&T) -> (Option<serde_json::Value>, Option<u64>),
    ) -> Result<T, ScopedError> {
        let outcome = work(&mut self).await;
        if outcome.is_ok() && self.receipt.terminal {
            return outcome;
        }
        let summary = outcome.as_ref().ok().map(result);
        self.receipt_result(outcome, None, move |owner, result, _| match result {
            Ok(value) => {
                if let Some((summary, revision)) = summary {
                    owner.observe_completion(summary, revision)?;
                }
                Ok(value)
            }
            Err(mut error) => {
                if owner.terminal {
                    owner.observe_diagnostic(&mut error);
                } else {
                    owner.observe_failure(&mut error);
                }
                Err(error)
            }
        })
        .await
    }

    pub(super) async fn drain_domain_progress_blocking<
        E: Into<super::super::domain_progress::DomainProgress>,
    >(
        &mut self,
        receiver: &mut super::super::domain_progress::DomainProgressReceiver<E>,
        mut observe: impl FnMut(&E) -> Result<(), ErrorInput>,
    ) -> Vec<ErrorInput> {
        let mut errors = Vec::new();
        while let Some(event) = receiver.recv().await {
            if let Err(error) = observe(&event) {
                errors.push(error);
            }
            if let Err(error) = self.receipt.apply_progress(event.into()) {
                errors.push(error);
            }
        }
        errors
    }

    pub(crate) async fn drain_domain_progress<
        E: Into<super::super::domain_progress::DomainProgress>,
    >(
        &mut self,
        receiver: &mut super::super::domain_progress::DomainProgressReceiver<E>,
        mut observe: impl FnMut(&E) -> Result<(), ErrorInput>,
    ) -> Vec<ErrorInput> {
        let mut errors = Vec::new();
        while let Some(event) = receiver.recv().await {
            if let Err(error) = observe(&event) {
                errors.push(error);
            }
            let event = event.into();
            if let Err(error) = self
                .receipt_batch("Action receipt step", move |owner| {
                    owner
                        .apply_progress(event)
                        .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
                })
                .await
            {
                errors.push(error.into());
            }
        }
        errors
    }
}

impl ManagedExecution<'_> {

    pub(crate) async fn execute_stop_all_async(
        mut self,
        work: impl for<'borrow> FnOnce(
            &'borrow mut Self,
        ) -> std::pin::Pin<
            Box<
                dyn std::future::Future<
                        Output = Result<crate::StopProjectExecutionResult, ScopedError>,
                    > + Send
                    + 'borrow,
            >,
        >,
    ) -> Result<crate::StopProjectExecutionResult, ScopedError> {
        let result = work(&mut self).await;
        let (result, primary) = TypedActionDispatch::observed_stop(result);
        self.receipt_result(result, primary, |owner, result, primary| {
            owner.settle_stop_all(result, primary)
        })
        .await
    }

    pub(crate) async fn step_stop_result_async(
        &mut self,
        key: &str,
        work: impl std::future::Future<Output = Result<crate::StopProjectExecutionResult, ScopedError>>,
    ) -> Result<crate::StopProjectExecutionResult, ScopedError> {
        let start = key.to_owned();
        self.receipt_batch("Action receipt step", move |owner| owner.start_step(&start))
            .await?;
        let result = work.await;
        let key = key.to_owned();
        let (result, primary) = TypedActionDispatch::observed_stop(result);
        self.receipt_result(result, primary, move |owner, result, primary| {
            owner.settle_stop_step(&key, result, primary)
        })
        .await
    }
}

impl TypedActionDispatch<'_> {
    fn apply_progress(
        &mut self,
        event: super::super::domain_progress::DomainProgress,
    ) -> Result<(), ErrorInput> {
        match event {
            super::super::domain_progress::DomainProgress::AdmitChildren {
                parent_key,
                steps,
                accepted,
            } => {
                let result = self.admit_children(&parent_key, steps);
                let _ = accepted.send(result.clone());
                result
            }
            super::super::domain_progress::DomainProgress::Step {
                key,
                status,
                detail,
                diagnostic,
                started_at_ms,
                finished_at_ms,
            } => self.dependency_fact(
                &key,
                status,
                detail,
                diagnostic.as_ref(),
                started_at_ms,
                finished_at_ms,
            ),
        }
    }
    fn project_stop_failure(
        outcome: &mut crate::StopProjectExecutionResult,
        primary: &ScopedError,
    ) {
        if let Some(failed) = outcome.failures.first_mut() {
            failed.error = primary.technical_detail.clone();
            failed.diagnostic =
                crate::response::diagnostic("stop_project_execution", primary.clone());
        }
    }
    fn observed_stop(
        result: Result<crate::StopProjectExecutionResult, ScopedError>,
    ) -> (
        Result<crate::StopProjectExecutionResult, ScopedError>,
        Option<ScopedError>,
    ) {
        let primary = match &result {
            Err(error) => Some(error.clone()),
            Ok(outcome) => outcome.failures.first().map(|failed| {
                crate::response::error_from_response(&failed.diagnostic).unwrap_or_else(|| {
                    ErrorScope::named("stop_project_execution").message(&failed.error)
                })
            }),
        };
        (result, primary)
    }
    fn settle_stop_all(
        &mut self,
        mut result: Result<crate::StopProjectExecutionResult, ScopedError>,
        primary: &mut Option<ScopedError>,
    ) -> Result<crate::StopProjectExecutionResult, ScopedError> {
        match &mut result {
            Ok(outcome) => {
                if let Some(primary) = primary.as_ref() {
                    Self::project_stop_failure(outcome, primary);
                }
                let summary = serde_json::json!(outcome);
                if let Some(primary) = primary.as_mut() {
                    self.observe_interruption(primary)?;
                    self.update(|action| {
                        if let Some(object) = action
                            .result_summary
                            .as_mut()
                            .and_then(serde_json::Value::as_object_mut)
                        {
                            object.insert("stopResult".into(), summary);
                        }
                    })
                    .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))?;
                } else if !outcome.pending.is_empty() {
                    self.update(|action| {
                        action.status = ActionStatus::NeedsInput;
                        action.result_reason = Some("stop.pending".into());
                        action.blocker = Some("Stop request has unresolved resource owners".into());
                        action.recoverable = true;
                        action.result_summary = Some(summary);
                    })
                    .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))?;
                    self.terminal = true;
                } else {
                    self.observe_completion(Some(summary), None)?;
                }
            }
            Err(error) => self.observe_failure(error),
        }
        result
    }
    fn settle_stop_step(
        &mut self,
        key: &str,
        mut result: Result<crate::StopProjectExecutionResult, ScopedError>,
        primary: &mut Option<ScopedError>,
    ) -> Result<crate::StopProjectExecutionResult, ScopedError> {
        match &mut result {
            Ok(outcome) => {
                let (status, detail) = if let Some(primary) = primary.as_mut() {
                    let detail = primary.technical_detail.clone();
                    self.observe_diagnostic(primary);
                    (ActionStepStatus::Failed, Some(detail))
                } else if !outcome.pending.is_empty() {
                    (
                        ActionStepStatus::Active,
                        Some(
                            outcome
                                .pending
                                .iter()
                                .map(|item| item.notice.as_str())
                                .collect::<Vec<_>>()
                                .join("; "),
                        ),
                    )
                } else {
                    (ActionStepStatus::Completed, None)
                };
                self.dependency_step(key, status, detail)
                    .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))?;
                if let Some(primary) = primary.as_ref() {
                    Self::project_stop_failure(outcome, primary);
                }
            }
            Err(error) => self.record_step_failure(key, error),
        }
        result
    }
}
