use super::*;
pub(super) fn checks(status: &PreviewBundleStatus) -> Vec<sdable_core::checks::CheckItem> {
    let mut checks = vec![crate::check_projection::condition(
        "installation",
        status.name.clone(),
        status.installed,
        "componentMissing",
        "Preview Bundle is not installed",
    )];
    if !status.checked {
        checks.push(crate::check_projection::not_run(
            "requirements",
            "Dependencies",
            &[],
        ));
    }
    for requirement in &status.requirements {
        checks.push(crate::check_projection::condition(
            requirement.id.clone(),
            requirement.label.clone(),
            requirement.ready,
            "dependencyUnavailable",
            "Required dependency is unavailable",
        ));
    }
    if let Some(diagnostic) = &status.diagnostic {
        if let Some(check) =
            crate::check_projection::diagnostic("observation", status.name.clone(), diagnostic)
        {
            checks.push(check);
        }
    }
    checks
}
