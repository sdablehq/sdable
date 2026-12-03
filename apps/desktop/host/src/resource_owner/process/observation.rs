use super::*;
use sdable_core::{ProjectId, authority::AttemptId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResourceObservation {
    pub scope: ResourceScope,
    pub generation: String,
    pub phase: ResourcePhase,
    pub process: Option<ProcessIdentity>,
}
impl From<ResourceRecord> for ResourceObservation {
    fn from(record: ResourceRecord) -> Self {
        Self {
            scope: record.scope,
            generation: record.generation,
            phase: record.phase,
            process: record.process,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ResourceObservations {
    pub resources: Vec<ResourceObservation>,
    pub failures: Vec<ErrorInput>,
}
impl ResourceObservations {
    pub(crate) fn same_owners(&self, other: &Self) -> bool {
        self.resources == other.resources && self.failures.len() == other.failures.len()
    }
}

pub(crate) fn observations_for_attempt(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<ResourceObservations, ErrorInput> {
    api::owned((|| {
        let mut result = ResourceObservations {
            resources: Vec::new(),
            failures: Vec::new(),
        };
        for candidate in scopes_for_attempt_outcomes(root, project, attempt)? {
            let scope = match candidate {
                Ok(scope) => scope,
                Err(error) => {
                    result.failures.push(error);
                    continue;
                }
            };
            let main = match read(&scope.ticket()) {
                Ok(record) if record.scope == scope => record,
                Ok(_) => {
                    result.failures.push(api::failure(
                        "Preview resource ownership changed during inspection".into(),
                    ));
                    continue;
                }
                Err(error) => {
                    result.failures.push(api::failure(error));
                    continue;
                }
            };
            match protocol::helper_record_outcomes(&scope.run_directory) {
                Ok(helpers) => {
                    for helper in helpers {
                        let checked = (|| {
                            let helper = helper?;
                            if helper.generation != main.generation {
                                if helper.phase == ResourcePhase::Stopped {
                                    return Ok(None);
                                }
                                return Err(
                                    "Previous Preview helper generation is unsettled".into()
                                );
                            }
                            protocol::validate_helper_scope(&main, &helper)?;
                            Ok(Some(ResourceObservation::from(helper)))
                        })();
                        match api::owned(checked) {
                            Ok(Some(helper)) => result.resources.push(helper),
                            Ok(None) => {}
                            Err(error) => result.failures.push(error),
                        }
                    }
                }
                Err(error) => result.failures.push(api::failure(error)),
            }
            result.resources.push(main.into());
        }
        result
            .resources
            .sort_by(|left, right| left.scope.record_path.cmp(&right.scope.record_path));
        Ok(result)
    })())
}

#[cfg(test)]
mod tests;
