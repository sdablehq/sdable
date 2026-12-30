use super::{AcpPrompt, AgentTurnOutput, ErrorInput, agents};
use std::sync::{Arc, Mutex};

pub(crate) struct TurnMaterial {
    pub basis: String,
    pub build: Box<dyn FnOnce() -> Result<Box<dyn AcpPrompt>, ErrorInput> + Send>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct MaterialReceipt(Arc<Mutex<Option<String>>>);

pub(super) struct PreparedMaterial {
    basis: String,
    pub prompt: Box<dyn AcpPrompt>,
}

impl MaterialReceipt {
    pub(super) fn prepare(
        &self,
        material: Option<TurnMaterial>,
    ) -> Result<Option<PreparedMaterial>, ErrorInput> {
        let Some(material) = material else {
            return Ok(None);
        };
        if self
            .0
            .lock()
            .map_err(|_| "Turn material receipt lock poisoned")?
            .as_ref()
            == Some(&material.basis)
        {
            return Ok(None);
        }
        Ok(Some(PreparedMaterial {
            basis: material.basis,
            prompt: (material.build)()?,
        }))
    }

    pub(super) fn settle(
        &self,
        session: &str,
        prepared: Option<PreparedMaterial>,
        result: &Result<AgentTurnOutput, agents::AgentTurnFailure>,
    ) {
        if let (Some(prepared), Ok(output)) = (prepared, result)
            && !output.interrupted
            && output.provider_session_id.as_deref() == Some(session)
            && let Ok(mut receipt) = self.0.lock()
        {
            *receipt = Some(prepared.basis);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn material() -> Option<TurnMaterial> {
        Some(TurnMaterial {
            basis: "revision".into(),
            build: Box::new(|| Ok(Box::new(String::from("full")))),
        })
    }

    #[test]
    fn interrupted_unknown_and_stale_outcomes_cannot_acknowledge_material() {
        let receipt = MaterialReceipt::default();
        let mut result = AgentTurnOutput {
            stopped_before_dispatch: false,
            provider_session_id: Some("session".into()),
            provider_duration_ms: None,
            native_tool_bindings: vec![],
            tool_invocation_bindings: vec![],
            provider_turn_id: None,
            provider_turns: vec![],
            interrupted: true,
            assistant_message: String::new(),
            parts: vec![],
        };
        let prepare = || Some(receipt.prepare(material()).unwrap().unwrap());
        receipt.settle("session", prepare(), &Ok(result.clone()));
        receipt.settle(
            "session",
            prepare(),
            &Err(agents::AgentTurnFailure::unknown("lost")),
        );
        receipt.settle("session", prepare(), &Err("failed".into()));
        result.interrupted = false;
        receipt.settle("other", prepare(), &Ok(result.clone()));
        let restored = MaterialReceipt::default();
        receipt.clone().settle("session", prepare(), &Ok(result));
        assert!(receipt.prepare(material()).unwrap().is_none());
        assert!(restored.prepare(material()).unwrap().is_some());
    }
}
