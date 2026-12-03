#[cfg(any(test, feature = "test-support"))]
use super::records::Row;
use super::*;
use super::{domains::DomainRecords, records::Rows};

#[derive(Debug, Clone, Default)]
pub struct FixtureDomains {
    pub actions: ActionStore,
    pub rounds: crate::work_round::RoundStore,
    pub evidence: EvidenceStore,
    pub candidates: CandidateStore,
    pub gates: CandidateGateStore,
}

#[cfg(any(test, feature = "test-support"))]
impl FixtureDomains {
    pub(super) fn encoded(
        &self,
        project: &ProjectId,
        selection: &RecordSelection,
    ) -> Result<Rows, ErrorInput> {
        let mut rows = Rows::new();
        self.actions.encode_into(&mut rows, project, selection)?;
        self.rounds.encode_into(&mut rows, project, selection)?;
        self.evidence.encode_into(&mut rows, project, selection)?;
        self.candidates.encode_into(&mut rows, project, selection)?;
        self.gates.encode_into(&mut rows, project, selection)?;
        Ok(rows)
    }

    pub(super) fn decode_row(&mut self, project: &ProjectId, row: &Row) -> Result<(), ErrorInput> {
        if ActionStore::TABLES.contains(&row.table) || row.table == "work_ready_requests" {
            self.actions.decode_row(project, row)
        } else if crate::work_round::RoundStore::TABLES.contains(&row.table) {
            self.rounds.decode_row(project, row)
        } else if EvidenceStore::TABLES.contains(&row.table) {
            self.evidence.decode_row(project, row)
        } else if CandidateStore::TABLES.contains(&row.table) {
            self.candidates.decode_row(project, row)
        } else {
            self.gates.decode_row(project, row)
        }
    }
}

#[cfg(any(test, feature = "test-support"))]
impl FixtureDomains {
    pub fn review_facts(&self) -> crate::authority::ReviewFacts {
        crate::authority::ReviewFacts {
            actions: self.actions.clone(),
            evidence: self.evidence.clone(),
            rounds: self.rounds.clone(),
        }
    }

    pub fn successful_ready_candidate(
        &self,
        change: &crate::authority::ChangeRecord,
        authority: &crate::authority::AuthorityStore,
    ) -> Result<
        Option<(crate::action::ready_request::ReadyRequest, CandidateRecord)>,
        crate::rework_context::ReadySourceError,
    > {
        crate::rework_context::successful_ready_candidate(
            &self.actions,
            &self.candidates,
            change,
            authority,
        )
    }

    pub fn completed_review_for_input(
        &self,
        change: &crate::authority::ChangeRecord,
        input: &crate::evidence::review::ReviewInput,
    ) -> Result<Option<&EvidenceReview>, crate::error::ScopedError> {
        ReviewSelection::new(&self.actions, &self.evidence, &self.candidates)
            .completed_review_for_input(change, input)
    }

    pub fn read_recorded_projection(
        &self,
        runtime: &crate::change_runtime::ChangeRuntime,
        authority: &crate::authority::AuthorityStore,
    ) -> (
        crate::change_read_projection::ChangeReadProjection,
        Option<crate::error::ScopedError>,
    ) {
        ReviewSelection::new(&self.actions, &self.evidence, &self.candidates)
            .read_recorded_projection(runtime, authority, &self.gates)
    }

    pub fn read_projection(
        &self,
        runtime: &crate::change_runtime::ChangeRuntime,
        input: Option<&crate::evidence::review::ReviewInput>,
    ) -> Result<crate::change_read_projection::ChangeReadProjection, crate::error::ScopedError>
    {
        ReviewSelection::new(&self.actions, &self.evidence, &self.candidates).read_projection(
            runtime,
            input,
            &self.gates,
        )
    }
}
