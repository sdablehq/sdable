use super::{ProviderObservationChange, ProviderRetryObservation};
use crate::agents::{AgentTurnSnapshot, InternalRetry};
use sdable_core::error::ErrorInput;
use sdable_core::session::{SessionMessagePart, SessionMessagePartKind};
use serde::Deserialize;
use serde_json::Value;
use std::fmt;

const CODEX_RETRY_SINCE: &str = "1.12.0-sdable.6";
const CLAUDE_RETRY_SINCE: &str = "0.79.0";

#[cfg(test)]
pub(super) fn codex(
    version: Option<&str>,
    session_id: &str,
) -> Option<Box<dyn ProviderRetryObservation>> {
    codex_typed_failure_release(version)
        .then(|| codex_observation(session_id, codex_marker_release(version)))
}

pub(super) fn codex_observation(
    session_id: &str,
    retry_waits: bool,
) -> Box<dyn ProviderRetryObservation> {
    Box::new(CodexRetryObservation {
        session_id: session_id.to_owned(),
        retry_waits,
    })
}

#[cfg(test)]
pub(super) fn claude(
    version: Option<&str>,
    session_id: &str,
) -> Option<Box<dyn ProviderRetryObservation>> {
    claude_retry_release(version).then(|| claude_observation(session_id))
}

pub(super) fn claude_retry_release(version: Option<&str>) -> bool {
    at_least(version, CLAUDE_RETRY_SINCE)
}

pub(super) fn claude_observation(session_id: &str) -> Box<dyn ProviderRetryObservation> {
    Box::new(ClaudeRetryObservation {
        session_id: session_id.to_owned(),
    })
}

pub(super) fn terminal_failure(result: &Value) -> Option<ErrorInput> {
    let failure = parse_air_failure(
        result
            .get("_meta")?
            .get("jetbrains")?
            .get("air")?
            .get("sessionFailure")?,
    )?;
    if failure.severity.as_deref() != Some("error") {
        return None;
    }
    let message = failure_reason(&failure).unwrap_or_else(|| {
        failure
            .details
            .as_deref()
            .map(str::trim)
            .filter(|details| !details.is_empty())
            .unwrap_or("Agent reported a terminal failure")
            .to_owned()
    });
    Some(ErrorInput::source(TerminalFailure {
        message,
        context: failure_context(&failure),
    }))
}

fn at_least(version: Option<&str>, required: &str) -> bool {
    let Some(required) = semver::Version::parse(required).ok() else {
        return false;
    };
    version
        .and_then(|version| semver::Version::parse(version.trim_start_matches('v')).ok())
        .is_some_and(|version| version >= required)
}

pub(super) fn codex_marker_release(version: Option<&str>) -> bool {
    let Some(version) =
        version.and_then(|version| semver::Version::parse(version.trim_start_matches('v')).ok())
    else {
        return false;
    };
    let Ok(required) = semver::Version::parse(CODEX_RETRY_SINCE) else {
        return false;
    };
    version >= required && version.pre.as_str().starts_with("sdable.")
}

pub(super) fn codex_typed_failure_release(version: Option<&str>) -> bool {
    version
        .and_then(|version| semver::Version::parse(version.trim_start_matches('v')).ok())
        .is_some_and(|version| (version.major, version.minor, version.patch) >= (1, 12, 0))
}

fn session_update<'a>(notification: &'a Value, session_id: &str) -> Option<&'a Value> {
    if notification.get("method").and_then(Value::as_str) != Some("session/update")
        || notification
            .pointer("/params/sessionId")
            .and_then(Value::as_str)
            != Some(session_id)
    {
        return None;
    }
    notification.pointer("/params/update")
}

fn progress_ended_wait(update: &Value) -> bool {
    matches!(
        update.get("sessionUpdate").and_then(Value::as_str),
        Some(
            "agent_message_chunk"
                | "agent_thought_chunk"
                | "tool_call"
                | "tool_call_update"
                | "plan"
        )
    )
}

struct CodexRetryObservation {
    session_id: String,
    retry_waits: bool,
}

impl ProviderRetryObservation for CodexRetryObservation {
    fn apply(
        &mut self,
        snapshot: &mut AgentTurnSnapshot,
        notification: &Value,
    ) -> ProviderObservationChange {
        let Some(update) = session_update(notification, &self.session_id) else {
            return ProviderObservationChange::Unchanged;
        };
        match update.get("sessionUpdate").and_then(Value::as_str) {
            Some("session_info_update") => {
                let Some(failure) = update
                    .get("_meta")
                    .and_then(|meta| meta.get("jetbrains"))
                    .and_then(|air| air.get("air"))
                    .and_then(|air| air.get("sessionFailure"))
                    .and_then(parse_air_failure)
                else {
                    return ProviderObservationChange::Unchanged;
                };
                if failure.severity.as_deref() != Some("warning") {
                    return ProviderObservationChange::Unchanged;
                }
                if failure.retrying == Some(true) && self.retry_waits {
                    let Some(next) = air_retry(&failure) else {
                        return ProviderObservationChange::Unchanged;
                    };
                    return change_control(replace(&mut snapshot.internal_retry, Some(next)));
                }
                change_visible(append_notice(snapshot, &failure))
            }
            _ if progress_ended_wait(update) => {
                change_control(replace(&mut snapshot.internal_retry, None))
            }
            _ => ProviderObservationChange::Unchanged,
        }
    }
}

struct ClaudeRetryObservation {
    session_id: String,
}

impl ProviderRetryObservation for ClaudeRetryObservation {
    fn apply(
        &mut self,
        snapshot: &mut AgentTurnSnapshot,
        notification: &Value,
    ) -> ProviderObservationChange {
        if let Some(next) = claude_api_retry(notification, &self.session_id) {
            return change_control(replace(&mut snapshot.internal_retry, Some(next)));
        }
        let Some(update) = session_update(notification, &self.session_id) else {
            return ProviderObservationChange::Unchanged;
        };
        if progress_ended_wait(update) {
            return change_control(replace(&mut snapshot.internal_retry, None));
        }
        if update.get("sessionUpdate").and_then(Value::as_str) == Some("session_info_update")
            && let Some(failure) = update
                .get("_meta")
                .and_then(|meta| meta.get("jetbrains"))
                .and_then(|air| air.get("air"))
                .and_then(|air| air.get("sessionFailure"))
                .and_then(parse_air_failure)
            && failure.severity.as_deref() == Some("warning")
            && failure.category.as_deref() == Some("advisory")
        {
            return change_visible(append_notice(snapshot, &failure));
        }
        ProviderObservationChange::Unchanged
    }
}

fn replace(retry: &mut Option<InternalRetry>, next: Option<InternalRetry>) -> bool {
    if *retry == next {
        return false;
    }
    *retry = next;
    true
}

fn change_control(changed: bool) -> ProviderObservationChange {
    if changed {
        ProviderObservationChange::Control
    } else {
        ProviderObservationChange::Unchanged
    }
}

fn change_visible(changed: bool) -> ProviderObservationChange {
    if changed {
        ProviderObservationChange::Visible
    } else {
        ProviderObservationChange::Unchanged
    }
}

fn append_notice(snapshot: &mut AgentTurnSnapshot, failure: &AirSessionFailure) -> bool {
    let Some(text) = failure_reason(failure) else {
        return false;
    };
    let id = format!(
        "acp:notice:{}",
        failure
            .id
            .as_deref()
            .filter(|id| !id.is_empty())
            .unwrap_or("anonymous")
    );
    if let Some(part) = snapshot.parts.iter_mut().find(|part| part.id == id) {
        if part.text == text {
            return false;
        }
        part.text = text;
        return true;
    }
    snapshot.parts.push(SessionMessagePart {
        provider_turn_id: None,
        provider_item_id: None,
        activity_kind: None,
        message_phase: None,
        id,
        kind: SessionMessagePartKind::Text,
        text,
        content: None,
        tool_name: None,
        tool_data: None,
        arguments: None,
        arguments_truncated: false,
        result: None,
        result_truncated: false,
        action_execution_id: None,
        status: Default::default(),
    });
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AirSessionFailure {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    severity: Option<String>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    details: Option<String>,
    #[serde(default)]
    retrying: Option<bool>,
}
fn parse_air_failure(value: &Value) -> Option<AirSessionFailure> {
    serde_json::from_value(value.clone()).ok()
}

fn failure_reason(failure: &AirSessionFailure) -> Option<String> {
    let title = failure.title.trim();
    if title.is_empty() {
        return None;
    }
    let details = failure
        .details
        .as_deref()
        .map(str::trim)
        .filter(|details| !details.is_empty());
    Some(match details {
        Some(details) => format!("{title} — {details}"),
        None => title.to_owned(),
    })
}

fn air_retry(failure: &AirSessionFailure) -> Option<InternalRetry> {
    Some(InternalRetry {
        reason: failure_reason(failure)?,
        attempt: None,
        max_attempts: None,
        next_retry_at: None,
    })
}

fn failure_context(failure: &AirSessionFailure) -> Option<FailureContext> {
    let mut facts = Vec::new();
    if let Some(category) = failure
        .category
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        facts.push(format!("category={category}"));
    }
    if let Some(id) = failure.id.as_deref().filter(|value| !value.is_empty()) {
        facts.push(format!("id={id}"));
    }
    (!facts.is_empty()).then(|| FailureContext(facts.join("; ")))
}

fn claude_api_retry(notification: &Value, session_id: &str) -> Option<InternalRetry> {
    if notification.get("method").and_then(Value::as_str) != Some("_claude/sdkMessage")
        || notification
            .pointer("/params/sessionId")
            .and_then(Value::as_str)
            != Some(session_id)
    {
        return None;
    }
    let message = notification.pointer("/params/message")?;
    if message.get("type").and_then(Value::as_str) != Some("system")
        || message.get("subtype").and_then(Value::as_str) != Some("api_retry")
    {
        return None;
    }
    let status = message.get("error_status").and_then(Value::as_u64);
    if status == Some(401) {
        return None;
    }
    let reason = message
        .get("error")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|reason| !reason.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            message
                .pointer("/no_response/waited_ms")
                .and_then(Value::as_u64)
                .map(|waited| format!("Claude sent no response after {waited} ms; retrying"))
        })
        .or_else(|| status.map(|status| format!("Claude API retrying (HTTP {status})")))
        .unwrap_or_else(|| "Claude API request failed; retrying".to_owned());
    Some(InternalRetry {
        reason,
        attempt: message.get("attempt").and_then(Value::as_u64),
        max_attempts: message.get("max_retries").and_then(Value::as_u64),
        next_retry_at: None,
    })
}

#[derive(Debug)]
struct TerminalFailure {
    message: String,
    context: Option<FailureContext>,
}

impl fmt::Display for TerminalFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for TerminalFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.context
            .as_ref()
            .map(|context| context as &(dyn std::error::Error + 'static))
    }
}

#[derive(Debug)]
struct FailureContext(String);

impl fmt::Display for FailureContext {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for FailureContext {}

#[cfg(test)]
mod tests;
