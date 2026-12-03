#[cfg(test)]
use super::CONVERSATION_SCHEMA_VERSION;
#[cfg(test)]
use super::persistence;
#[cfg(test)]
use crate::session::SessionError;
#[cfg(test)]
use rusqlite::Connection;

#[cfg(test)]
pub(super) fn initialize_schema(connection: &Connection) -> Result<(), SessionError> {
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(persistence)?;
    if version > CONVERSATION_SCHEMA_VERSION {
        return Err(SessionError::Persistence(format!(
            "Conversation Store schema {version} is newer than supported schema {CONVERSATION_SCHEMA_VERSION}"
        )));
    }
    if version == CONVERSATION_SCHEMA_VERSION {
        return Ok(());
    }
    if version != 0 {
        return Err(SessionError::Persistence(format!(
            "Conversation Store schema {version} requires explicit Project storage upgrade"
        )));
    }
    connection
        .execute_batch(&format!(
            "{}\n{}\n{}\n{}",
            include_str!("current_schema.sql"),
            include_str!("interaction.sql"),
            include_str!("native_source.sql"),
            include_str!("provider_duration.sql")
        ))
        .map_err(persistence)
}
