use super::*;

pub(super) fn plan_unavailable_reason(
    current: &ChangeRecord,
    version: &sdable_core::session::RevisionPlanVersion,
    is_current_version: bool,
) -> Option<String> {
    let proposal = &version.content.proposal;
    let Ok(basis) = proposal.prepared_basis() else {
        return Some(
            "The proposal has no prepared material basis; prepare and submit again.".into(),
        );
    };
    if let Err(error) = basis.check_plan_eligibility(
        current,
        proposal.title.is_some(),
        proposal.documents.is_some(),
    ) {
        return Some(error.as_error().to_string());
    }
    (!is_current_version)
        .then(|| "A newer proposal supersedes this version; decide the current proposal.".into())
}
