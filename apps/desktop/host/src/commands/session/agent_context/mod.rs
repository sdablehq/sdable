use super::*;
use sdable_core::agent_context::{AgentContextAssembly, BatchContextRequest, MaterialReadRequest};
use sdable_core::error::ErrorInput;
mod batch;
pub(crate) use batch::batch_context_tool;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadContextArguments {
    #[serde(rename = "ref")]
    reference: String,
    version: Option<String>,
    #[serde(default)]
    offset: usize,
}

enum ContextReadRequest {
    Single {
        reference: String,
        version: Option<String>,
        offset: usize,
    },
    Batch(sdable_core::agent_context::BatchContextRequest),
}

fn describe_material_error(error: ErrorInput) -> (String, Option<serde_json::Value>) {
    let error = sdable_core::error::ErrorScope::named("agentToolFailed").capture(error);
    let diagnostic = error.diagnostic_data();
    (error.technical_detail, Some(diagnostic))
}

fn read_plan(
    state: &RegistryState,
    project: &sdable_core::ProjectId,
    reference: &str,
    version: Option<&str>,
    offset: usize,
) -> Result<serde_json::Value, ErrorInput> {
    let database = super::definition_instructions::project_database_path(state, project)?;
    let repo = sdable_core::session::DefinitionPlanRepository::open(&database, project)
        .map_err(ErrorInput::source)?;
    let (terminal, revision_versions) = repo
        .revision_plan_versions(reference)
        .map_err(ErrorInput::source)?;
    if !revision_versions.is_empty() {
        return revision_plan_projection(reference, terminal, &revision_versions, version, offset);
    }
    let (terminal, versions) = repo
        .project_plan_versions(reference)
        .map_err(ErrorInput::source)?;
    plan_projection(reference, terminal, &versions, version, offset)
}

fn revision_plan_projection(
    plan: &str,
    terminal: bool,
    versions: &[sdable_core::session::RevisionPlanVersion],
    version: Option<&str>,
    offset: usize,
) -> Result<serde_json::Value, ErrorInput> {
    use sha2::{Digest, Sha256};

    let encoded = serde_json::to_vec(&(plan, terminal, versions)).map_err(ErrorInput::from)?;
    let basis = format!("sha256:{:x}", Sha256::digest(encoded));
    if version.is_some_and(|v| v != basis) {
        return Err(agents::tool_rejection(
            "Definition plan changed; restart the read",
        ));
    }
    let entry = versions
        .get(offset)
        .ok_or_else(|| agents::tool_rejection("Definition plan offset is out of range"))?;
    let latest = versions.len() - 1;
    Ok(serde_json::json!({
        "planId": plan, "terminal":terminal, "version":basis, "offset":offset,
        "targetChangeId": entry.content.change_id,
        "proposal": {"eventId":entry.version_id,"fingerprint":entry.fingerprint,
            "sequence":entry.sequence,"materialCommit":entry.material_commit},
        "storedVersion": entry, "current": offset == latest,
        "sourceStatus": if entry.material_commit.is_some() && entry.source_ref.is_some() { "recorded" } else { "unknown" },
        "unavailableReason": if entry.verified { None } else { Some("unverified-version") },
        "nextOffset": if offset + 1 < versions.len() { Some(offset + 1) } else { None },
    }))
}

fn plan_projection(
    plan: &str,
    terminal: bool,
    versions: &[sdable_core::session::ProjectPlanVersion],
    version: Option<&str>,
    offset: usize,
) -> Result<serde_json::Value, ErrorInput> {
    use sha2::{Digest, Sha256};

    let encoded = serde_json::to_vec(&(plan, terminal, versions)).map_err(ErrorInput::from)?;
    let basis = format!("sha256:{:x}", Sha256::digest(encoded));
    if version.is_some_and(|v| v != basis) {
        return Err(agents::tool_rejection(
            "Definition plan changed; restart the read",
        ));
    }
    let entry = versions
        .get(offset)
        .ok_or_else(|| agents::tool_rejection("Definition plan offset is out of range"))?;
    let latest = versions.len() - 1;
    Ok(serde_json::json!({
        "planId": plan, "terminal":terminal, "version":basis, "offset":offset,
        "proposal": {"eventId":entry.version_id,"fingerprint":entry.fingerprint,
            "sequence":entry.sequence,"materialCommit":entry.material_commit},
        "storedVersion": entry, "current": offset == latest,
        "sourceStatus": if entry.material_commit.is_some() && entry.source_ref.is_some() { "recorded" } else { "unknown" },
        "unavailableReason": if entry.verified { None } else { Some("unverified-version") },
        "nextOffset": if offset + 1 < versions.len() { Some(offset + 1) } else { None },
    }))
}

pub(super) fn append_context_tool(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    turn_id: &sdable_core::session::TurnId,
    locale: sdable_core::session_context::OutputLocale,
    tools: &mut Vec<agents::DynamicTool>,
    selected: &[agents::ToolName],
) {
    let app = app.clone();
    let bound = session.clone();
    let bound_turn = turn_id.clone();
    let cache =
        std::sync::Mutex::new(None::<(String, sdable_core::agent_context::AgentContextAssembly)>);
    let prepared_spec_cache = std::sync::Mutex::new(
        None::<(
            sdable_core::session::DefinitionPreparation,
            Vec<(
                sdable_core::agent_context::MaterialSource,
                sdable_core::agent_context::DeferredMaterialVersion,
            )>,
        )>,
    );
    let read = Arc::new(move |request: ContextReadRequest| {
        let state = app.state::<RegistryState>();
        let current = state
            .sessions
            .read_session(&bound.id)?
            .session(&bound.id)
            .ok_or("Session is unavailable")?;
        if current.project_id != bound.project_id
            || current.session_space != bound.session_space
            || current.subject != bound.subject
            || current.status == sdable_core::session::SessionStatus::Archived
        {
            return Err("Context Session scope is unavailable".into());
        }
        if let ContextReadRequest::Single {
            reference,
            version,
            offset,
        } = &request
        {
            if reference == "peerSessions" {
                if version.is_some() || *offset != 0 {
                    return Err(agents::tool_rejection(
                        "Peer Sessions are a current, unversioned summary",
                    ));
                }
                let peers = state.sessions.peer_context(&current)?;
                return Ok(
                    serde_json::json!({"items": peers.sessions, "omitted": peers.omitted_count})
                        .into(),
                );
            }
            if reference.starts_with("plan:") {
                return Ok(read_plan(
                    &state,
                    &current.project_id,
                    reference,
                    version.as_deref(),
                    *offset,
                )?
                .into());
            }
        }
        let read_selected_plan = |item: &MaterialReadRequest| {
            read_plan(
                &state,
                &current.project_id,
                &item.reference,
                Some(&item.version),
                item.offset,
            )
        };
        if let ContextReadRequest::Batch(BatchContextRequest::Materials {
            requests,
            start_index,
        }) = &request
            && requests
                .iter()
                .all(|item| item.reference.starts_with("plan:"))
        {
            return AgentContextAssembly::read_material_batch_with(
                None,
                requests,
                *start_index,
                read_selected_plan,
                describe_material_error,
            )
            .map(Into::into)
            .map_err(agents::tool_rejection);
        }
        let preparation =
            super::definition_instructions::context_preparation(&state, &current, &bound_turn)?;
        let mut prepared_specs = prepared_spec_cache
            .lock()
            .map_err(|_| "Prepared Definition context lock poisoned")?;
        let prior_preparation = prepared_specs.as_ref().map(|(prior, _)| prior);
        let preparation_changed = prior_preparation != preparation.as_ref();
        if let Some(preparation) = preparation {
            if prepared_specs
                .as_ref()
                .is_none_or(|(prior, _)| prior != &preparation)
            {
                let specs = super::definition_instructions::prepared_spec_directory(
                    &state,
                    &current,
                    &preparation,
                )?;
                *prepared_specs = Some((preparation, specs));
            }
        } else {
            *prepared_specs = None;
        }
        let (_, mut facts) = session_context::agent_runtime_context_with_specs(
            &state,
            &current,
            locale,
            prepared_specs.as_ref().map(|_| &[][..]),
        )?;
        {
            let sessions = state.sessions.read_session(&current.id)?;
            let _ = super::subagent_communication::append_context(
                &sessions,
                &current.id,
                &bound_turn,
                &mut facts,
            )?;
        }
        for (kind, key, values) in [(
            "humanDecision",
            "commandId",
            super::conversation_decisions::effective_decisions(&state, &current)?
                .into_iter()
                .map(|decision| decision.context_projection())
                .collect::<Vec<_>>(),
        )] {
            for value in values {
                let identity = value
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .ok_or("Session input projection is missing its stable identity")?;
                facts
                    .semantic_documents
                    .push(sdable_core::session_context::ContextDocument {
                        kind: kind.into(),
                        key: identity.into(),
                        path: String::new(),
                        content: serde_json::to_string(&value).map_err(ErrorInput::from)?,
                    });
            }
        }
        if facts
            .change
            .as_ref()
            .is_some_and(|change| change.legacy_scope.is_some())
            && current
                .trigger
                .is_some_and(|t| t.intent() == sdable_core::session::AgentIntent::Execute)
            && let Some(content) = state
                .change
                .authority
                .read_owned(&current.project_id, |repo| repo.worker_discussion(&current))?
        {
            facts
                .semantic_documents
                .push(sdable_core::session_context::ContextDocument {
                    kind: "workerDiscussion".into(),
                    key: "atStart".into(),
                    path: String::new(),
                    content,
                });
        }
        let fingerprint = context_fingerprint(&facts)?;
        let mut cached = cache.lock().map_err(|_| "Context snapshot lock poisoned")?;
        if preparation_changed
            || cached
                .as_ref()
                .is_none_or(|(prior, _)| prior != &fingerprint)
        {
            let mut assembly = sdable_core::agent_context::AgentContextAssembly::new(&facts)
                .map_err(ErrorInput::message)?;
            if let Some((_, directory)) = prepared_specs.as_ref() {
                assembly.add_deferred_materials(directory);
            }
            *cached = Some((fingerprint, assembly));
        }
        let assembly = &cached.as_ref().expect("context snapshot initialized").1;
        let read_material = |reference: &str, version: Option<&str>, offset: usize| {
            assembly.read_with(reference, version, offset, |source| {
                if source.kind == "original" {
                    let change = facts
                        .change
                        .as_ref()
                        .ok_or("A Change is required to read an original")?;
                    if current.change_id() != Some(&change.id)
                        || change.project_id != current.project_id
                    {
                        return Err("This Session cannot read the requested original".into());
                    }
                    return state
                        .change
                        .authority
                        .read_owned(&current.project_id, |repo| {
                            let publication =
                                repo.change_original(&current.project_id, &change.id, &source.key)?;
                            if publication["manifest"].as_str() != version {
                                return Err(
                                    "The original has changed, refresh the material index".into()
                                );
                            }
                            Ok(publication.to_string())
                        });
                }
                let (preparation, _) = prepared_specs
                    .as_ref()
                    .ok_or("Deferred material unavailable")?;
                super::definition_instructions::read_prepared_spec(
                    &state,
                    &current,
                    preparation,
                    &source.key,
                )
            })
        };
        let is_batch = matches!(&request, ContextReadRequest::Batch(_));
        let result = match request {
            ContextReadRequest::Single {
                reference,
                version,
                offset,
            } => read_material(&reference, version.as_deref(), offset)?,
            ContextReadRequest::Batch(
                sdable_core::agent_context::BatchContextRequest::Materials {
                    requests,
                    start_index,
                },
            ) if prepared_specs.is_some()
                || facts
                    .change
                    .as_ref()
                    .is_some_and(|c| !c.originals().is_empty() || c.legacy_scope.is_some())
                || requests
                    .iter()
                    .any(|item| item.reference.starts_with("plan:")) =>
            {
                AgentContextAssembly::read_material_batch_with(
                    Some(assembly),
                    &requests,
                    start_index,
                    |item| {
                        if item.reference.starts_with("plan:") {
                            read_selected_plan(item)
                        } else {
                            read_material(&item.reference, Some(&item.version), item.offset)
                        }
                    },
                    describe_material_error,
                )
                .map_err(agents::tool_rejection)?
            }
            ContextReadRequest::Batch(request) => assembly
                .read_batch(&request)
                .map_err(agents::tool_rejection)?,
        };
        drop(cached);
        if is_batch {
            batch::attach_images(
                result,
                &facts.evidence,
                &facts.semantic_documents,
                &state.change.image_resources(&bound.project_id)?,
                |error| crate::control_plane::task_supervisor::report(&app, error),
            )
        } else {
            attach_image(
                result,
                &facts.evidence,
                &facts.semantic_documents,
                &state.change.image_resources(&bound.project_id)?,
            )
        }
    });
    if selected
        .iter()
        .any(|name| name.as_str() == agents::SdableTool::ReadContext.as_str())
    {
        let single = Arc::clone(&read);
        tools.push(context_tool(move |reference, version, offset| {
            single(ContextReadRequest::Single {
                reference: reference.into(),
                version: version.map(str::to_owned),
                offset,
            })
        }));
    }
    if selected
        .iter()
        .any(|name| name.as_str() == agents::SdableTool::ReadContextBatch.as_str())
    {
        tools.push(batch_context_tool(move |request| {
            read(ContextReadRequest::Batch(request))
        }));
    }
}

fn context_fingerprint(
    facts: &sdable_core::session_context::SessionContextEnvelope,
) -> Result<String, ErrorInput> {
    use sha2::{Digest, Sha256};
    struct Writer(Sha256);
    impl std::io::Write for Writer {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.update(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut writer = Writer(Sha256::new());
    serde_json::to_writer(&mut writer, facts).map_err(ErrorInput::from)?;
    Ok(format!("{:x}", writer.0.finalize()))
}

fn attach_image(
    mut result: serde_json::Value,
    evidence: &[sdable_core::evidence::EvidenceRecord],
    documents: &[sdable_core::session_context::ContextDocument],
    directory: &std::path::Path,
) -> Result<agents::ToolOutcome, ErrorInput> {
    if result["offset"].as_u64() != Some(0) {
        return Ok(result.into());
    }
    let mut content = Vec::new();
    let sources = result
        .pointer("/material/sources")
        .and_then(serde_json::Value::as_array);
    let image = evidence.iter().find(|record| {
        record.kind == sdable_core::evidence::EvidenceKind::Image
            && sources.is_some_and(|sources| {
                sources.iter().any(|source| {
                    source["kind"] == "evidence"
                        && source["key"].as_str() == Some(record.id.as_str())
                })
            })
    });
    if let Some(image) = image {
        let original = sdable_core::evidence::resources::read_from(directory, &image.content)?;
        let (mime, data) = original
            .strip_prefix("data:")
            .and_then(|value| value.split_once(";base64,"))
            .filter(|(mime, data)| mime.starts_with("image/") && !data.is_empty())
            .ok_or("Image Evidence has no supported original data URI")?;
        result["imageEvidenceId"] = serde_json::json!(image.id);
        content.push(serde_json::json!({"type":"image", "mimeType":mime, "data":data}));
    } else if let Some(document) = documents.iter().find(|document| {
        document.kind == "previewCapture"
            && sources.is_some_and(|sources| {
                sources.iter().any(|source| {
                    source["kind"] == "previewCapture" && source["key"] == document.key
                })
            })
    }) {
        let original: serde_json::Value =
            serde_json::from_str(&document.content).map_err(ErrorInput::from)?;
        let capture: sdable_core::runtime::PreviewCapture =
            serde_json::from_value(original["capture"].clone()).map_err(ErrorInput::from)?;
        let bytes = std::fs::read(&capture.file_path).map_err(ErrorInput::source)?;
        let expected = capture
            .image_sha256
            .as_deref()
            .ok_or("Registered Capture has no original image digest")?;
        if super::capture_evidence::image_digest(&bytes) != expected {
            return Err("Registered Capture original image has changed".into());
        }
        let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            "image/png"
        } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            "image/jpeg"
        } else {
            return Err("Registered Capture original is not a supported image".into());
        };
        use base64::Engine as _;
        result["captureId"] = serde_json::json!(capture.id);
        content.push(serde_json::json!({"type":"image", "mimeType":mime, "data":base64::engine::general_purpose::STANDARD.encode(bytes)}));
    }
    Ok(agents::ToolOutcome::success("Context material read", result).with_content(content))
}

#[cfg(test)]
mod tests;

pub(crate) fn context_tool<T: Into<agents::ToolOutcome> + 'static>(
    read: impl Fn(&str, Option<&str>, usize) -> Result<T, ErrorInput> + Send + Sync + 'static,
) -> agents::DynamicTool {
    agents::DynamicTool {
        effects: agents::ToolEffects::read_only(Some(false)),
        name: READ_CONTEXT_TOOL.into(),
        description: ("Read scoped context or a single plan. To read a plan, supply its exact planId as ref; each page returns one exact proposal, validation and availability, with nextOffset and a version for continuation. An empty plan returns no proposal. An unknown plan or a plan outside the authorized Project is rejected. Use ref=peerSessions for the current same-scope peer summary. For other materials use ref=index, then exact catalog ref and version. No arbitrary files, cross-Session access or writes.").to_owned(),
        input_schema: serde_json::json!({
            "type": "object", "additionalProperties": false, "required": ["ref"],
            "properties": {
                "ref": {"type": "string", "minLength": 1, "description": "index for catalog, peerSessions for the current peer summary, otherwise exact material ref returned by the catalog."},
                "version": {"type": "string", "description": "Catalog version for later index pages; material version for material reads. Refresh index to recover stale references."},
                "offset": {"type": "integer", "minimum": 0, "description": "Use returned numeric nextOffset only; null/absent means finished. Omit for first page or use 0; never send null."}
            }
        }),
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            let arguments: ReadContextArguments =
                serde_json::from_value(arguments).map_err(|error| {
                    agents::tool_rejection(format!("Invalid context arguments: {error}"))
                })?;
            read(
                &arguments.reference,
                arguments.version.as_deref(),
                arguments.offset,
            )
        }),
    }
}
