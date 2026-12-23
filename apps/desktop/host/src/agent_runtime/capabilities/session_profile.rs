use crate::agents;
use sdable_core::{
    error::{ErrorInput, ErrorScope},
    session::{AgentSession, AgentTrigger, TurnId},
};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub(crate) const SESSION_ROLE_CONTRACT_REVISION: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RoleIdentity {
    Root,
    Delegated,
    Reviewer,
}

impl RoleIdentity {
    fn as_str(self) -> &'static str {
        match self {
            Self::Root => "root",
            Self::Delegated => "delegated",
            Self::Reviewer => "reviewer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RoleGrant {
    StandardTools,
    SubmitReady,
    QueryReady,
    ManageSubagents,
    MessageParent,
    SubmitEvidenceReview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContextSource {
    Session,
    EvidenceReview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResidualApproval {
    Human,
    Deny,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ApprovalPolicy {
    pub residual: ResidualApproval,
}

impl ApprovalPolicy {
    const ASK_HUMAN: Self = Self {
        residual: ResidualApproval::Human,
    };
    const DENY_RESIDUAL: Self = Self {
        residual: ResidualApproval::Deny,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NetworkAccess {
    ProviderNative,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExecutionBoundary {
    pub cwd: PathBuf,
    pub writable_roots: Vec<PathBuf>,
    pub network: NetworkAccess,
}

#[derive(Debug, Clone)]
pub(crate) struct SessionRoleContract {
    pub identity: RoleIdentity,
    pub revision: u32,
    pub context: ContextSource,
    pub instructions: &'static str,
    pub approval: ApprovalPolicy,
    pub managed_delegation: bool,
    grants: &'static [RoleGrant],
}

use RoleGrant::*;

const ROOT: SessionRoleContract = SessionRoleContract {
    identity: RoleIdentity::Root,
    revision: SESSION_ROLE_CONTRACT_REVISION,
    context: ContextSource::Session,
    instructions: "Follow the current request within the supplied Session scope. Coordinate delegated results when you use delegation.",
    approval: ApprovalPolicy::ASK_HUMAN,
    managed_delegation: false,
    grants: &[StandardTools, SubmitReady, QueryReady, ManageSubagents],
};
const DELEGATED: SessionRoleContract = SessionRoleContract {
    identity: RoleIdentity::Delegated,
    revision: SESSION_ROLE_CONTRACT_REVISION,
    context: ContextSource::Session,
    instructions: "Perform only the task delegated by your parent Session and report findings or completion through the parent communication capability. Do not submit a Change-wide Ready request or delegate further work. You may query existing Ready receipts; the parent coordinates a new submission after aggregating the work.",
    approval: ApprovalPolicy::ASK_HUMAN,
    managed_delegation: false,
    grants: &[StandardTools, QueryReady, MessageParent],
};
const REVIEWER: SessionRoleContract = SessionRoleContract {
    identity: RoleIdentity::Reviewer,
    revision: SESSION_ROLE_CONTRACT_REVISION,
    context: ContextSource::EvidenceReview,
    instructions: "Assess only the Host-bound evidence snapshot under the supplied review policy. When the supplied review policy allows a formal result, submit the complete codebase and all Requirement conclusions through sdable_submit_evidence_review and inspect its receipt. Ordinary messages do not submit a result. Do not modify working material, request Ready, delegate work or seek additional permissions.",
    approval: ApprovalPolicy::DENY_RESIDUAL,
    managed_delegation: false,
    grants: &[SubmitEvidenceReview],
};

pub(crate) fn for_session(session: &AgentSession) -> SessionRoleContract {
    let mut contract = if session.trigger == Some(AgentTrigger::EvidenceReview) {
        REVIEWER
    } else if session.parent_session_id.is_some() {
        DELEGATED
    } else {
        ROOT
    };
    contract.managed_delegation =
        crate::agent_runtime::require_managed_delegation(&session.adapter).is_ok();
    contract
}

impl SessionRoleContract {
    pub fn allows(&self, grant: RoleGrant) -> bool {
        self.grants.contains(&grant)
    }

    pub fn require(&self, grant: RoleGrant) -> Result<(), ErrorInput> {
        if self.allows(grant) {
            return Ok(());
        }
        let message = match grant {
            SubmitReady => {
                "Only a root worker Session may submit Ready. Report task completion to the parent Session; historical status remains readable."
            }
            QueryReady => "This Session cannot query Ready receipts.",
            SubmitEvidenceReview => {
                "Only the Host-bound evidence reviewer may submit this review result."
            }
            ManageSubagents => "Only a root worker Session may manage delegated work.",
            MessageParent => "Only a delegated Session may send a parent message.",
            StandardTools => {
                "Evidence reviewers cannot use ordinary workspace or interaction tools."
            }
        };
        Err(ErrorScope::named("changeAuthorityRejected")
            .rejection(message)
            .into())
    }

    pub fn stamp_prompt(&self, prompt: &str) -> String {
        sdable_core::session::with_session_role_revision(prompt, self.revision)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct TurnSurface {
    pub role_identity: RoleIdentity,
    pub role_contract_revision: u32,
    pub turn_id: TurnId,
    pub published_tools: Arc<[String]>,
    pub approval: ApprovalPolicy,
    pub permission_mode: agents::AgentPermissionMode,
    pub instructions: &'static str,
    pub digest: String,
    pub(in crate::agent_runtime) mcp_launcher: Option<crate::agent_runtime::AcpMcpLauncher>,
}

impl TurnSurface {
    pub(crate) fn assemble(
        role: &SessionRoleContract,
        turn_id: &TurnId,
        published_tools: impl IntoIterator<Item = String>,
        execution: ExecutionBoundary,
        permission_mode: agents::AgentPermissionMode,
    ) -> Self {
        let mut published_tools: Vec<String> = published_tools.into_iter().collect();
        published_tools.sort();
        published_tools.dedup();
        let digest = surface_digest(role, &execution, permission_mode);
        Self {
            role_identity: role.identity,
            role_contract_revision: role.revision,
            turn_id: turn_id.clone(),
            published_tools: Arc::from(published_tools),
            approval: role.approval,
            permission_mode,
            instructions: role.instructions,
            digest,
            mcp_launcher: None,
        }
    }

    pub(crate) fn with_mcp_launcher(mut self, command: &Path, script: PathBuf) -> Self {
        self.mcp_launcher = Some(crate::agent_runtime::AcpMcpLauncher {
            command: command.to_path_buf(),
            script,
        });
        self
    }

    pub(crate) fn publishes(&self, tool: &str) -> bool {
        self.published_tools
            .iter()
            .any(|candidate| candidate == tool)
    }

    pub(crate) fn projection_digest(&self, tracks_tools: bool) -> String {
        if !tracks_tools {
            return self.digest.clone();
        }
        let mut hasher = Sha256::new();
        hasher.update(self.digest.as_bytes());
        for tool in self.published_tools.iter() {
            hasher.update((tool.len() as u64).to_le_bytes());
            hasher.update(tool.as_bytes());
        }
        format!("{:x}", hasher.finalize())
    }

    pub(crate) fn published_tool_identity(&self, identity: &str) -> Option<&str> {
        self.published_tools
            .iter()
            .find(|tool| tool.as_str() == identity)
            .map(String::as_str)
    }

    pub(crate) fn published_tool_for_request(
        &self,
        request: &agents::AgentPermissionRequest,
    ) -> Option<&str> {
        self.published_tool_identity(request.tool_call.get("name")?.as_str()?)
    }
}

fn surface_digest(
    role: &SessionRoleContract,
    execution: &ExecutionBoundary,
    permission_mode: agents::AgentPermissionMode,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"sdable-turn-surface-v1\0");
    hasher.update(role.identity.as_str().as_bytes());
    hasher.update(role.revision.to_le_bytes());
    for path in std::iter::once(&execution.cwd).chain(execution.writable_roots.iter()) {
        let text = path.to_string_lossy();
        hasher.update((text.len() as u64).to_le_bytes());
        hasher.update(text.as_bytes());
    }
    hasher.update(format!("{:?}", execution.network).as_bytes());
    hasher.update(format!("{:?}", permission_mode).as_bytes());
    hasher.update(format!("{:?}", role.approval).as_bytes());
    format!("{:x}", hasher.finalize())
}

pub(crate) fn execution_boundary(cwd: &Path, writable_roots: &[PathBuf]) -> ExecutionBoundary {
    ExecutionBoundary {
        cwd: cwd.to_path_buf(),
        writable_roots: writable_roots.to_vec(),
        network: NetworkAccess::ProviderNative,
    }
}

#[cfg(test)]
mod tests;
