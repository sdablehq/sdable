use super::*;
use crate::work_round::RoundStore;

pub(crate) trait DomainRecords: Clone + Default {
    const TABLES: &'static [&'static str];

    fn encode_into(
        &self,
        rows: &mut Rows,
        project: &ProjectId,
        selection: &RecordSelection,
    ) -> Result<(), ErrorInput>;
    fn decode_row(&mut self, project: &ProjectId, row: &Row) -> Result<(), ErrorInput>;

    fn gate_results(&self) -> Option<&[CandidateGateResult]> {
        None
    }
    fn set_gate_results(&mut self, _results: Vec<CandidateGateResult>) {}
}
use super::records::{Row, Rows, add, owner, parse};
use crate::{candidate::CandidateCommandOutcome, evidence::Outcome};

impl DomainRecords for ActionStore {
    const TABLES: &'static [&'static str] = &[
        "work_actions",
        "work_round_submissions",
        "work_pending_commits",
    ];

    fn encode_into(
        &self,
        rows: &mut Rows,
        project: &ProjectId,
        scope: &RecordSelection,
    ) -> Result<(), ErrorInput> {
        for (key, action) in &self.executions {
            action.validate().map_err(ErrorInput::message)?;
            if key != &action.id {
                return Err("Action key mismatch".into());
            }
            owner(
                project,
                &action.project_id,
                action.change_id.as_ref(),
                scope,
                Some(key),
            )?;
            add(
                rows,
                "work_actions",
                key.as_str(),
                action.change_id.as_ref(),
                Some(key),
                action,
            )?;
        }
        for (key, commit) in &self.pending_commits {
            commit.validate().map_err(ErrorInput::source)?;
            let action = &commit.execution;
            if key != &action.id {
                return Err("Pending Action key mismatch".into());
            }
            owner(
                project,
                &action.project_id,
                action.change_id.as_ref(),
                scope,
                Some(key),
            )?;
            if self.executions.get(key).is_some_and(|current| {
                current.project_id != action.project_id
                    || current.change_id != action.change_id
                    || current.kind != action.kind
            }) {
                return Err("Pending Action ownership changed".into());
            }
            add(
                rows,
                "work_pending_commits",
                key.as_str(),
                action.change_id.as_ref(),
                Some(key),
                commit,
            )?;
        }
        for (key, request) in &self.submissions {
            if key != &request.request_id {
                return Err("Ready request key mismatch".into());
            }
            let action = self
                .executions
                .get(&request.execution_id)
                .ok_or("Ready request has no owning Action")?;
            add(
                rows,
                "work_round_submissions",
                key,
                action.change_id.as_ref(),
                Some(&action.id),
                request,
            )?;
        }
        for row in rows.values_mut().filter(|row| {
            matches!(
                row.table,
                "work_actions" | "work_round_submissions" | "work_pending_commits"
            )
        }) {
            let id = crate::action::ActionExecutionId::from(
                row.action.clone().ok_or("Action row lacks its identity")?,
            );
            let action = if row.table == "work_pending_commits" {
                &self
                    .pending_commits
                    .get(&id)
                    .ok_or("Pending Action disappeared")?
                    .execution
            } else {
                self.executions
                    .get(&id)
                    .ok_or("Action receipt has no object")?
            };
            row.session = action.session_id.as_ref().map(|id| id.as_str().to_string());
            if let RecordSelection::Session(session) = scope {
                if action.session_id.as_ref() != Some(session) {
                    return Err("Action belongs to another Session".into());
                }
            }
        }
        Ok(())
    }

    fn decode_row(&mut self, _project: &ProjectId, row: &Row) -> Result<(), ErrorInput> {
        match row.table {
            "work_actions" => {
                self.executions
                    .insert(row.key.clone().into(), parse(&row.json)?);
            }
            "work_ready_requests" | "work_round_submissions" => {
                self.submissions.insert(row.key.clone(), parse(&row.json)?);
            }
            "work_pending_commits" => {
                self.pending_commits
                    .insert(row.key.clone().into(), parse(&row.json)?);
            }
            _ => return Err("Unexpected table for domain record".into()),
        }
        Ok(())
    }
}

impl DomainRecords for RoundStore {
    const TABLES: &'static [&'static str] = &["work_rounds", "work_round_handoffs"];

    fn encode_into(
        &self,
        rows: &mut Rows,
        _project: &ProjectId,
        scope: &RecordSelection,
    ) -> Result<(), ErrorInput> {
        for (key, round) in &self.rounds {
            if key != &round.round_id {
                return Err("Work round key mismatch".into());
            }
            if matches!(scope, RecordSelection::Action(_))
                || matches!(scope, RecordSelection::Change(change) if change != &round.change_id)
            {
                return Err("WorkRound is outside its loaded scope".into());
            }
            add(
                rows,
                "work_rounds",
                key,
                Some(&round.change_id),
                None,
                round,
            )?;
            rows.get_mut(&("work_rounds", key.clone()))
                .expect("inserted round")
                .session = Some(round.worker_session_id.as_str().into());
        }
        for (key, handoff) in &self.handoffs {
            if key != &handoff.handoff_id {
                return Err("Round handoff key mismatch".into());
            }
            if matches!(scope, RecordSelection::Action(_))
                || matches!(scope, RecordSelection::Change(change) if change != &handoff.change_id)
            {
                return Err("Round handoff is outside its loaded scope".into());
            }
            add(
                rows,
                "work_round_handoffs",
                key,
                Some(&handoff.change_id),
                None,
                handoff,
            )?;
        }
        Ok(())
    }

    fn decode_row(&mut self, _project: &ProjectId, row: &Row) -> Result<(), ErrorInput> {
        match row.table {
            "work_rounds" => {
                self.rounds.insert(row.key.clone(), parse(&row.json)?);
            }
            "work_round_handoffs" => {
                self.handoffs.insert(row.key.clone(), parse(&row.json)?);
            }
            _ => return Err("Unexpected table for domain record".into()),
        }
        Ok(())
    }
}

impl DomainRecords for EvidenceStore {
    const TABLES: &'static [&'static str] = &[
        "work_evidence",
        "work_bindings",
        "work_reviews",
        "work_evidence_commands",
    ];

    fn encode_into(
        &self,
        rows: &mut Rows,
        project: &ProjectId,
        scope: &RecordSelection,
    ) -> Result<(), ErrorInput> {
        for (key, evidence) in &self.evidence {
            if key != &evidence.id {
                return Err("Evidence key mismatch".into());
            }
            owner(
                project,
                &evidence.project_id,
                Some(&evidence.change_id),
                scope,
                None,
            )?;
            if crate::evidence::resources::content_hash(evidence.kind, &evidence.content)
                .map_err(ErrorInput::source)?
                != evidence.content_hash
            {
                return Err("Evidence content hash mismatch".into());
            }
            add(
                rows,
                "work_evidence",
                key.as_str(),
                Some(&evidence.change_id),
                None,
                evidence,
            )?;
        }
        for (key, binding) in &self.bindings {
            if key != &binding.id {
                return Err("Binding key mismatch".into());
            }
            let evidence = self
                .evidence
                .get(&binding.evidence_id)
                .ok_or("Binding has no owning Evidence")?;
            add(
                rows,
                "work_bindings",
                key.as_str(),
                Some(&evidence.change_id),
                None,
                binding,
            )?;
        }
        for (key, review) in &self.reviews {
            if key != &review.session_id {
                return Err("Evidence review key mismatch".into());
            }
            owner(
                project,
                &review.input.project_id,
                Some(&review.input.change_id),
                scope,
                None,
            )?;
            for evidence in &review.input.evidence {
                if evidence.project_id != review.input.project_id
                    || evidence.change_id != review.input.change_id
                {
                    return Err("Review input contains foreign Evidence".into());
                }
            }
            add(
                rows,
                "work_reviews",
                key.as_str(),
                Some(&review.input.change_id),
                Some(&review.execution_id),
                review,
            )?;
        }
        if self.command_payloads.len() != self.command_outcomes.len()
            || self.command_scopes.len() != self.command_outcomes.len()
        {
            return Err("Evidence command requires its original payload, outcome and explicit ownership; offline conversion required".into());
        }
        for (key, outcome) in &self.command_outcomes {
            let payload = self
                .command_payloads
                .get(key)
                .ok_or("Evidence command payload missing")?;
            let (p, c) = self
                .command_scopes
                .get(key)
                .ok_or("Evidence command ownership missing")?;
            owner(project, p, Some(c), scope, None)?;
            check_evidence_outcome(self, outcome, p, c)?;
            add(
                rows,
                "work_evidence_commands",
                key,
                Some(c),
                None,
                &(payload, outcome, p, c),
            )?;
        }
        Ok(())
    }

    fn decode_row(&mut self, _project: &ProjectId, row: &Row) -> Result<(), ErrorInput> {
        match row.table {
            "work_evidence" => {
                self.evidence
                    .insert(row.key.clone().into(), parse(&row.json)?);
            }
            "work_bindings" => {
                self.bindings
                    .insert(row.key.clone().into(), parse(&row.json)?);
            }
            "work_reviews" => {
                self.reviews
                    .insert(row.key.clone().into(), parse(&row.json)?);
            }
            "work_evidence_commands" => {
                let (payload, outcome, p, c) =
                    parse::<(String, Outcome, ProjectId, ChangeId)>(&row.json)?;
                self.command_payloads.insert(row.key.clone(), payload);
                self.command_outcomes.insert(row.key.clone(), outcome);
                self.command_scopes.insert(row.key.clone(), (p, c));
            }
            _ => return Err("Unexpected table for domain record".into()),
        }
        Ok(())
    }
}

impl DomainRecords for CandidateStore {
    const TABLES: &'static [&'static str] = &["work_candidates", "work_candidate_commands"];

    fn encode_into(
        &self,
        rows: &mut Rows,
        project: &ProjectId,
        scope: &RecordSelection,
    ) -> Result<(), ErrorInput> {
        for (key, candidate) in &self.candidates {
            if key != &candidate.id {
                return Err("Candidate key mismatch".into());
            }
            owner(
                project,
                &candidate.project_id,
                Some(&candidate.change_id),
                scope,
                None,
            )?;
            add(
                rows,
                "work_candidates",
                key.as_str(),
                Some(&candidate.change_id),
                None,
                candidate,
            )?;
        }
        if self.command_payloads.len() != self.command_outcomes.len() {
            return Err("Candidate command payload/outcome mismatch".into());
        }
        for (key, outcome) in &self.command_outcomes {
            let payload = self
                .command_payloads
                .get(key)
                .ok_or("Candidate command payload missing")?;
            let CandidateCommandOutcome::Candidate(candidate) = outcome;
            owner(
                project,
                &candidate.project_id,
                Some(&candidate.change_id),
                scope,
                None,
            )?;
            add(
                rows,
                "work_candidate_commands",
                key,
                Some(&candidate.change_id),
                None,
                &(payload, outcome),
            )?;
        }
        Ok(())
    }

    fn decode_row(&mut self, _project: &ProjectId, row: &Row) -> Result<(), ErrorInput> {
        match row.table {
            "work_candidates" => {
                self.candidates
                    .insert(row.key.clone().into(), parse(&row.json)?);
            }
            "work_candidate_commands" => {
                let (payload, outcome) = parse::<(String, CandidateCommandOutcome)>(&row.json)?;
                self.command_payloads.insert(row.key.clone(), payload);
                self.command_outcomes.insert(row.key.clone(), outcome);
            }
            _ => return Err("Unexpected table for domain record".into()),
        }
        Ok(())
    }
}

impl DomainRecords for CandidateGateStore {
    const TABLES: &'static [&'static str] = &["work_gate_configuration"];

    fn encode_into(
        &self,
        rows: &mut Rows,
        project: &ProjectId,
        scope: &RecordSelection,
    ) -> Result<(), ErrorInput> {
        for (p, gate) in &self.gates {
            #[cfg(any(test, feature = "test-support"))]
            if matches!(scope, RecordSelection::Actions) {
                return Err("Gate configuration is outside Action-only scope".into());
            }
            if p != project {
                return Err("Gate configuration belongs to a different Project".into());
            }
            add(
                rows,
                "work_gate_configuration",
                p.as_str(),
                None,
                None,
                gate,
            )?;
        }
        for result in &self.results {
            owner(
                project,
                &result.project_id,
                Some(&result.change_id),
                scope,
                None,
            )?;
        }
        Ok(())
    }

    fn decode_row(&mut self, project: &ProjectId, row: &Row) -> Result<(), ErrorInput> {
        match row.table {
            "work_gate_configuration" => {
                self.gates.insert(project.clone(), parse(&row.json)?);
            }
            _ => return Err("Unexpected table for domain record".into()),
        }
        Ok(())
    }

    fn gate_results(&self) -> Option<&[CandidateGateResult]> {
        Some(&self.results)
    }

    fn set_gate_results(&mut self, results: Vec<CandidateGateResult>) {
        self.results = results;
    }
}

fn check_evidence_outcome(
    evidence: &EvidenceStore,
    outcome: &Outcome,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<(), ErrorInput> {
    let check = |record: &EvidenceRecord| -> Result<(), ErrorInput> {
        if &record.project_id == project && &record.change_id == change {
            Ok(())
        } else {
            Err("Evidence command outcome has different ownership".into())
        }
    };
    match outcome {
        Outcome::Layout10(original) => {
            check_evidence_outcome(evidence, &original.current(), project, change)?
        }
        Outcome::Submission(result) => {
            check(&result.evidence)?;
            if result
                .bindings
                .iter()
                .any(|binding| binding.evidence_id != result.evidence.id)
            {
                return Err("Submission receipt contains foreign bindings".into());
            }
        }
        Outcome::Evidence(record) => check(record)?,
        Outcome::Batch(records) => {
            for record in records {
                check(record)?;
            }
        }
        Outcome::Bindings(bindings) => {
            for binding in bindings {
                check(
                    evidence
                        .evidence
                        .get(&binding.evidence_id)
                        .ok_or("Binding receipt has no owning Evidence")?,
                )?;
            }
        }
    }
    Ok(())
}
