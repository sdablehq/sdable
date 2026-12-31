use super::*;
use agents::intents::IntentSelection;

impl SessionController {
    /// Run a disposable provider session without a Core chat, project directory,
    /// tool surface, delegated workers or an interactive permission route.
    pub(crate) fn observe_once(
        &self,
        selection: &IntentSelection,
        prompt: impl AcpPrompt,
        cancel: mpsc::Receiver<()>,
        deliver: impl FnOnce(Result<String, ErrorInput>),
    ) -> Result<(), ErrorInput> {
        let cwd = tempfile::Builder::new()
            .prefix("sdable-observe-")
            .tempdir()
            .map_err(ErrorInput::from)?;
        let id = format!("observe-{}", uuid::Uuid::new_v4());
        let request = AgentTurnRequest {
            cwd: cwd.path(),
            prompt,
            provider_title: None,
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: None,
            elicitation_handler: None,
            writable_roots: &[],
            model: Some(&selection.model),
            reasoning_effort: selection.reasoning_effort.as_deref(),
            service_tier: selection.service_tier.as_deref(),
            images: &[],
            image_offsets: &[],
            cancel,
            dynamic_tools: &[],
        };
        let output = self.runtime.run_turn_bound(
            &id,
            &selection.agent,
            request,
            None,
            |_, _| Ok(()),
            || Ok(()),
            |_, _| {},
        );
        // A completed turn and its transport have different lifetimes. A slow
        // shutdown must never cause another paid turn for an accepted answer.
        deliver(output.map_err(|e| e.error).and_then(observation_text));
        let closing = self.close_session_runtimes(
            &[id],
            None,
            Instant::now() + Duration::from_secs(30),
            None,
        )?;
        if !closing.remaining.is_empty() {
            return Err("Observe provider did not close".into());
        }
        Ok(())
    }
}

fn observation_text(output: AgentTurnOutput) -> Result<String, ErrorInput> {
    if output.interrupted
        || output.assistant_message.len() > 1024 * 1024
        || !output.native_tool_bindings.is_empty()
        || !output.tool_invocation_bindings.is_empty()
    {
        return Err("Observe needs an uninterrupted text-only response".into());
    }
    Ok(output.assistant_message)
}
