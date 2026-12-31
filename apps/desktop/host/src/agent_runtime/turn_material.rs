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
