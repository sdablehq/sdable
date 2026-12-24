#![cfg(test)]
use sdable_core::ProjectId;
use sdable_core::authority::{
    AuthorityStore, ChangeRecord, CommandId, DefinitionDocuments, definition_documents_fingerprint,
};
use sdable_core::authority_storage::AuthorityRepository;
use sdable_core::session::*;

pub(crate) fn current_definition() -> (String, DefinitionDocuments) {
    let documents = DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "## Why\n\nReason".into(),
        design: "## Context\n\nDesign".into(),
        tasks: "## Tasks\n\n- [ ] Work".into(),
        specs: Vec::new(),
    };
    (definition_documents_fingerprint(&documents), documents)
}

pub(crate) fn qualify(
    repository: &mut AuthorityRepository,
    project: &ProjectId,
    change: &ChangeRecord,
) -> ChangeRecord {
    let (fingerprint, documents) = current_definition();
    repository
        .record_definition(
            project,
            &change.id,
            CommandId::from(format!("definition:{}", change.id.as_str())),
            change.revision,
            "main".into(),
            "head".into(),
            fingerprint,
            documents,
            Vec::new(),
            Vec::new(),
        )
        .unwrap()
}

pub(crate) fn qualify_store(
    store: &mut AuthorityStore,
    project: &ProjectId,
    change: &ChangeRecord,
) -> ChangeRecord {
    let (fingerprint, documents) = current_definition();
    store
        .record_definition(
            project,
            &change.id,
            CommandId::from(format!("definition:{}", change.id.as_str())),
            change.revision,
            "main".into(),
            "head".into(),
            fingerprint,
            documents,
            Vec::new(),
            Vec::new(),
        )
        .unwrap()
}

pub(crate) fn review() -> DefinitionReviewBundle {
    serde_json::from_value(serde_json::json!({
        "version":1, "locale":"en-US", "description":"Exact target",
        "documents":{"proposal":"## Why\n\nReason","design":"## Context\n\nDesign",
            "tasks":"## Tasks\n\n- [ ] Work","specs":[]}
    }))
    .unwrap()
}

pub(crate) fn human_turn(
    store: &mut SessionStore,
    session: &SessionId,
    id: &str,
    kind: SessionAnchorKind,
) -> AgentTurn {
    let turn_id = TurnId::from(id.to_owned());
    store
        .begin_turn(
            turn_id.clone(),
            session,
            "model".into(),
            None,
            None,
            None,
            format!("fingerprint:{id}"),
            format!("assistant:{id}"),
            10,
        )
        .unwrap();
    store
        .admit_human_anchor(
            session,
            &turn_id,
            &format!("user:{id}"),
            kind,
            if kind == SessionAnchorKind::HumanCommand {
                SessionMessageSource::Sdable
            } else {
                SessionMessageSource::Composer
            },
            "title-only input",
        )
        .unwrap();
    store.turn(&turn_id).unwrap()
}
