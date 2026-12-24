use super::*;
use tauri::Manager;

pub(super) async fn read_session(
    app: &tauri::AppHandle,
    session: &sdable_core::session::SessionId,
) -> Result<sdable_core::session::SessionStore, ErrorInput> {
    let app = app.clone();
    let session = session.clone();
    crate::control_plane::blocking::run("Agent session read", move || {
        app.state::<RegistryState>().sessions.read_session(&session)
    })
    .await
}

pub(super) async fn review_image_resources(
    app: &tauri::AppHandle,
    project: &ProjectId,
) -> Result<std::path::PathBuf, ErrorInput> {
    let app = app.clone();
    let project = project.clone();
    crate::control_plane::blocking::run("Agent review image resources", move || {
        Ok(app
            .state::<RegistryState>()
            .change
            .image_resources(&project)?)
    })
    .await
}

pub(super) async fn review_admission_basis(
    app: &tauri::AppHandle,
    change: &sdable_core::authority::ChangeRecord,
) -> Result<super::super::command_support::ReviewAdmissionBasis, ErrorInput> {
    let app = app.clone();
    let change = change.clone();
    crate::control_plane::blocking::run("Reviewer admission basis", move || {
        let state = app.state::<RegistryState>();
        super::super::capture_evidence::basis_for_change(&state, &change)
            .map(super::super::command_support::ReviewAdmissionBasis::new)
    })
    .await
}

pub(super) fn publish_live_session(
    app: &tauri::AppHandle,
    sessions: &crate::agent_runtime::SessionController,
    session: &sdable_core::session::AgentSession,
    stream_session_id: &str,
) {
    let result = (|| {
        let page = sessions.history_page(session.id.as_str(), None, 1)?;
        let event_count = sessions.history_message_count(session.id.as_str())?;
        app.emit(
            "sdable-agent-session-established",
            AgentSessionEstablishedPayload {
                stream_session_id: stream_session_id.to_owned(),
                session: session.clone(),
                page,
                event_count,
            },
        )
        .map_err(ErrorInput::source)
    })();
    if let Err(error) = result {
        crate::control_plane::task_supervisor::report(
            app,
            sdable_core::error::ErrorScope::named("agentTurnPresentation").capture(error),
        );
    }
}

pub(super) fn schedule_presentation(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
) {
    use crate::control_plane::task_supervisor::{TaskLifetime, report_retained, supervisor};
    let work_app = app.clone();
    let session = session.clone();
    let scope = sdable_core::error::ErrorScope::named("agentTurnExecution");
    let result = supervisor(app).and_then(|owner| {
        owner.submit_reported("agentTurnPresentation", TaskLifetime::Work, async move {
            crate::control_plane::blocking::run("Agent turn presentation", move || {
                let state = work_app.state::<RegistryState>();
                super::super::session_message_queue::publish_queue_state(&state, &session);
                Ok(())
            })
            .await
            .map_err(|error| scope.capture(error))
        })
    });
    if let Err(error) = result {
        let _ = report_retained(app, error);
    }
}

pub(super) async fn observe_interaction_delivery(
    app: &tauri::AppHandle,
    session: &sdable_core::session::SessionId,
    turn: &sdable_core::session::TurnId,
    input: &serde_json::Value,
) -> Result<Option<ErrorInput>, ErrorInput> {
    let app = app.clone();
    let session = session.clone();
    let turn = turn.clone();
    let input = input.clone();
    crate::control_plane::blocking::run("Agent interaction observation", move || {
        Ok(app
            .state::<RegistryState>()
            .sessions
            .observe_interaction_delivery(&session, &turn, &input)
            .err())
    })
    .await
}

/// The reviewer has no context tools or Profile. Only material bound to this
/// frozen set of requirements is eligible for the review prompt.
pub(super) async fn review_originals(
    app: &tauri::AppHandle,
    input: &sdable_core::evidence::review::ReviewInput,
) -> Result<Option<serde_json::Value>, ErrorInput> {
    let app = app.clone();
    let project = input.project_id.clone();
    let change = input.change_id.clone();
    let requirements = input.requirements.clone();
    let frozen = input.frozen_definition_revision;
    crate::control_plane::blocking::run("Read review originals",move||{
        let state=app.state::<RegistryState>();
        state.change.authority.read_owned(&project,|repo|{
            let current=repo.change(&project,&change)?;
            let legacy_scope=current.legacy_scope.as_ref();
            if legacy_scope.is_none() && current.references().is_empty() {return Ok(None)}
            current.verify_references()?;
            current.verify_legacy_scope()?;
            if current.requirements!=requirements || current.frozen_definition.as_ref().map(|f|f.revision)!=frozen {
                return Err("Definition has changed since review admission".into());
            }
            let mut left:usize=64*1024;
            let mut originals=vec![];
            for item in current.originals() {
                let value=repo.change_original(&project,&change,&item.version)?;
                if value["manifest"].as_str()!=Some(item.manifest.as_str()){
                    return Err("The original differs from the admitted material".into());
                }
                let text=value.to_string();
                let content=&text[..text.floor_char_boundary(left.min(text.len()))];
                left-=content.len();
                originals.push(serde_json::json!({"version":item.version,"manifest":item.manifest,
                    "entry":value["entry"],"publication":content,"incomplete":content.len()!=text.len()}));
            }
            let revision=legacy_scope.and_then(|d|d.revision.as_ref()).map(|revision|{
                use sdable_core::authority::legacy_scope::SpecRevision;
                let text=match revision{
                    SpecRevision::Proposed{text} | SpecRevision::Markdown{text,..}=>text
                };
                serde_json::json!({"proposed":text.chars().take(8192).collect::<String>(),"incomplete":text.chars().count()>8192})
            });
            let links:Vec<_>=requirements.iter()
                .map(|r|serde_json::json!({"requirement":r.id,"originals":current.original_versions(r)})).collect();
            Ok(Some(serde_json::json!({"links":links,"originals":originals,"revision":revision,
                "plan":legacy_scope.map(|d|d.plan.chars().take(8192).collect::<String>()),
                "planIncomplete":legacy_scope.is_some_and(|d|d.plan.chars().count()>8192)})))
        })
    }).await
}
