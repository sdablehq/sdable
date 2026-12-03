use super::*;
use tauri::Manager;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionAttention {
    pub request_id: String,
    pub project_id: String,
    pub parent_session_id: String,
    pub session_id: String,
    pub turn_id: String,
    pub title: String,
    pub parent_title: String,
    pub session_title: String,
}

impl SessionController {
    pub fn request_permission(
        self: &Arc<Self>,
        app: &tauri::AppHandle,
        session_id: &str,
        turn_id: &str,
        request: agents::AgentPermissionRequest,
        respond: agents::AgentPermissionResponder,
    ) -> Result<agents::AgentPermissionCancellation, ErrorInput> {
        let app = app.clone();
        let id = SessionId::from(session_id.to_owned());
        let project = self
            .read_session(&id)?
            .session(&id)
            .ok_or_else(|| inactive("Permission Session disappeared"))?
            .project_id;
        let session = session_id.to_owned();
        let changed: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            if let Some(state) = app.try_state::<crate::RegistryState>() {
                crate::emit_domain_projection_invalidation(
                    &state,
                    sdable_core::action::ActionDomain::Session,
                    project.clone(),
                    Some(session.clone()),
                );
            }
        });
        self.register_permission(session_id, turn_id, request, respond, changed)
    }

    pub(super) fn register_permission(
        self: &Arc<Self>,
        session_id: &str,
        turn_id: &str,
        request: agents::AgentPermissionRequest,
        respond: agents::AgentPermissionResponder,
        changed: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<agents::AgentPermissionCancellation, ErrorInput> {
        let store = self.read_family(&SessionId::from(session_id.to_owned()))?;
        let session = store
            .session(&SessionId::from(session_id.to_owned()))
            .ok_or_else(|| inactive("Permission Session disappeared"))?;
        let parent_id = session.parent_session_id.as_ref().unwrap_or(&session.id);
        let parent = store
            .session(parent_id)
            .ok_or_else(|| inactive("Permission parent Session disappeared"))?;
        let attention = PermissionAttention {
            request_id: String::new(),
            project_id: session.project_id.as_str().into(),
            parent_session_id: parent.id.as_str().into(),
            session_id: session_id.into(),
            turn_id: turn_id.into(),
            title: request
                .title()
                .unwrap_or("Agent operation requires approval")
                .into(),
            parent_title: parent
                .title
                .clone()
                .unwrap_or_else(|| parent.id.as_str().into()),
            session_title: session
                .title
                .clone()
                .unwrap_or_else(|| session.id.as_str().into()),
        };
        drop(store);
        let request_id = self.register_interaction(
            session_id,
            turn_id,
            InteractionPayload::Permission(request),
            InteractionReply::Permission(respond),
            Some(attention),
            Some(changed),
        )?;
        let weak = Arc::downgrade(self);
        Ok(Box::new(move || {
            if let Some(controller) = weak.upgrade() {
                controller.cancel_interaction(&request_id);
            }
        }))
    }

    pub fn permission_attention(&self) -> Result<Vec<PermissionAttention>, ErrorInput> {
        let active: BTreeSet<_> = self
            .active_turns
            .lock()
            .map_err(|_| inactive("Session turn lock poisoned"))?
            .values()
            .map(|turn| {
                (
                    turn.session_id.as_str().to_owned(),
                    turn.turn_id.as_str().to_owned(),
                )
            })
            .collect();
        let mut result: Vec<_> = self
            .pending_interactions
            .lock()
            .map_err(|_| inactive("Interaction lock poisoned"))?
            .values()
            .filter(|item| {
                item.reply.is_some()
                    && active.contains(&(
                        item.request.session_id.clone(),
                        item.request.turn_id.clone(),
                    ))
            })
            .filter_map(|item| {
                item.attention
                    .clone()
                    .map(|attention| (sequence(&item.request), attention))
            })
            .collect();
        result.sort_by_key(|(sequence, _)| *sequence);
        Ok(result.into_iter().map(|(_, attention)| attention).collect())
    }
}
