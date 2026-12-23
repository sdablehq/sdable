use super::npm_directory::{ConnectorDirectoryEntry, DirectoryIdentity, DirectorySnapshot};
use super::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConnectorUpdateBasis {
    pub node_digest: String,
    pub selected_client: Option<ConnectorClientIdentity>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConnectorUpdateCandidate {
    pub definition: ConnectorDirectoryEntry,
    pub directory: DirectoryIdentity,
    pub basis: ConnectorUpdateBasis,
    pub confirmation_token: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConnectorUpdateState {
    pub adapter: String,
    pub state: String,
    pub checked_at: Option<u64>,
    pub candidate: Option<ConnectorUpdateCandidate>,
    pub detail: Option<String>,
    pub diagnostic: Option<crate::response::AppResponse>,
}

impl ConnectorUpdateState {
    fn unchecked(adapter: &str) -> Self {
        Self {
            adapter: adapter.into(),
            state: "unchecked".into(),
            checked_at: None,
            candidate: None,
            detail: Some("Node runtime has not been prepared".into()),
            diagnostic: None,
        }
    }
}

#[derive(Default)]
pub(crate) struct ConnectorUpdateOwner {
    states: BTreeMap<String, ConnectorUpdateState>,
    basis: BTreeMap<String, ConnectorUpdateBasis>,
    checking_revision: Option<u64>,
    cancelled_installs: std::collections::BTreeSet<String>,
}

impl ConnectorUpdateOwner {
    pub fn snapshot(&self) -> Vec<ConnectorUpdateState> {
        ["codex", "claude"]
            .into_iter()
            .map(|adapter| {
                self.states
                    .get(adapter)
                    .cloned()
                    .unwrap_or_else(|| ConnectorUpdateState::unchecked(adapter))
            })
            .collect()
    }
    pub fn needs_check(&self, interval: u64, now: u64) -> bool {
        self.snapshot().iter().any(|state| {
            state
                .checked_at
                .is_none_or(|time| now.saturating_sub(time) >= interval)
        })
    }
    pub fn begin(&mut self, revision: u64, bases: BTreeMap<String, ConnectorUpdateBasis>) -> bool {
        if self.checking_revision == Some(revision) {
            return false;
        }
        self.checking_revision = Some(revision);
        self.basis = bases;
        for adapter in ["codex", "claude"] {
            let state = self
                .states
                .entry(adapter.into())
                .or_insert_with(|| ConnectorUpdateState::unchecked(adapter));
            if matches!(state.state.as_str(), "installing" | "verifying") {
                continue;
            }
            state.state = "checking".into();
            state.candidate = None;
            state.detail = None;
            state.diagnostic = None;
        }
        true
    }
    pub fn bases_match(&self, bases: &BTreeMap<String, ConnectorUpdateBasis>) -> bool {
        &self.basis == bases
    }
    pub fn failed(&mut self, error: ErrorInput, now: u64) {
        self.checking_revision = None;
        let failure = crate::response::transport_error(
            sdable_core::error::ErrorScope::named("connectorCatalogRead"),
            error,
        );
        for adapter in ["codex", "claude"] {
            if self
                .states
                .get(adapter)
                .is_some_and(|state| matches!(state.state.as_str(), "installing" | "verifying"))
            {
                continue;
            }
            self.states.insert(
                adapter.into(),
                ConnectorUpdateState {
                    adapter: adapter.into(),
                    state: "failed".into(),
                    checked_at: Some(now),
                    candidate: None,
                    detail: Some(failure.to_string()),
                    diagnostic: Some(crate::response::AppResponse::failure(
                        sdable_core::session_context::OutputLocale::EnUs,
                        failure.clone(),
                    )),
                },
            );
        }
    }
    pub fn set_bases(&mut self, revision: u64, bases: BTreeMap<String, ConnectorUpdateBasis>) {
        if self.checking_revision == Some(revision) {
            self.basis = bases;
        }
    }
    pub fn unavailable(&mut self, detail: &str) {
        self.checking_revision = None;
        self.basis.clear();
        for adapter in ["codex", "claude"] {
            if self
                .states
                .get(adapter)
                .is_some_and(|state| matches!(state.state.as_str(), "installing" | "verifying"))
            {
                continue;
            }
            let mut state = ConnectorUpdateState::unchecked(adapter);
            state.detail = Some(detail.into());
            self.states.insert(adapter.into(), state);
        }
    }
    pub fn finish(
        &mut self,
        revision: u64,
        current_revision: u64,
        root: &Path,
        directory: Result<DirectorySnapshot, ErrorInput>,
        now: u64,
    ) -> bool {
        if revision != current_revision || self.checking_revision != Some(revision) {
            return false;
        }
        self.checking_revision = None;
        let directory = directory.map_err(|error| {
            sdable_core::error::ErrorScope::named("connectorCatalogRead").capture(error)
        });
        for adapter in ["codex", "claude"] {
            if self
                .states
                .get(adapter)
                .is_some_and(|state| matches!(state.state.as_str(), "installing" | "verifying"))
            {
                continue;
            }
            let result = match &directory {
                Ok(directory) => self
                    .basis
                    .get(adapter)
                    .cloned()
                    .ok_or_else(|| "Connector check basis is missing".into())
                    .and_then(|basis| candidate_from_directory(root, adapter, directory, basis)),
                Err(error) => {
                    let failure = crate::response::transport_error(
                        sdable_core::error::ErrorScope::named("connectorCatalogRead"),
                        error.clone(),
                    );
                    let state = self
                        .states
                        .get_mut(adapter)
                        .expect("begin created the Agent state");
                    state.state = "failed".into();
                    state.checked_at = Some(now);
                    state.candidate = None;
                    state.detail = Some(failure.to_string());
                    state.diagnostic = Some(crate::response::AppResponse::failure(
                        sdable_core::session_context::OutputLocale::EnUs,
                        failure,
                    ));
                    continue;
                }
            };
            let state = self
                .states
                .get_mut(adapter)
                .expect("begin created the Agent state");
            state.checked_at = Some(now);
            match result {
                Ok(candidate) => {
                    state.state = "checked".into();
                    state.candidate = candidate;
                    state.detail = None;
                    state.diagnostic = None;
                }
                Err(error) => {
                    let failure = crate::response::transport_error(
                        sdable_core::error::ErrorScope::named("connectorCatalogRead"),
                        error,
                    );
                    state.state = "failed".into();
                    state.candidate = None;
                    state.detail = Some(failure.to_string());
                    state.diagnostic = Some(crate::response::AppResponse::failure(
                        sdable_core::session_context::OutputLocale::EnUs,
                        failure,
                    ));
                }
            }
        }
        true
    }
    pub fn begin_install(
        &mut self,
        adapter: &str,
        token: &str,
    ) -> Result<ConnectorUpdateCandidate, ErrorInput> {
        let candidate = self.confirmed(adapter, token)?;
        self.cancelled_installs.remove(adapter);
        let state = self
            .states
            .get_mut(adapter)
            .ok_or("Connector result is missing")?;
        state.state = "installing".into();
        state.detail = Some("Downloading and verifying the displayed target".into());
        Ok(candidate)
    }
    pub fn cancel_install(&mut self, adapter: &str) -> bool {
        let Some(state) = self.states.get(adapter) else {
            return false;
        };
        if state.state != "installing" {
            return false;
        }
        self.cancelled_installs.insert(adapter.to_owned());
        true
    }
    pub fn install_cancelled(&self, adapter: &str) -> bool {
        self.cancelled_installs.contains(adapter)
    }
    pub fn finish_cancelled(&mut self, adapter: &str, detail: impl Into<String>) {
        self.cancelled_installs.remove(adapter);
        let Some(state) = self.states.get_mut(adapter) else {
            return;
        };
        state.candidate = None;
        state.state = "unchecked".into();
        state.checked_at = None;
        state.detail = Some(detail.into());
        state.diagnostic = None;
    }
    pub fn finish_install(&mut self, adapter: &str, result: Result<(), ErrorInput>) {
        self.cancelled_installs.remove(adapter);
        let Some(state) = self.states.get_mut(adapter) else {
            return;
        };
        state.candidate = None;
        match result {
            Ok(()) => {
                state.state = "unchecked".into();
                state.checked_at = None;
                state.detail = None;
                state.diagnostic = None;
            }
            Err(error) => {
                let failure = crate::response::transport_error(
                    sdable_core::error::ErrorScope::named("install_agent_connector"),
                    error,
                );
                state.state = "failed".into();
                state.detail = Some(failure.to_string());
                state.diagnostic = Some(crate::response::AppResponse::failure(
                    sdable_core::session_context::OutputLocale::EnUs,
                    failure,
                ));
            }
        }
    }
    pub fn waiting_for_release(&mut self, adapter: &str, detail: impl Into<String>) {
        if let Some(state) = self.states.get_mut(adapter)
            && state.state == "installing"
        {
            state.detail = Some(detail.into());
        }
    }

    pub fn begin_verification(&mut self, adapter: &str, detail: impl Into<String>) {
        let state = self
            .states
            .entry(adapter.into())
            .or_insert_with(|| ConnectorUpdateState::unchecked(adapter));
        state.state = "verifying".into();
        state.candidate = None;
        state.checked_at = None;
        state.detail = Some(detail.into());
        state.diagnostic = None;
    }

    pub fn finish_verification(&mut self, adapter: &str, result: Result<(), ErrorInput>) {
        let Some(state) = self.states.get_mut(adapter) else {
            return;
        };
        if state.state != "verifying" {
            return;
        }
        match result {
            Ok(()) => {
                state.state = "unchecked".into();
                state.checked_at = None;
                state.detail = None;
                state.diagnostic = None;
            }
            Err(error) => {
                let failure = crate::response::transport_error(
                    sdable_core::error::ErrorScope::named("prepare_agent_target"),
                    error,
                );
                state.state = "failed".into();
                state.candidate = None;
                state.detail = Some(failure.to_string());
                state.diagnostic = Some(crate::response::AppResponse::failure(
                    sdable_core::session_context::OutputLocale::EnUs,
                    failure,
                ));
            }
        }
    }

    pub fn confirmed(
        &self,
        adapter: &str,
        token: &str,
    ) -> Result<ConnectorUpdateCandidate, ErrorInput> {
        self.states
            .get(adapter)
            .filter(|state| state.state == "checked")
            .and_then(|state| state.candidate.as_ref())
            .filter(|candidate| candidate.confirmation_token == token)
            .cloned()
            .ok_or_else(|| "The displayed Connector target is stale; check updates again".into())
    }
}

pub(super) fn candidate_from_directory(
    root: &Path,
    adapter: &str,
    directory: &DirectorySnapshot,
    basis: ConnectorUpdateBasis,
) -> Result<Option<ConnectorUpdateCandidate>, ErrorInput> {
    let Some(definition) = directory.entry(adapter)? else {
        return Ok(None);
    };
    if matches!(
        status(root, adapter).state.as_str(),
        "ready" | "updateAvailable"
    ) && let Some(installed) = read_artifact_record(&root.join(adapter))
        && installed.package == definition.package
        && let (Ok(offered), Ok(current)) = (
            semver::Version::parse(&definition.version),
            semver::Version::parse(&installed.version),
        )
        && !offered.cmp_precedence(&current).is_gt()
    {
        return Ok(None);
    }
    let confirmation_token = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(&definition, &basis)).map_err(ErrorInput::source)?)
    );
    Ok(Some(ConnectorUpdateCandidate {
        definition,
        directory: directory.identity.clone(),
        basis,
        confirmation_token,
    }))
}

pub(crate) fn confirm_entry(
    candidate: &ConnectorUpdateCandidate,
    current: &DirectorySnapshot,
    basis: &ConnectorUpdateBasis,
) -> Result<(), ErrorInput> {
    if &candidate.basis != basis
        || current.entry(&candidate.definition.adapter)?.as_ref() != Some(&candidate.definition)
    {
        return Err(
            "The selected Connector entry or execution basis changed; check updates again".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;
