use super::*;

pub(crate) struct RecoveryFact<'a> {
    pub id: &'a ReceiptId,
    pub project_id: &'a ProjectId,
    pub change_id: Option<&'a ChangeId>,
    pub state: ReceiptState,
    pub description: &'a str,
}

pub(crate) struct RecoveryScope<'a> {
    pub project: &'a ProjectId,
    pub change: &'a ChangeId,
    pub workspace: Option<&'a WorkspaceId>,
    pub workspace_revision: Revision,
    pub attempt: Option<&'a AttemptId>,
}

impl<'a> From<&'a ChangeRecord> for RecoveryScope<'a> {
    fn from(change: &'a ChangeRecord) -> Self {
        Self {
            project: &change.project_id,
            change: &change.id,
            workspace: change.workspace.id.as_ref(),
            workspace_revision: change.workspace.revision,
            attempt: change.attempt_id.as_ref(),
        }
    }
}

fn applicable_basis(
    scope: &RecoveryScope<'_>,
    fact: &RecoveryFact<'_>,
    pending: bool,
) -> Result<Option<WorkspaceRecoveryBasis>, AuthorityError> {
    if fact.state == ReceiptState::Failed {
        return Ok(None);
    }
    let Some(basis) = WorkspaceRecoveryBasis::from_description(fact.description)? else {
        return Ok(None);
    };
    if fact.project_id != scope.project || fact.change_id != Some(scope.change) {
        return Err(AuthorityError::ReceiptChangeMismatch(fact.id.clone()));
    }
    if scope.workspace != Some(&basis.workspace_id) {
        return Err(AuthorityError::WorkspaceRecoveryInvalid(
            "Recovery belongs to a different Workspace".into(),
        ));
    }
    if scope.workspace_revision > basis.workspace_revision {
        return Ok(None);
    }
    if scope.workspace_revision != basis.workspace_revision
        || scope.attempt != Some(&basis.attempt_id)
        || pending
    {
        return Err(AuthorityError::WorkspaceRecoveryInvalid(
            "Workspace has conflicting unfinished recovery effects".into(),
        ));
    }
    Ok(Some(basis))
}

pub(crate) fn pending_from_facts<'a>(
    change: &ChangeRecord,
    facts: impl Iterator<Item = RecoveryFact<'a>>,
) -> Result<bool, AuthorityError> {
    pending_for_scope(&change.into(), facts)
}

pub(crate) fn pending_for_scope<'a>(
    scope: &RecoveryScope<'_>,
    facts: impl Iterator<Item = RecoveryFact<'a>>,
) -> Result<bool, AuthorityError> {
    let mut pending = false;
    for fact in facts {
        if applicable_basis(scope, &fact, pending)?.is_some() {
            pending = true;
        }
    }
    Ok(pending)
}

pub(crate) fn pending_for<'a, 'scope>(
    scope: impl Into<RecoveryScope<'scope>>,
    receipts: impl Iterator<Item = &'a EffectReceipt>,
) -> Result<Option<(EffectReceipt, WorkspaceRecoveryBasis)>, AuthorityError> {
    let scope = scope.into();
    let mut pending = None;
    for receipt in receipts {
        let fact = RecoveryFact {
            id: &receipt.id,
            project_id: &receipt.project_id,
            change_id: receipt.change_id.as_ref(),
            state: receipt.state,
            description: &receipt.description,
        };
        if let Some(basis) = applicable_basis(&scope, &fact, pending.is_some())? {
            pending = Some((receipt.clone(), basis));
        }
    }
    Ok(pending)
}

impl AuthorityStore {
    pub fn pending_workspace_recovery(
        &self,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<Option<(EffectReceipt, WorkspaceRecoveryBasis)>, AuthorityError> {
        let change = self
            .changes
            .get(id)
            .ok_or_else(|| AuthorityError::ChangeNotFound(id.clone()))?;
        if &change.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        pending_for(
            change,
            self.receipts
                .values()
                .filter(|receipt| receipt.change_id.as_ref() == Some(id)),
        )
    }

    pub fn require_registered_workspace_recovery(
        &self,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<(), AuthorityError> {
        if let Some((receipt, _)) = self.pending_workspace_recovery(project, id)? {
            return Err(AuthorityError::WorkspaceRecoveryInvalid(format!(
                "Workspace reconstruction {} is not registered; explicitly recover its original operation",
                receipt.id.as_str()
            )));
        }
        Ok(())
    }
}
