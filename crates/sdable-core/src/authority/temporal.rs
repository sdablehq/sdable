use super::*;

impl AuthorityStore {
    pub(super) fn command_time_ms(&self) -> Result<u64, AuthorityError> {
        #[cfg(test)]
        if let Some(now) = self.clock_ms {
            return Ok(now);
        }
        let elapsed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| AuthorityError::Persistence(format!("clock unavailable: {error}")))?;
        u64::try_from(elapsed.as_millis())
            .map_err(|error| AuthorityError::Persistence(format!("clock overflow: {error}")))
    }
}

impl ChangeRecord {
    pub(super) fn enter_stage(&mut self, stage: Stage, now_ms: u64) {
        if self.stage != stage {
            self.stage = stage;
            self.stage_entered_at_ms = Some(now_ms);
            self.stage_entry_times.insert(format!("{stage:?}"), now_ms);
        }
    }
}
