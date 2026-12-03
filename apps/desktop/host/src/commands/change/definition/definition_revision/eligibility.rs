use super::*;

pub(crate) struct RevisionEligibility {
    pub(crate) actionable: bool,
    pub(crate) reason: Option<String>,
}

pub(crate) fn plan_eligibility(
    current: &ChangeRecord,
    version: &sdable_core::session::RevisionPlanVersion,
    is_current_version: bool,
) -> RevisionEligibility {
    let proposal = &version.content.proposal;
    let basis = match proposal.prepared_basis() {
        Ok(basis) => basis,
        Err(_) => {
            return RevisionEligibility {
                actionable: false,
                reason: Some(
                    "The proposal has no prepared material basis; prepare and submit again.".into(),
                ),
            };
        }
    };
    if let Err(error) = basis.check_plan_eligibility(
        current,
        proposal.title.is_some(),
        proposal.documents.is_some(),
    ) {
        return RevisionEligibility {
            actionable: false,
            reason: Some(error.as_error().to_string()),
        };
    }
    if !is_current_version {
        return RevisionEligibility {
            actionable: false,
            reason: Some(
                "A newer proposal supersedes this version; decide the current proposal.".into(),
            ),
        };
    }
    RevisionEligibility {
        actionable: true,
        reason: None,
    }
}
