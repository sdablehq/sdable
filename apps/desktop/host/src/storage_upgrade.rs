use crate::response::{AppError, CommandError};
use sdable_core::error::ErrorScope;
use serde::Serialize;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum UpgradeStatus {
    Pending,
    Active,
    Completed,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StorageUpgradeStepSnapshot {
    pub id: String,
    pub source_version: String,
    pub target_version: String,
    pub status: UpgradeStatus,
    pub phase: Option<String>,
    pub error: Option<CommandError>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StorageUpgradeObjectSnapshot {
    pub object_id: String,
    pub source_version: String,
    pub target_version: String,
    pub committed_version: Option<String>,
    pub status: UpgradeStatus,
    pub phase: Option<String>,
    pub steps: Vec<StorageUpgradeStepSnapshot>,
    pub error: Option<CommandError>,
}

impl StorageUpgradeObjectSnapshot {
    pub(crate) fn new(
        object_id: impl Into<String>,
        source_version: impl Into<String>,
        target_version: impl Into<String>,
        committed_version: Option<String>,
        steps: Vec<StorageUpgradeStepSnapshot>,
    ) -> Self {
        Self {
            object_id: object_id.into(),
            source_version: source_version.into(),
            target_version: target_version.into(),
            committed_version,
            status: UpgradeStatus::Pending,
            phase: None,
            steps,
            error: None,
        }
    }

    pub(crate) fn phase(&mut self, phase: impl Into<String>) {
        self.status = UpgradeStatus::Active;
        self.phase = Some(phase.into());
        if let Some(step) = self
            .steps
            .iter_mut()
            .find(|step| step.status == UpgradeStatus::Active)
        {
            step.phase = self.phase.clone();
        } else if matches!(self.phase.as_deref(), Some("Convert" | "Publish")) {
            if let Some(step) = self
                .steps
                .iter_mut()
                .find(|step| step.status == UpgradeStatus::Pending)
            {
                step.status = UpgradeStatus::Active;
                step.phase = self.phase.clone();
            }
        }
    }

    pub(crate) fn complete(&mut self, version: impl Into<String>) {
        self.committed_version = Some(version.into());
        self.status = UpgradeStatus::Completed;
        self.phase = Some("Open".into());
        for step in &mut self.steps {
            step.status = UpgradeStatus::Completed;
            step.phase = Some("Open".into());
            step.error = None;
        }
        self.error = None;
    }

    pub(crate) fn fail(&mut self, error: AppError) {
        self.status = UpgradeStatus::Failed;
        self.error = Some(CommandError::Failure(error.clone()));
        if let Some(step) = self
            .steps
            .iter_mut()
            .find(|step| matches!(step.status, UpgradeStatus::Active | UpgradeStatus::Failed))
        {
            step.status = UpgradeStatus::Failed;
            step.error = Some(CommandError::Failure(error));
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StorageUpgradeStep {
    pub id: String,
    pub source_version: u32,
    pub target_version: u32,
}

pub(crate) trait StorageUpgradePackage {
    fn object_id(&self) -> &str;
    fn target_version(&self) -> u32;
    fn committed_version(&self) -> Result<u32, AppError>;
    fn validate_committed(&self, version: u32) -> Result<(), AppError>;
    fn registered_steps(&self) -> Result<Vec<StorageUpgradeStep>, AppError>;
    fn execute_step(
        &self,
        step: &StorageUpgradeStep,
        on_phase: &mut dyn FnMut(String) -> Result<(), AppError>,
    ) -> Result<(), AppError>;
}

fn upgrade_error(detail: impl Into<String>) -> AppError {
    ErrorScope::named("storageMaintenance").message(detail)
}

#[cfg(test)]
fn upgrade_source(error: impl std::error::Error + Send + Sync + 'static) -> AppError {
    ErrorScope::named("storageMaintenance").source(error)
}

fn primary_with_handling(execution: &Result<(), AppError>, handling: AppError) -> AppError {
    match execution {
        Err(primary) => {
            let mut primary = primary.clone();
            primary.handling_failed(handling);
            primary
        }
        Ok(()) => handling,
    }
}

fn publish_failure(
    object: &mut StorageUpgradeObjectSnapshot,
    mut primary: AppError,
    on_update: &mut dyn FnMut(StorageUpgradeObjectSnapshot) -> Result<(), AppError>,
) -> AppError {
    object.fail(primary.clone());
    if let Err(handling) = on_update(object.clone()) {
        primary.handling_failed(handling);
        object.fail(primary.clone());
    }
    primary
}

fn publish_update(
    object: &mut StorageUpgradeObjectSnapshot,
    on_update: &mut dyn FnMut(StorageUpgradeObjectSnapshot) -> Result<(), AppError>,
) -> Result<(), AppError> {
    on_update(object.clone()).map_err(|error| publish_failure(object, error, on_update))
}

pub(crate) fn run_numeric_package(
    package: &impl StorageUpgradePackage,
    on_update: &mut dyn FnMut(StorageUpgradeObjectSnapshot) -> Result<(), AppError>,
) -> Result<StorageUpgradeObjectSnapshot, AppError> {
    let source = package.committed_version()?;
    let target = package.target_version();
    if source == 0 || target == 0 || source > target {
        return Err(upgrade_error(format!(
            "{} has unsupported committed version {source}",
            package.object_id()
        )));
    }
    package.validate_committed(source)?;
    let registered = package.registered_steps()?;
    let mut identities = HashSet::new();
    for step in &registered {
        if step.id.trim().is_empty()
            || !identities.insert(step.id.as_str())
            || step.source_version == 0
            || step.source_version.checked_add(1) != Some(step.target_version)
            || step.target_version > target
        {
            return Err(upgrade_error(format!(
                "{} has an invalid or ambiguous step registration",
                package.object_id()
            )));
        }
    }
    let mut chain = Vec::new();
    for version in source..target {
        let matching = registered
            .iter()
            .filter(|step| step.source_version == version)
            .collect::<Vec<_>>();
        if matching.len() != 1 || matching[0].target_version != version + 1 {
            return Err(upgrade_error(format!(
                "{} has no unique adjacent step {version}->{}",
                package.object_id(),
                version + 1
            )));
        }
        chain.push((*matching[0]).clone());
    }
    let mut object = StorageUpgradeObjectSnapshot::new(
        package.object_id(),
        source.to_string(),
        target.to_string(),
        Some(source.to_string()),
        chain
            .iter()
            .map(|step| StorageUpgradeStepSnapshot {
                id: step.id.clone(),
                source_version: step.source_version.to_string(),
                target_version: step.target_version.to_string(),
                status: UpgradeStatus::Pending,
                phase: None,
                error: None,
            })
            .collect(),
    );
    publish_update(&mut object, on_update)?;
    if chain.is_empty() {
        object.complete(source.to_string());
        publish_update(&mut object, on_update)?;
        return Ok(object);
    }
    for (index, step) in chain.iter().enumerate() {
        let before = match package.committed_version() {
            Ok(version) => version,
            Err(error) => return Err(publish_failure(&mut object, error, on_update)),
        };
        if before != step.source_version {
            return Err(publish_failure(
                &mut object,
                upgrade_error(format!(
                    "{} changed before step {}: expected {}, found {before}",
                    package.object_id(),
                    step.id,
                    step.source_version
                )),
                on_update,
            ));
        }
        object.status = UpgradeStatus::Active;
        object.phase = Some("Convert".into());
        object.steps[index].status = UpgradeStatus::Active;
        object.steps[index].phase = Some("Convert".into());
        publish_update(&mut object, on_update)?;
        let execution = package.execute_step(step, &mut |phase| {
            object.phase(phase);
            on_update(object.clone())
        });
        let committed = match package.committed_version() {
            Ok(version) => version,
            Err(error) => {
                let error = primary_with_handling(&execution, error);
                return Err(publish_failure(&mut object, error, on_update));
            }
        };
        object.committed_version = Some(committed.to_string());
        if committed == step.target_version {
            if let Err(error) = package.validate_committed(committed) {
                let error = primary_with_handling(&execution, error);
                return Err(publish_failure(&mut object, error, on_update));
            }
            object.steps[index].status = UpgradeStatus::Completed;
            object.steps[index].phase = Some("Verify".into());
            object.phase = Some("Verify".into());
            publish_update(&mut object, on_update)?;
        } else {
            let primary = execution.err().unwrap_or_else(|| {
                upgrade_error(format!(
                    "step {} returned without committing version {}",
                    step.id, step.target_version
                ))
            });
            return Err(publish_failure(&mut object, primary, on_update));
        }
    }
    object.complete(target.to_string());
    publish_update(&mut object, on_update)?;
    Ok(object)
}

#[cfg(test)]
mod tests;
