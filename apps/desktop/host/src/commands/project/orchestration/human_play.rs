use super::*;

pub(crate) struct HumanPlayGuard<'a> {
    slots: &'a std::sync::Mutex<BTreeMap<ProjectId, DriverSlot>>,
    project: ProjectId,
    key: WorkerKey,
    activation: u64,
}

pub(crate) fn claim<'a>(
    slots: &'a std::sync::Mutex<BTreeMap<ProjectId, DriverSlot>>,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<Option<HumanPlayGuard<'a>>, ErrorInput> {
    let key = WorkerKey::HumanPlay(change.clone());
    let mut locked = slots
        .lock()
        .map_err(|_| "Orchestration driver lock poisoned")?;
    let slot = locked.entry(project.clone()).or_default();
    if !slot.in_flight.insert(key.clone()) {
        return Ok(None);
    }
    Ok(Some(HumanPlayGuard {
        slots,
        project: project.clone(),
        key,
        activation: slot.activation,
    }))
}

impl Drop for HumanPlayGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut slots) = self.slots.lock()
            && let Some(slot) = activation_slot(&mut slots, &self.project, self.activation)
        {
            slot.in_flight.remove(&self.key);
            slot.dirty = true;
            slot.wake.notify_one();
        }
    }
}
