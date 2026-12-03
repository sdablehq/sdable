use super::progress::ExitProgress;
use crate::commands::attempt_runtime_stop::AttemptStopOutcome;
use sdable_core::{
    action::{ActionStep, ActionStepStatus},
    error::ErrorInput,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

#[derive(Clone)]
pub(crate) struct PreviewProgress {
    publish: ExitProgress,
    prefix: String,
    context: String,
    names: BTreeMap<String, String>,
    observed: Arc<Mutex<BTreeMap<String, ActionStep>>>,
}
impl PreviewProgress {
    pub(crate) fn new(
        publish: ExitProgress,
        attempt: &sdable_core::authority::AttemptRecord,
        title: Option<String>,
        names: BTreeMap<String, String>,
    ) -> Self {
        Self {
            publish,
            prefix: format!("preview:{}", attempt.id.as_str()),
            context: format!(
                "Change {}：{}\nAttempt {}",
                attempt.change_id.as_str(),
                title.as_deref().unwrap_or("未命名变更"),
                attempt.id.as_str()
            ),
            names,
            observed: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }
    pub(crate) fn observer(&self) -> ExitProgress {
        let progress = self.clone();
        Arc::new(move |step| progress.observe(step))
    }
    fn observe(&self, mut step: ActionStep) {
        let original = step.key.clone();
        let native = original
            .strip_prefix("nativeRelease:")
            .and_then(|key| key.split_once('/'));
        let (service, phase) = original
            .strip_prefix("stop:")
            .unwrap_or(&original)
            .split_once('/')
            .map_or(
                (original.strip_prefix("stop:").unwrap_or(&original), None),
                |(service, phase)| (service, Some(phase)),
            );
        let (service, phase) = native.map_or((service, phase), |(service, _)| (service, None));
        let name = self
            .names
            .get(service)
            .map(String::as_str)
            .unwrap_or(service);
        step.label = Some(if native.is_some() {
            format!("等待「{name}」原生预览控制权释放并核查结果")
        } else {
            match (original.as_str(), phase) {
                ("scope", _) => "核查 Preview 资源与停止结果".into(),
                ("nativeReleaseScope", _) => "核查原生预览控制权释放范围".into(),
                ("stop:tilt", _) => "核查并收尾 Preview 控制进程".into(),
                (_, Some("closeOwner")) => format!("关闭「{name}」的服务资源"),
                (_, Some("recordBinding")) => format!("保存「{name}」的停止结果"),
                _ => format!("停止 Preview 服务「{name}」"),
            }
        });
        step.key = format!("{}/{}", self.prefix, step.key);
        step.parent_key = phase.map(|_| format!("{}/stop:{service}", self.prefix));
        step.depends_on = None;
        let context = if original == "stop:tilt" {
            format!("{}\nPreview 控制进程：Tilt", self.context)
        } else if original == "scope" || original == "nativeReleaseScope" {
            self.context.clone()
        } else {
            format!("{}\nService {service}", self.context)
        };
        step.detail = Some(match step.detail {
            Some(detail) => format!("{context}\n{detail}"),
            None => context,
        });
        self.publish_step(step);
    }
    fn publish_step(&self, mut step: ActionStep) {
        if let Ok(mut observed) = self.observed.lock() {
            let scope = format!("{}/scope", self.prefix);
            if step.key != scope && step.parent_key.is_none() && observed.contains_key(&scope) {
                step.parent_key = Some(scope);
            }
            if let Some(previous) = observed.get(&step.key) {
                step.started_at_ms = previous.started_at_ms.or(step.started_at_ms);
                step.diagnostic = step.diagnostic.or_else(|| previous.diagnostic.clone());
            }
            observed.insert(step.key.clone(), step.clone());
            (self.publish)(step);
        }
    }
    fn check_failed(
        &self,
        key: String,
        service: Option<&str>,
        error: &ErrorInput,
        at: Option<u64>,
    ) {
        let (label, context) = match service {
            Some(service) => {
                let name = self
                    .names
                    .get(service)
                    .map(String::as_str)
                    .unwrap_or(service);
                (
                    format!("核查「{name}」的资源失败"),
                    format!("{}\nService {service}", self.context),
                )
            }
            None => ("核查 Preview 资源失败".into(), self.context.clone()),
        };
        self.publish_step(ActionStep {
            key: format!("{}/{key}", self.prefix),
            label: Some(label),
            status: ActionStepStatus::Failed,
            detail: Some(format!("{context}\n{}", error.as_error())),
            diagnostic: Some(crate::response::diagnostic(
                "stop_project_execution",
                error.clone(),
            )),
            finished_at_ms: at,
            ..Default::default()
        });
    }
    fn native_failure_recorded(&self, error: &ErrorInput) -> bool {
        let original = crate::response::diagnostic("stop_project_execution", error.clone());
        let Some(identity) = original["data"]["errorId"].as_str() else {
            return false;
        };
        self.observed.lock().ok().is_some_and(|steps| {
            steps.values().any(|step| {
                step.key
                    .starts_with(&format!("{}/nativeRelease", self.prefix))
                    && step.status == ActionStepStatus::Failed
                    && step.diagnostic.as_ref().is_some_and(|diagnostic| {
                        diagnostic["data"]["errorId"].as_str() == Some(identity)
                    })
            })
        })
    }
    pub(crate) fn returned(&self, result: &Result<AttemptStopOutcome, ErrorInput>) {
        let at = crate::control_plane::now_ms().ok();
        if let Ok(outcome) = result {
            for (index, (instance, error)) in outcome.failures.iter().enumerate() {
                let service = instance.service_id.as_str();
                let represented = self.native_failure_recorded(error)
                    || self.observed.lock().ok().is_some_and(|steps| {
                        steps.contains_key(&format!("{}/stop:{service}", self.prefix))
                    });
                if !represented {
                    self.check_failed(format!("check:{service}:{index}"), Some(service), error, at);
                }
            }
            for (index, error) in outcome.unscoped_failures.iter().enumerate() {
                if !self.native_failure_recorded(error) {
                    self.check_failed(format!("checkScope:{index}"), None, error, at);
                }
            }
        }
        if let Err(error) = result {
            let empty = self
                .observed
                .lock()
                .ok()
                .is_some_and(|steps| steps.is_empty());
            if empty {
                self.observe(ActionStep {
                    key: "scope".into(),
                    status: ActionStepStatus::Failed,
                    detail: Some(error.as_error().to_string()),
                    diagnostic: Some(crate::response::diagnostic(
                        "stop_project_execution",
                        error.clone(),
                    )),
                    finished_at_ms: at,
                    ..Default::default()
                });
                return;
            }
        }
        if let Ok(mut observed) = self.observed.lock() {
            for step in observed.values_mut() {
                let service = step
                    .key
                    .strip_prefix(&format!("{}/stop:", self.prefix))
                    .and_then(|key| (!key.contains('/') && key != "tilt").then_some(key));
                let failure = match result {
                    Err(error)
                        if step.status == ActionStepStatus::Active
                            || (step.status == ActionStepStatus::Failed
                                && step.diagnostic.is_none()) =>
                    {
                        Some(error.clone())
                    }
                    Ok(outcome) if step.key == format!("{}/scope", self.prefix) => outcome
                        .failures
                        .first()
                        .map(|(_, error)| error.clone())
                        .or_else(|| outcome.unscoped_failures.first().cloned()),
                    Ok(outcome) => service.and_then(|service| {
                        outcome
                            .failures
                            .iter()
                            .find(|(instance, _)| instance.service_id.as_str() == service)
                            .map(|(_, error)| error.clone())
                    }),
                    _ => None,
                };
                if let Some(error) = failure {
                    step.status = ActionStepStatus::Failed;
                    step.diagnostic = Some(crate::response::diagnostic(
                        "stop_project_execution",
                        error.clone(),
                    ));
                    step.detail = Some(format!(
                        "{}\n{}",
                        step.detail.as_deref().unwrap_or(""),
                        error.as_error()
                    ));
                    step.finished_at_ms = step.finished_at_ms.or(at);
                } else if step.key == format!("{}/scope", self.prefix)
                    && matches!(result, Ok(outcome) if outcome.pending.is_empty())
                {
                    step.status = ActionStepStatus::Completed;
                    step.finished_at_ms = at;
                } else if step.status == ActionStepStatus::Active
                    || matches!(result, Ok(outcome)
                    if service.is_some_and(|service| outcome.pending.iter().any(|instance| instance.service_id.as_str() == service)))
                {
                    step.status = ActionStepStatus::Pending;
                    step.detail = Some(format!(
                        "{}\nPreview 资源或停止结果仍未确认",
                        step.detail.as_deref().unwrap_or("")
                    ));
                    step.finished_at_ms = at;
                }
                (self.publish)(step.clone());
            }
        }
    }
}
