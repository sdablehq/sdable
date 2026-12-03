use sdable_core::session::TurnId;

pub(in crate::commands) fn open_command(command: &str) -> String {
    format!("{command}:open-session")
}
pub(in crate::commands) fn turn_id(command: &str) -> TurnId {
    format!("turn:{command}:session-turn").into()
}
