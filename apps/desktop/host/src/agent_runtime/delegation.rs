use super::{
    AcpLaunchConfig, SessionController, provider_capabilities::adapter_provider,
    provider_definition,
};
use sdable_core::error::ErrorInput;
use std::path::{Path, PathBuf};

pub(crate) fn require_managed_delegation(adapter: &str) -> Result<(), ErrorInput> {
    let supported = adapter_provider(adapter)
        .is_some_and(|id| provider_definition(id).local.managed_delegation_supported());
    if supported {
        Ok(())
    } else {
        Err(crate::agents::tool_rejection(
            "This Agent runtime cannot enforce managed subagent isolation",
        ))
    }
}

pub(crate) async fn validate_managed_delegation_runtime(
    adapter: &str,
    executable: &Path,
) -> Result<(), ErrorInput> {
    require_managed_delegation(adapter)?;
    provider_definition(adapter_provider(adapter).expect("declared provider"))
        .local
        .validate_managed_delegation_runtime(executable)
        .await
}

pub(super) struct InitializedDelegation {
    executable: PathBuf,
    pub(super) error: Option<ErrorInput>,
}

impl InitializedDelegation {
    #[expect(
        clippy::disallowed_methods,
        reason = "The blocking Agent initialization worker owns the once-per-Agent isolation probe."
    )]
    pub(super) fn probe(config: &AcpLaunchConfig) -> Option<Self> {
        let provider = config.provider_definition().local;
        if !provider.managed_delegation_supported() {
            return None;
        }
        Some(Self {
            executable: config.profile_executable.clone(),
            error: tauri::async_runtime::block_on(validate_managed_delegation_runtime(
                &config.adapter_id,
                &config.profile_executable,
            ))
            .err(),
        })
    }

    pub(super) fn require(&self, executable: &Path) -> Result<(), ErrorInput> {
        if self.executable != executable {
            return Err(crate::agents::tool_rejection(
                "The Agent executable changed. Restart Sdable before using managed delegation.",
            ));
        }
        match &self.error {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }
}

impl SessionController {
    pub(crate) fn require_initialized_delegation(
        &self,
        adapter: &str,
        executable: &Path,
    ) -> Result<(), ErrorInput> {
        require_managed_delegation(adapter)?;
        let profile = self
            .runtime
            .owners
            .initialized_agent_capabilities(adapter)?
            .ok_or_else(|| {
                crate::agents::tool_rejection(
                    "Initialize this Agent before using managed delegation",
                )
            })?;
        profile.require_delegation(executable)
    }
}

#[cfg(all(test, unix))]
mod connection_tests;
#[cfg(test)]
mod tests;
