use super::*;
use crate::error::ErrorInput;
impl AuthorityRepository {
    pub fn recover_after_restart(&mut self) -> Result<(), ErrorInput> {
        self.validate_current_effect_protocol()?;
        let projects = keys(
            &self.db,
            "SELECT project_id FROM project_effect_state WHERE lease_json IS NOT NULL AND project_id>?1 ORDER BY project_id",
            "",
        )?;
        for project in projects {
            let project = ProjectId::from(project);
            self.update_project_effects(&project, &[], &[], |store| {
                store.restart_project(&project);
                Ok(())
            })
            .map_err(ErrorInput::from)?;
        }
        let mut after = String::new();
        loop {
            let row: Option<(String,String,i64)> = self.db.query_row(&format!("SELECT id,{},revision FROM changes WHERE stage='Running' AND execution_state='active' AND id>?1 ORDER BY id LIMIT 1", read::PROJECT_OWNER),[&after],|r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(ErrorInput::from)?;
            let Some((id, project, revision)) = row else {
                break;
            };
            after = id.clone();
            let id = ChangeId::from(id);
            let project = ProjectId::from(project);
            let command = CommandId::from(format!(
                "restart-stop|{}|{}|{}",
                project.as_str(),
                id.as_str(),
                restart_epoch()
            ));
            self.update_change(
                &project,
                &id,
                std::slice::from_ref(&command),
                &[],
                |store| {
                    if store.pending_workspace_recovery(&project, &id)?.is_some() {
                        return store
                            .changes
                            .get(&id)
                            .cloned()
                            .ok_or_else(|| AuthorityError::ChangeNotFound(id.clone()).into());
                    }
                    store
                        .stop_change(&project, &id, command.clone(), revision as u64)
                        .map_err(ErrorInput::from)
                },
            )
            .map_err(ErrorInput::from)?;
        }
        Ok(())
    }
}

fn restart_epoch() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default()
}

impl AuthorityRepository {
    fn validate_current_effect_protocol(&self) -> Result<(), ErrorInput> {
        let legacy_effect: bool = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM effect_receipts WHERE description LIKE 'allocate-worktree|%' OR description LIKE 'openspec-new-change|%')",
            [], |row| row.get(0),
        ).map_err(ErrorInput::from)?;
        let legacy_accept: bool = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM change_accept_progress, json_each(steps_json) WHERE json_extract(value,'$.step')='adoptBaseline')",
            [], |row| row.get(0),
        ).map_err(ErrorInput::from)?;
        if legacy_effect || legacy_accept {
            return Err(AuthorityError::Persistence(
                "Project Authority contains retired effect or receipt data; run explicit offline conversion".into(),
            ).into());
        }
        Ok(())
    }
}
