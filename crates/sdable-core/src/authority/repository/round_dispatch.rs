use super::*;
use crate::{
    error::ErrorInput, evidence::EvidenceBinding, session::SessionId, work_round::WorkRound,
};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

impl AuthorityRepository {
    pub fn round_dispatch_context(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        session: &SessionId,
        reviewer: bool,
    ) -> Result<Option<Value>, ErrorInput> {
        self.with_read_snapshot(|repo| {
            let Some(round) = repo.current_work_round(project, change)? else {
                return Ok(None);
            };
            let owner = if reviewer {
                round.review_session_id.as_ref()
            } else {
                Some(&round.worker_session_id)
            };
            if &round.attempt_id != attempt || owner != Some(session) {
                return Ok(None);
            }
            repo.dispatch_for_round(project, &round, reviewer).map(Some)
        })
    }

    fn dispatch_for_round(
        &self,
        project: &ProjectId,
        round: &WorkRound,
        reviewer: bool,
    ) -> Result<Value, ErrorInput> {
        let db = &self.db;
        let change = round.change_id.as_str();
        let mut decisions=db.prepare("SELECT record_json FROM work_round_blockers WHERE change_id=?1 AND decision_command_id IS NOT NULL ORDER BY rowid")?;
        let decisions = decisions
            .query_map([change], |r| r.get::<_, String>(0))?
            .map(|s| Ok(serde_json::from_str::<Value>(&s?)?))
            .collect::<Result<Vec<_>, ErrorInput>>()?;
        let mut out =
            json!({"roundId":round.round_id,"ordinal":round.ordinal,"blockerDecisions":decisions});

        let reason:Option<String>=db.query_row(
            "SELECT COALESCE(json_extract(h.record_json,'$.reason'),r.round_outcome)
             FROM work_rounds r LEFT JOIN work_round_handoffs h ON h.id=json_extract(r.record_json,'$.handoffId')
             WHERE r.change_id=?1 AND r.attempt_id=?2 AND r.round_ordinal=?3-1",
            params![change, round.attempt_id.as_str(),round.ordinal],|r|r.get(0)).optional()?.flatten();
        if let Some(reason) = reason {
            out["reason"] = json!(reason);
        }
        if !reviewer && let Some((source, h)) = self.pending_worker_handoff(project, round)? {
            out["reason"] = json!(h.reason);
            out["handoffRoundId"] = json!(source.round_id);
            out["handoffId"] = json!(h.handoff_id);
            let verdicts = h.review.as_ref().and_then(|r| r["verdicts"].as_array());
            let extra: Vec<_> = h
                .failed_items
                .iter()
                .filter(|item| !verdicts.is_some_and(|v| v.contains(item)))
                .collect();
            if !extra.is_empty() {
                out["additionalItems"] = json!(extra);
            }
            if let Some(basis) = h.material_basis {
                out["handoffMaterialBasis"] = json!(basis);
            }
        }

        let report:Option<String>=db.query_row(
            "SELECT json_object('roundId',r.id,'attemptId',r.attempt_id,'requestId',s.id,'workReport',json_extract(s.record_json,'$.workReport'))
             FROM work_rounds r JOIN work_round_submissions s ON s.id=json_extract(r.record_json,'$.submissionId') AND s.change_id=r.change_id
             WHERE r.change_id=?1 AND json_type(s.record_json,'$.workReport')='object'
             ORDER BY json_extract(s.record_json,'$.createdAtMs') DESC,r.rowid DESC LIMIT 1",
            [change],|r|r.get(0)).optional()?;
        if let Some(report) = report {
            out["previousWork"] = serde_json::from_str(&report)?;
        }

        let prior:Option<(String, String, Option<i64>)>=db.query_row(
            "SELECT json_object('roundId',r.id,'attemptId',r.attempt_id,'reviewSessionId',v.id,
                 'materialBasis',json_extract(v.record_json,'$.input.materialBasis'),'result',json_extract(v.record_json,'$.result')),
                 v.id,json_extract(v.record_json,'$.input.frozenDefinitionRevision')
             FROM work_rounds r JOIN work_reviews v ON v.id=r.review_session_id AND v.change_id=r.change_id
               AND json_extract(v.record_json,'$.readyRequestId')=json_extract(r.record_json,'$.submissionId')
             WHERE r.change_id=?1 AND r.id<>?2 AND json_type(v.record_json,'$.result')='object'
             ORDER BY json_extract(r.record_json,'$.createdAtMs') DESC,r.rowid DESC LIMIT 1",
            (change,&round.round_id),|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
        let mut reference_revision = None;
        if let Some((source, id, revision)) = prior {
            let mut source: Value = serde_json::from_str(&source)?;
            reference_revision = revision;
            if source.get("materialBasis") == out.get("handoffMaterialBasis") {
                out.as_object_mut()
                    .map(|obj| obj.remove("handoffMaterialBasis"));
            }
            if reviewer && let Some(session) = &round.review_session_id {
                let previous_session = SessionId::from(id);
                let old = self.review_material_ids(&previous_session)?;
                let current = self.review_material_ids(session)?;
                let mut diff = evidence_comparison(&old, &current);
                self.add_review_heads(
                    &previous_session,
                    "previousHead",
                    "previousTargetHead",
                    &mut diff,
                )?;
                self.add_review_heads(session, "currentHead", "currentTargetHead", &mut diff)?;
                source["comparison"] = diff;
            }
            out["previousReview"] = source;
        }
        if let Some(change) = self.dispatch_definition_change(change, reference_revision)? {
            out["definitionChange"] = change;
        }
        Ok(out)
    }

    fn review_material_ids(&self, session: &SessionId) -> Result<SelectedMaterial, ErrorInput> {
        let (evidence, bindings): (String, String) = self.db.query_row(
            "SELECT (SELECT json_group_array(json_extract(item.value,'$.id'))
                FROM json_each(r.record_json,'$.input.evidence') item),
                json_extract(r.record_json,'$.input.bindings') FROM work_reviews r WHERE r.id=?1",
            [session.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(SelectedMaterial {
            evidence: serde_json::from_str(&evidence)?,
            bindings: serde_json::from_str(&bindings)?,
        })
    }
    fn add_review_heads(
        &self,
        session: &SessionId,
        head_key: &str,
        target_key: &str,
        out: &mut Value,
    ) -> Result<(), ErrorInput> {
        let observed: Option<(Option<String>, Option<String>)> = self
            .db
            .query_row(
                "SELECT head,target_head FROM work_review_git WHERE review_id=?1",
                [session.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((head, target)) = observed {
            if let Some(head) = head {
                out[head_key] = json!(head);
            }
            if let Some(target) = target {
                out[target_key] = json!(target);
            }
        }
        Ok(())
    }

    fn dispatch_definition_change(
        &self,
        change: &str,
        reference: Option<i64>,
    ) -> Result<Option<Value>, ErrorInput> {
        let current:Option<(String,i64,i64)>=self.db.query_row(
            "SELECT e.event_id,json_extract(e.payload_json,'$.content.frozen.revision'),json_extract(e.payload_json,'$.content.supersedesRevision')
             FROM changes c JOIN change_history_events e ON e.change_id=c.id AND e.kind='definitionConfirmed'
              AND json_extract(e.payload_json,'$.content.frozen.revision')=json_extract(c.frozen_definition_json,'$.revision')
             WHERE c.id=?1 AND json_type(e.payload_json,'$.content.supersedesRevision')='integer' ORDER BY e.sequence DESC LIMIT 1",
            [change],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
        let Some((event, revision, previous)) = current else {
            return Ok(None);
        };
        if reference == Some(revision) {
            return Ok(None);
        }
        let content = |rev| -> Result<Option<Value>, ErrorInput> {
            let s:Option<String>=self.db.query_row("SELECT json_extract(payload_json,'$.content') FROM change_history_events WHERE change_id=?1 AND kind='definitionConfirmed' AND json_extract(payload_json,'$.content.frozen.revision')=?2 ORDER BY sequence DESC LIMIT 1",(change,rev),|r|r.get(0)).optional()?;
            Ok(s.map(|s| serde_json::from_str(&s)).transpose()?)
        };
        let basis = reference.unwrap_or(previous);
        let mut delta = json!({"eventId":event,"revision":revision,"previousRevision":basis});
        if let (Some(before), Some(after)) = (content(basis)?, content(revision)?) {
            if before["description"] != after["description"] {
                delta["description"] = after["description"].clone();
            }
            if before["requirements"] != after["requirements"] {
                delta["requirements"] =
                    changed_entries(&before["requirements"], &after["requirements"], "id");
            }
            if before["documents"] != after["documents"] {
                let prior = &before["documents"];
                let current = &after["documents"];
                let mut docs = json!({});
                for key in ["proposal", "design", "tasks"] {
                    if prior[key] != current[key] {
                        docs[key] = current[key].clone();
                    }
                }
                if prior["specs"] != current["specs"] {
                    docs["specs"] =
                        changed_entries(&prior["specs"], &current["specs"], "capability");
                }
                delta["documents"] = docs;
            }
        }
        Ok(Some(delta))
    }
}

struct SelectedMaterial {
    evidence: BTreeSet<String>,
    bindings: Vec<EvidenceBinding>,
}
fn evidence_comparison(previous: &SelectedMaterial, current: &SelectedMaterial) -> Value {
    let old = &previous.evidence;
    let new = &current.evidence;
    let old_bindings: BTreeMap<_, _> = previous.bindings.iter().map(|b| (&b.id, b)).collect();
    let new_bindings: BTreeMap<_, _> = current.bindings.iter().map(|b| (&b.id, b)).collect();
    let added: Vec<_> = new_bindings
        .keys()
        .filter(|id| !old_bindings.contains_key(**id))
        .collect();
    let removed: Vec<_> = old_bindings
        .keys()
        .filter(|id| !new_bindings.contains_key(**id))
        .collect();
    let changed: Vec<_> = new_bindings
        .iter()
        .filter(|(id, binding)| old_bindings.get(*id).is_some_and(|old| old != *binding))
        .map(|(id, _)| id)
        .collect();
    json!({"addedEvidenceIds":new.difference(old).collect::<Vec<_>>(),
        "removedEvidenceIds":old.difference(new).collect::<Vec<_>>(),
        "addedBindingIds":added,"removedBindingIds":removed,"changedBindingIds":changed})
}

fn changed_entries(previous: &Value, current: &Value, key: &str) -> Value {
    fn entries<'a>(value: &'a Value, key: &str) -> BTreeMap<&'a str, &'a Value> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| Some((entry[key].as_str()?, entry)))
            .collect()
    }
    let old = entries(previous, key);
    let new = entries(current, key);
    let updated: Vec<_> = new
        .iter()
        .filter(|(id, value)| old.get(*id) != Some(*value))
        .map(|(_, value)| value)
        .collect();
    let removed: Vec<_> = old.keys().filter(|id| !new.contains_key(**id)).collect();
    json!({"updated":updated,"removed":removed})
}
