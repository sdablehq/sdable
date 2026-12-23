use super::*;
use sdable_core::error::ErrorInput;
use serde::Deserialize;
mod forms;
mod interaction_projection;
pub(crate) use interaction_projection::{interaction_event, interaction_kind};

mod catalog;
mod session_features;
mod session_profile;
pub use forms::FormSchema;
pub(crate) use session_features::{SessionViewId, ToolFacts, resolve_surface, resolve_views};
#[cfg(test)]
pub(crate) use session_profile::ApprovalPolicy;
pub(crate) use session_profile::{
    ContextSource, ResidualApproval, RoleGrant, RoleIdentity, SessionRoleContract, TurnSurface,
    execution_boundary, for_session,
};

pub(crate) use catalog::attach_catalog;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "arguments", rename_all = "camelCase")]
pub enum InteractionPayload {
    Questions(UserInputArgs),
    Form(FormArgs),
    Url(UrlArgs),
    Permission(agents::AgentPermissionRequest),
    DefinitionRevision(DefinitionRevisionArgs),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionRevisionArgs {
    pub proposal_revision: u64,
    pub proposal_fingerprint: String,
    pub submission_fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FormArgs {
    pub message: String,
    pub requested_schema: FormSchema,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UrlArgs {
    pub message: String,
    pub url: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ElicitationAction {
    Accept,
    Decline,
    Cancel,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElicitationResponse {
    pub action: ElicitationAction,
    pub content: Option<Value>,
}
fn text_valid(value: &str, limit: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= limit
}
impl InteractionPayload {
    pub(crate) fn validate_submission(&self) -> Result<(), ErrorInput> {
        self.validate().map_err(|error| {
            let detail = format!("Invalid interaction request: {}", error.as_error());
            agents::tool_rejection_source(error.context(detail))
        })
    }

    pub fn validate(&self) -> Result<(), ErrorInput> {
        match self {
            Self::Questions(args) => args.validate(),
            Self::DefinitionRevision(args) => {
                if args.proposal_fingerprint.len() == 64
                    && args
                        .proposal_fingerprint
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit())
                {
                    Ok(())
                } else {
                    Err("Invalid Definition proposal reference".into())
                }
            }
            Self::Permission(request) => request.validate(),
            Self::Form(args) => {
                if !text_valid(&args.message, 2000) {
                    return Err("Invalid form message".into());
                }
                args.requested_schema.validate()
            }
            Self::Url(args) => {
                let url = tauri::Url::parse(&args.url).map_err(|_| "Invalid interaction URL")?;
                if !text_valid(&args.message, 2000)
                    || args.url.len() > 4096
                    || url.scheme() != "https"
                    || url.host_str().is_none()
                    || !url.username().is_empty()
                    || url.password().is_some()
                {
                    return Err("Interaction requires an HTTPS URL without credentials".into());
                }
                Ok(())
            }
        }
    }
    pub(crate) fn validate_response(&self, response: &Value) -> Result<(), ErrorInput> {
        let form = match self {
            Self::Questions(args) => {
                let answer: UserInputResponse =
                    serde_json::from_value(response.clone()).map_err(ErrorInput::from)?;
                return answer.validate(&args.questions);
            }
            Self::Form(args) => Some(&args.requested_schema),
            Self::Permission(request) => {
                let answer: agents::AgentPermissionResponse =
                    serde_json::from_value(response.clone()).map_err(ErrorInput::from)?;
                return request.validate_response(&answer);
            }
            Self::Url(_) => None,
            Self::DefinitionRevision(_) => {
                return Err("DefinitionRevision requires its fixed Human handler".into());
            }
        };
        let answer: ElicitationResponse =
            serde_json::from_value(response.clone()).map_err(ErrorInput::from)?;
        match (answer.action, form) {
            (ElicitationAction::Accept, Some(schema)) => {
                schema.validate_content(answer.content.as_ref().ok_or("Form content is required")?)
            }
            (ElicitationAction::Accept, None)
            | (ElicitationAction::Decline, _)
            | (ElicitationAction::Cancel, _) => {
                if answer.content.is_some() {
                    Err("This response must not contain form content".into())
                } else {
                    Ok(())
                }
            }
        }
    }
    pub(crate) fn history(&self, response: &Value) -> (String, Option<Value>) {
        if let Self::DefinitionRevision(_) = self {
            let text = match response.get("action").and_then(Value::as_str) {
                Some("accept") => "Human confirmed adoption of the exact Definition proposal.",
                Some("decline") => {
                    "Human declined this proposal; the prior Definition remains current."
                }
                _ => "Ignored without answering; the prior Definition remains current.",
            };
            return (text.into(), None);
        }
        if let Self::Questions(args) = self {
            let answer: UserInputResponse =
                serde_json::from_value(response.clone()).expect("validated answer");
            return if answer.cancelled {
                (
                    "User cancelled the question; no answer or approval was given.".into(),
                    None,
                )
            } else {
                let pairs = args
                    .questions
                    .iter()
                    .map(|q| {
                        (
                            q.question.as_str(),
                            answer.answers[&q.id].answers.join("\n"),
                        )
                    })
                    .collect::<Vec<_>>();
                let body = pairs
                    .iter()
                    .map(|(question, answer)| format!("{question}\n{answer}"))
                    .collect::<Vec<_>>()
                    .join("\n\n");
                let display = pairs
                    .into_iter()
                    .map(|(question, answer)| json!({ "question": question, "answer": answer }))
                    .collect::<Vec<_>>();
                (body, Some(Value::Array(display)))
            };
        }
        if let Self::Permission(request) = self {
            let answer: agents::AgentPermissionResponse =
                serde_json::from_value(response.clone()).expect("validated permission response");
            let decision = match answer {
                agents::AgentPermissionResponse::Selected { option_id } => {
                    let option = request
                        .options
                        .iter()
                        .find(|option| option.option_id == option_id)
                        .expect("validated native option");
                    format!(
                        "Human selected native option: {} ({option_id}).",
                        option.name
                    )
                }
                agents::AgentPermissionResponse::Cancelled => {
                    "Human cancelled this permission interaction.".into()
                }
            };
            return (
                format!(
                    "{decision} Provider execution is unverified.\n{}",
                    request
                        .title()
                        .unwrap_or("Native operation details were not titled")
                ),
                None,
            );
        }
        let answer: ElicitationResponse =
            serde_json::from_value(response.clone()).expect("validated answer");
        let decision = match answer.action {
            ElicitationAction::Accept => "Human accepted",
            ElicitationAction::Decline => "Human declined",
            ElicitationAction::Cancel => "Human cancelled",
        };
        match self {
            Self::Form(args) => {
                let fields = answer
                    .content
                    .as_ref()
                    .and_then(Value::as_object)
                    .map(|values| {
                        values
                            .iter()
                            .map(|(key, value)| {
                                format!(
                                    "{}: {}",
                                    args.requested_schema.properties[key].title,
                                    value
                                        .as_str()
                                        .map(str::to_owned)
                                        .unwrap_or_else(|| value.to_string())
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                (
                    format!(
                        "{decision} the form (discussion only).\n{}\n{fields}",
                        args.message
                    ),
                    None,
                )
            }
            Self::Url(args) => (
                format!(
                    "{decision} the external step; remote completion is unverified.\n{}\n{}",
                    args.message, args.url
                ),
                None,
            ),
            Self::Questions(_) | Self::Permission(_) | Self::DefinitionRevision(_) => {
                unreachable!()
            }
        }
    }
}

#[cfg(test)]
mod enum_mapping_tests;
