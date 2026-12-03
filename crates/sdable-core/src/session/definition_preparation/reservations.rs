use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinitionPreparationReservation {
    pub preparation: DefinitionPreparation,
    pub expected: Option<DefinitionPreparation>,
    pub completed: bool,
    pub(crate) sequence: i64,
}

impl SessionStore {
    pub(in crate::session) fn load_preparation_reservations(
        &mut self,
        db: &rusqlite::Connection,
    ) -> Result<(), SessionError> {
        use super::super::sqlite::persistence;
        let mut query = db.prepare(
            "SELECT turn_id,request_id,preparation_json,expected_json,completed,sequence
             FROM definition_preparation_reservations WHERE session_id=?1",
        ).map_err(persistence)?;
        for session in self.sessions.keys() {
            let mut rows = query.query([session.as_str()]).map_err(persistence)?;
            while let Some(row) = rows.next().map_err(persistence)? {
                let turn: String = row.get(0).map_err(persistence)?;
                let request: String = row.get(1).map_err(persistence)?;
                let raw: String = row.get(2).map_err(persistence)?;
                let preparation: DefinitionPreparation =
                    serde_json::from_str(&raw).map_err(persistence)?;
                if preparation.turn_id.as_str() != turn
                    || preparation.request_id.as_deref() != Some(request.as_str())
                    || preparation.revision_basis.is_none()
                {
                    return Err(persistence(
                        "Preparation reservation has inconsistent identity",
                    ));
                }
                let expected: String = row.get(3).map_err(persistence)?;
                self.definition_preparation_reservations.insert(
                    (session.clone(), TurnId::from(turn), request),
                    DefinitionPreparationReservation {
                        preparation,
                        expected: serde_json::from_str(&expected).map_err(persistence)?,
                        completed: row.get(4).map_err(persistence)?,
                        sequence: row.get(5).map_err(persistence)?,
                    },
                );
            }
        }
        Ok(())
    }
    pub(in crate::session) fn validate_preparation_reservations(
        &self,
        db: &rusqlite::Connection,
    ) -> Result<(), SessionError> {
        let mut actual = Self::default();
        actual.sessions.clone_from(&self.sessions);
        actual.load_preparation_reservations(db)?;
        if actual.definition_preparation_reservations != self.definition_preparation_reservations {
            return Err(super::super::sqlite::persistence(
                "Preparation reservations changed before transaction",
            ));
        }
        Ok(())
    }
    pub(in crate::session) fn persist_preparation_reservations(
        &self,
        tx: &rusqlite::Connection,
        previous: &Self,
    ) -> Result<(), SessionError> {
        for (key, prior) in &previous.definition_preparation_reservations {
            if !self.sessions.contains_key(&key.0) {
                continue;
            }
            let next = self
                .definition_preparation_reservations
                .get(key)
                .ok_or_else(|| {
                    super::super::sqlite::persistence("Preparation reservation cannot be deleted")
                })?;
            if next.preparation != prior.preparation
                || next.expected != prior.expected
                || next.sequence != prior.sequence
                || (prior.completed && !next.completed)
            {
                return Err(super::super::sqlite::persistence(
                    "Preparation reservation identity is immutable",
                ));
            }
            if next.completed != prior.completed {
                let count = tx.execute(
                    "UPDATE definition_preparation_reservations SET completed=1
                     WHERE session_id=?1 AND turn_id=?2 AND request_id=?3 AND completed=0",
                    (key.0.as_str(), key.1.as_str(), &key.2),
                ).map_err(super::super::sqlite::persistence)?;
                if count != 1 {
                    return Err(super::super::sqlite::persistence(
                        "Preparation reservation completion changed",
                    ));
                }
            }
        }
        for (key, value) in &self.definition_preparation_reservations {
            if previous
                .definition_preparation_reservations
                .contains_key(key)
            {
                continue;
            }
            if value.completed {
                return Err(super::super::sqlite::persistence(
                    "Preparation must be reserved before completion",
                ));
            }
            let raw = serde_json::to_string(&value.preparation)
                .map_err(super::super::sqlite::persistence)?;
            let expected = serde_json::to_string(&value.expected)
                .map_err(super::super::sqlite::persistence)?;
            tx.execute("INSERT INTO definition_preparation_reservations(session_id,turn_id,request_id,preparation_json,expected_json,completed,sequence) VALUES(?1,?2,?3,?4,?5,0,?6)", (key.0.as_str(),key.1.as_str(),&key.2,raw,expected,value.sequence)).map_err(super::super::sqlite::persistence)?;
        }
        Ok(())
    }
    pub fn definition_revision_preparation_reservation(
        &self,
        session: &SessionId,
        turn: &TurnId,
        request_id: &str,
    ) -> Result<Option<DefinitionPreparationReservation>, SessionError> {
        if !self
            .turns
            .get(turn)
            .is_some_and(|owner| &owner.session_id == session)
            || request_id.trim().is_empty()
        {
            return Err(SessionError::InvalidSessionTransition
                .with_cause("Preparation request does not belong to this Session and Turn"));
        }
        let value = self.definition_preparation_reservations.get(&(
            session.clone(),
            turn.clone(),
            request_id.to_owned(),
        ));
        Ok(value.cloned())
    }
    pub fn reserve_definition_revision_preparation(
        &mut self,
        session: &SessionId,
        turn: &TurnId,
        preparation: DefinitionPreparation,
        expected: Option<&DefinitionPreparation>,
    ) -> Result<DefinitionPreparationReservation, SessionError> {
        let basis = preparation
            .validate_revision()
            .map_err(|error| SessionError::InvalidSessionTransition.with_cause(error))?;
        if self.sessions.get(session).and_then(AgentSession::change_id) != Some(&basis.change_id) {
            return Err(SessionError::InvalidSessionTransition);
        }
        let request = preparation
            .request_id
            .as_deref()
            .filter(|id| !id.trim().is_empty())
            .ok_or(SessionError::InvalidSessionTransition)?;
        if &preparation.turn_id != turn
            || preparation.material_commit.trim().is_empty()
            || preparation
                .source_ref
                .as_deref()
                .is_none_or(|value| value.trim().is_empty())
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        if let Some(prior) = self.definition_revision_preparation_reservation(session, turn, request)? {
            if prior.preparation != preparation
                || prior.expected.as_ref() != expected
            {
                return Err(SessionError::InvalidSessionTransition.with_cause(
                    "Preparation request already binds a different material or basis",
                ));
            }
            return Ok(prior);
        }
        if !self.turns.get(turn).is_some_and(|owner| &owner.session_id == session
            && owner.outcome.is_none() && owner.status != AgentTurnStatus::Cancelling)
            || self.definition_preparations.get(turn) != expected {
            return Err(SessionError::InvalidSessionTransition
                .with_cause("Preparation Turn or concurrent basis changed"));
        }
        let sequence = self
            .definition_preparation_reservations
            .iter()
            .filter(|((s, t, _), _)| s == session && t == turn)
            .map(|(_, v)| v.sequence)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(SessionError::InvalidSessionTransition)?;
        let value = DefinitionPreparationReservation {
            preparation: preparation.clone(),
            expected: expected.cloned(),
            completed: false,
            sequence,
        };
        self.definition_preparation_reservations.insert(
            (session.clone(), turn.clone(), request.to_owned()),
            value.clone(),
        );
        Ok(value)
    }

    pub(super) fn require_reservation(
        &self,
        session: &SessionId,
        turn: &TurnId,
        preparation: &DefinitionPreparation,
        expected: Option<&DefinitionPreparation>,
    ) -> Result<DefinitionPreparationReservation, SessionError> {
        let request = preparation
            .request_id
            .as_deref()
            .ok_or(SessionError::InvalidSessionTransition)?;
        let reservation = self
            .definition_revision_preparation_reservation(session, turn, request)?
            .ok_or_else(|| {
                SessionError::InvalidSessionTransition
                    .with_cause("Preparation request was not reserved")
            })?;
        if &reservation.preparation != preparation || reservation.expected.as_ref() != expected {
            return Err(SessionError::InvalidSessionTransition.with_cause(
                "Preparation material or expected basis differs from its reservation",
            ));
        }
        Ok(reservation)
    }
    pub(super) fn complete_reservation(
        &mut self,
        session: &SessionId,
        turn: &TurnId,
        request: &str,
    ) {
        self.definition_preparation_reservations
            .get_mut(&(session.clone(), turn.clone(), request.to_owned()))
            .expect("checked reservation")
            .completed = true;
    }
    pub(in crate::session) fn latest_preparation_pending(
        &self,
        session: &SessionId,
        turn: &TurnId,
    ) -> bool {
        self.definition_preparation_reservations
            .iter()
            .filter(|((s, t, _), _)| s == session && t == turn)
            .max_by_key(|(_, v)| v.sequence)
            .is_some_and(|(_, v)| !v.completed)
    }
    pub fn completed_definition_preparation_binding(
        &self,
        turn: &TurnId,
    ) -> Option<DefinitionPreparation> {
        self.definition_preparations.get(turn).cloned()
    }
}
