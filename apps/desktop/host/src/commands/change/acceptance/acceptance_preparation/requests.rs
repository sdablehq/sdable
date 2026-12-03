use super::*;

pub(super) fn complete_request(
    state: &RegistryState,
    request: &PreparationRequest,
    result: Result<AcceptPreparation, ErrorInput>,
) -> Result<AcceptPreparation, ErrorInput> {
    finish_with(&state.accept_preparations, request, result, |receipt| {
        state
            .change
            .authority
            .write_owned(&request.project_id, |authority| {
                authority
                    .accept_preparation_requests()
                    .finish(request, receipt)
                    .map_err(ErrorInput::from)
            })
    })
}
fn finish_with(
    slot: &Mutex<AcceptPreparationOwner>,
    request: &PreparationRequest,
    result: Result<AcceptPreparation, ErrorInput>,
    save: impl FnOnce(&PreparationReceipt) -> Result<(), ErrorInput>,
) -> Result<AcceptPreparation, ErrorInput> {
    let result =
        result.map_err(|e| sdable_core::error::ErrorScope::named("prepare_accept").capture(e));
    let mut owner = lock_owner(slot)?;
    let receipt = PreparationReceipt::Finished {
        result: match &result {
            Ok(p) => Ok(p.clone()),
            Err(error) => Err(crate::response::diagnostic("prepare_accept", error.clone())),
        },
        resources: serde_json::to_value(
            owner.snapshot(&scope(&request.project_id, &request.change_id)),
        )?,
    };
    owner
        .pending_results
        .insert(request.command_id.clone(), receipt.clone());
    match save(&receipt) {
        Ok(()) => {
            owner.pending_results.remove(&request.command_id);
            result.map_err(ErrorInput::from)
        }
        Err(handling) => match result {
            Ok(_) => Err(handling),
            Err(mut primary) => {
                primary.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
                );
                Err(primary.into())
            }
        },
    }
}

pub(in crate::commands) fn reconcile_request(
    state: &RegistryState,
    request: &PreparationRequest,
) -> Result<PreparationReceipt, ErrorInput> {
    reconcile(&state.accept_preparations, request, |pending| {
        state
            .change
            .authority
            .write_owned(&request.project_id, |repo| {
                let mut journal = repo.accept_preparation_requests();
                if let Some(pending) = pending {
                    journal
                        .finish(request, pending)
                        .map_err(ErrorInput::from)?;
                }
                journal
                    .reconcile(request)
                    .map_err(ErrorInput::from)
            })
    })
}

fn reconcile(
    slot: &Mutex<AcceptPreparationOwner>,
    request: &PreparationRequest,
    read: impl FnOnce(Option<&PreparationReceipt>) -> Result<PreparationReceipt, ErrorInput>,
) -> Result<PreparationReceipt, ErrorInput> {
    let key = scope(&request.project_id, &request.change_id);
    let mut owner = lock_owner(slot)?;
    if owner.active_requests.get(&key) == Some(&request.command_id) {
        return Ok(PreparationReceipt::Running);
    }
    let receipt = read(owner.pending_results.get(&request.command_id))?;
    owner.pending_results.remove(&request.command_id);
    if let PreparationReceipt::Finished { resources, .. } = &receipt {
        let original: PreparationBasis = serde_json::from_value(resources.clone())?;
        if !owner.busy.contains(&key)
            && !owner.prepared.contains_key(&key)
            && !owner.cleanup.contains_key(&key)
        {
            if let Some(prepared) = original.prepared {
                owner.prepared.insert(key.clone(), prepared);
            }
            if let Some(cleanup) = original.cleanup {
                owner.cleanup.insert(key, cleanup);
            }
        }
    }
    Ok(receipt)
}

#[cfg(test)]
mod tests;
