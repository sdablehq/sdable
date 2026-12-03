use sdable_core::action::{ActionStep, ActionStepStatus};
use sdable_core::error::ErrorInput;
use std::sync::Arc;

pub(crate) type ExitProgress = Arc<dyn Fn(ActionStep) + Send + Sync>;

pub(crate) fn project_label(name: Option<&str>) -> String {
    match name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("停止「{name}」中的工作"),
        None => "停止项目中的工作（名称不可用）".into(),
    }
}

pub(crate) struct ProjectProgress {
    publish: Option<ExitProgress>,
    previous: Option<String>,
}
impl ProjectProgress {
    pub(crate) fn new(publish: Option<ExitProgress>) -> Self {
        Self {
            publish,
            previous: None,
        }
    }
    pub(crate) fn begin(&mut self, key: &str, label: &str, detail: Option<String>) -> Stage {
        let step = ActionStep {
            key: key.into(),
            label: Some(label.into()),
            depends_on: Some(self.previous.iter().cloned().collect()),
            status: ActionStepStatus::Active,
            detail,
            started_at_ms: crate::control_plane::now_ms().ok(),
            ..Default::default()
        };
        if let Some(publish) = &self.publish {
            publish(step.clone());
        }
        self.previous = Some(key.into());
        Stage {
            publish: self.publish.clone(),
            step,
        }
    }
    pub(crate) fn enabled(&self) -> bool {
        self.publish.is_some()
    }
    pub(crate) fn observer(&self) -> Option<ExitProgress> {
        self.publish.clone()
    }
}

pub(crate) struct Stage {
    publish: Option<ExitProgress>,
    step: ActionStep,
}
impl Stage {
    pub(crate) fn returned<T>(mut self, result: &Result<T, ErrorInput>) {
        match result {
            Ok(_) => self.step.status = ActionStepStatus::Completed,
            Err(error) => {
                self.step.status = ActionStepStatus::Failed;
                let diagnostic =
                    crate::response::diagnostic("stop_project_execution", error.clone());
                self.append_detail(error.as_error().to_string());
                self.step.diagnostic = Some(serde_json::json!(diagnostic));
            }
        }
        self.publish_returned();
    }
    pub(crate) fn pending(mut self, notice: &str) {
        self.step.status = ActionStepStatus::Pending;
        self.append_detail(notice.into());
        self.publish_returned();
    }
    pub(crate) fn completed(mut self, detail: String) {
        self.step.status = ActionStepStatus::Completed;
        self.append_detail(detail);
        self.publish_returned();
    }
    fn append_detail(&mut self, detail: String) {
        self.step.detail = Some(match self.step.detail.take() {
            Some(identity) => format!("{identity}\n{detail}"),
            None => detail,
        });
    }
    fn publish_returned(mut self) {
        self.step.finished_at_ms = crate::control_plane::now_ms().ok();
        if let Some(publish) = self.publish {
            publish(self.step);
        }
    }
}

pub(crate) fn session_context(sessions: &[sdable_core::session::AgentSession]) -> Option<String> {
    (!sessions.is_empty()).then(|| {
        sessions
            .iter()
            .map(|session| {
                let mut context = format!(
                    "Session {}：{}",
                    session.id.as_str(),
                    session.title.as_deref().unwrap_or("未命名会话")
                );
                if let Some(change) = session.change_id() {
                    context.push_str(&format!("；Change {}", change.as_str()));
                }
                context
            })
            .collect::<Vec<_>>()
            .join("\n")
    })
}
