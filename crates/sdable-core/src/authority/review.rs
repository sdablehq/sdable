use super::*;
use crate::error::ErrorInput;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewComments {
    pub requirements: BTreeMap<String, String>,
    pub overall: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observations: Vec<ReviewObservation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewObservation {
    pub id: String,
    pub requirement: String,
    pub scene: String,
    pub comment: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
}

impl ReviewComments {
    pub fn is_empty(&self) -> bool {
        self.requirements.is_empty()
            && self.overall.trim().is_empty()
            && self.observations.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewDraft {
    pub candidate_basis: String,
    pub revision: Revision,
    #[serde(default, skip_serializing_if = "draft_version_is_zero")]
    pub draft_version: Revision,
    pub comments: ReviewComments,
}

fn draft_version_is_zero(version: &Revision) -> bool {
    *version == 0
}

pub(super) fn comments_version(comments: &ReviewComments) -> Revision {
    let id = stable_id(
        "review-draft",
        &serde_json::to_string(comments).unwrap_or_default(),
    );
    let hex = id.rsplit(':').next().unwrap_or_default();
    let mut version = 0_u64;
    for byte in hex.bytes().take(13) {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            _ => continue,
        };
        version = (version << 4) | u64::from(digit);
    }
    version
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct ReviewLedger {
    pub(super) drafts: BTreeMap<ChangeId, ReviewDraft>,
    pub(super) submitted: BTreeMap<ChangeId, Vec<ReviewDraft>>,
    pub(super) commands: BTreeMap<CommandId, (String, ReviewDraft)>,
}

impl ReviewLedger {
    pub(super) fn remove_change(&mut self, id: &ChangeId) -> Result<(), AuthorityError> {
        let mut commands = BTreeSet::new();
        for (command, (payload, _)) in &self.commands {
            let value: serde_json::Value = serde_json::from_str(payload).map_err(|error| {
                AuthorityError::Persistence(format!("invalid Review command payload: {error}"))
            })?;
            let owner = value
                .get(1)
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| {
                    AuthorityError::Persistence("Review command has no Change identity".into())
                })?;
            if owner == id.as_str() {
                commands.insert(command.clone());
            }
        }
        self.drafts.remove(id);
        self.submitted.remove(id);
        self.commands
            .retain(|command, _| !commands.contains(command));
        Ok(())
    }
}

pub(super) fn draft_for_facts(
    draft: Option<ReviewDraft>,
    stage: Stage,
    candidate_basis: Option<String>,
    revision: Revision,
    accept_locked: bool,
) -> Result<Option<ReviewDraft>, String> {
    if draft.as_ref().is_some_and(|saved| {
        stage != Stage::Ready || candidate_basis.as_deref() == Some(saved.candidate_basis.as_str())
    }) {
        return Ok(draft);
    }
    if stage != Stage::Ready || accept_locked {
        return Ok(None);
    }
    Ok(Some(ReviewDraft {
        candidate_basis: candidate_basis.ok_or("Ready Candidate is missing")?,
        revision,
        draft_version: comments_version(&ReviewComments::default()),
        comments: ReviewComments::default(),
    }))
}

impl AuthorityStore {
    pub fn review_draft(
        &self,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<Option<ReviewDraft>, String> {
        let change = self.changes.get(id).ok_or("Change is missing")?;
        if &change.project_id != project {
            return Err("Review requires the selected Change".into());
        }
        draft_for_facts(
            self.reviews.drafts.get(id).cloned(),
            change.stage,
            change.candidate_basis.clone(),
            change.review_revision,
            self.review_edit_locked(id),
        )
        .map(|draft| {
            draft.map(|mut draft| {
                draft.draft_version = comments_version(&draft.comments);
                draft
            })
        })
    }

    fn reviewable_change(
        &self,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<&ChangeRecord, String> {
        let change = self.changes.get(id).ok_or("Change is missing")?;
        if &change.project_id != project || change.stage != Stage::Ready {
            return Err("Review requires the selected Ready Change".into());
        }
        if self.review_edit_locked(id) {
            return Err("Cannot edit review during Accept".into());
        }
        Ok(change)
    }

    fn review_edit_locked(&self, id: &ChangeId) -> bool {
        self.accept_progress
            .get(id)
            .is_some_and(|progress| !progress.failed)
    }

    pub fn save_review_draft(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        candidate: &str,
        expected_draft_version: Revision,
        mut comments: ReviewComments,
        command: CommandId,
    ) -> Result<ReviewDraft, ErrorInput> {
        self.ensure_change_mutable(
            id,
            crate::authority::cleanup::OrdinaryMutationOperation::Review,
        )
        .map_err(ErrorInput::from)?;
        let payload =
            serde_json::to_string(&(project, id, candidate, expected_draft_version, &comments))
                .map_err(|error| ErrorInput::message(error.to_string()))?;
        if let Some((original, result)) = self.reviews.commands.get(&command) {
            return if original == &payload {
                Ok(result.clone())
            } else {
                Err(ErrorInput::message("Review command payload changed"))
            };
        }
        let change = self
            .reviewable_change(project, id)
            .map_err(ErrorInput::message)?;
        if change.candidate_basis.as_deref() != Some(candidate) {
            return Err(ErrorInput::message(
                "Review is stale; reload the exact Candidate before saving",
            ));
        }
        if let Some(stored) = self
            .reviews
            .drafts
            .get(id)
            .filter(|draft| draft.candidate_basis == candidate)
        {
            if comments_version(&stored.comments) != expected_draft_version {
                return Err(ErrorInput::message(
                    "Review draft changed since it was read; reload before saving",
                ));
            }
        }
        let mut ids = BTreeSet::new();
        if comments.observations.len() > 256 {
            return Err("Too many preview observations".into());
        }
        for point in &comments.observations {
            if point.id.trim().is_empty()
                || point.id.len() > 128
                || !ids.insert(&point.id)
                || point.comment.trim().is_empty()
                || point.comment.len() > 16384
                || point.scene.trim().is_empty()
                || point.scene.len() > 2048
                || !change
                    .requirements
                    .iter()
                    .any(|r| r.id.as_str() == point.requirement)
            {
                return Err("Invalid preview observation for this Candidate".into());
            }
            if let Some(version) = &point.original {
                let linked = change.delivery.as_ref().is_some_and(|d| {
                    d.project(id).iter().zip(&d.requirements).any(|(r, req)| {
                        r.id.as_str() == point.requirement && req.versions.contains(version)
                    })
                });
                if !linked {
                    return Err("The original is outside this requirement".into());
                }
            }
        }
        comments.overall = comments.overall.trim().to_string();
        comments.requirements = comments
            .requirements
            .into_iter()
            .filter_map(|(key, value)| {
                (!value.trim().is_empty()).then(|| (key, value.trim().to_string()))
            })
            .collect();
        if comments
            .requirements
            .keys()
            .any(|key| !change.requirements.iter().any(|r| r.id.as_str() == key))
        {
            return Err(ErrorInput::message(
                "Review refers to a Requirement outside this Candidate",
            ));
        }
        let change = self.changes.get_mut(id).expect("checked Change");
        let draft = ReviewDraft {
            candidate_basis: candidate.into(),
            revision: change.review_revision,
            draft_version: comments_version(&comments),
            comments,
        };
        self.reviews.drafts.insert(id.clone(), draft.clone());
        self.reviews
            .commands
            .insert(command, (payload, draft.clone()));
        Ok(draft)
    }

    pub fn has_pending_review(&self, id: &ChangeId) -> bool {
        self.reviews
            .drafts
            .get(id)
            .is_some_and(|draft| !draft.comments.is_empty())
    }

    pub fn latest_rework_review(&self, id: &ChangeId) -> Option<&ReviewDraft> {
        self.rework_reviews(id).last()
    }

    pub(crate) fn set_latest_rework_review_for_summary(
        &mut self,
        id: ChangeId,
        draft: ReviewDraft,
    ) {
        self.reviews.submitted.insert(id, vec![draft]);
    }

    pub(crate) fn rework_reviews(&self, id: &ChangeId) -> &[ReviewDraft] {
        self.reviews
            .submitted
            .get(id)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub(super) fn submit_review_for_rework(&mut self, id: &ChangeId) {
        let draft = self.changes.get(id).and_then(|change| {
            change.candidate_basis.as_ref().map(|basis| {
                if self
                    .reviews
                    .drafts
                    .get(id)
                    .is_some_and(|draft| &draft.candidate_basis == basis)
                {
                    return self
                        .reviews
                        .drafts
                        .remove(id)
                        .expect("verified Candidate draft");
                }
                ReviewDraft {
                    candidate_basis: basis.clone(),
                    revision: change.review_revision,
                    draft_version: comments_version(&ReviewComments::default()),
                    comments: ReviewComments::default(),
                }
            })
        });
        if let Some(draft) = draft {
            self.reviews
                .submitted
                .entry(id.clone())
                .or_default()
                .push(draft);
        }
    }
}

#[cfg(test)]
mod tests;
