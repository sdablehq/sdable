use sdable_core::{
    authority::{ChangeId, Stage},
    authority_storage::AuthorityRepository,
    error::ErrorInput,
    evidence::EvidenceRecord,
    session::AgentSession,
    session_context::{
        CONTEXT_CHANGE_LIMIT, ContextChangeSet, ContextChangeSource, ContextDocument,
        ContextInitiativeGoal, context_change_summaries,
    },
};

#[derive(Default)]
pub(super) struct RelatedContext {
    pub(super) summary: ContextChangeSet,
    pub(super) goal: Option<ContextInitiativeGoal>,
    pub(super) materials: Vec<ContextDocument>,
    pub(super) evidence: Vec<EvidenceRecord>,
}

pub(super) fn read(
    authority: &AuthorityRepository,
    session: &AgentSession,
    construction_subject: Option<&ChangeId>,
    exact: bool,
) -> Result<RelatedContext, ErrorInput> {
    let initiative = construction_subject
        .map(|change| authority.initiative_construction_context(change))
        .transpose()?
        .flatten();
    let predecessors = initiative
        .as_ref()
        .map(|context| context.direct_predecessors.as_slice())
        .unwrap_or_default();
    let manual = &session.context_change_ids;
    let ids = predecessors
        .iter()
        .chain(manual.iter().filter(|id| !predecessors.contains(id)))
        .cloned()
        .collect::<Vec<_>>();
    let changes = ids
        .iter()
        .take(CONTEXT_CHANGE_LIMIT)
        .map(|id| authority.change_by_id(id))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .filter(|change| change.project_id == session.project_id)
        .collect::<Vec<_>>();
    let mut result = RelatedContext {
        summary: context_change_summaries(&ids, &changes),
        ..RelatedContext::default()
    };
    for (summary, change) in result.summary.changes.iter_mut().zip(&changes) {
        let predecessor = predecessors.contains(&change.id);
        if predecessor {
            summary.sources.push(ContextChangeSource::Initiative);
        }
        if manual.contains(&change.id) {
            summary.sources.push(ContextChangeSource::Manual);
        }
        if predecessor
            && change.stage == Stage::Done
            && let Some(attempt) = &change.attempt_id
        {
            let evidence = authority.initiative_predecessor_evidence(&change.id, attempt, exact)?;
            summary.evidence = evidence.entries;
            summary.evidence_omitted = evidence.omitted_count;
            result.evidence.extend(evidence.originals);
        }
        if exact {
            let content = if predecessor {
                serde_json::to_string(summary)?
            } else {
                serde_json::to_string(&serde_json::json!({
                    "title": change.title, "description": change.description, "stage": change.stage,
                    "requirements": change.requirements.iter().map(|requirement| serde_json::json!({
                        "key": requirement.id, "spec": requirement.spec, "content": requirement.content,
                        "scenarios": requirement.scenarios,
                    })).collect::<Vec<_>>(),
                }))?
            };
            result.materials.push(ContextDocument {
                kind: "relatedChange".into(),
                key: change.id.as_str().to_owned(),
                path: String::new(),
                content,
            });
        }
    }
    result.goal = initiative.map(|context| context.goal);
    Ok(result)
}
