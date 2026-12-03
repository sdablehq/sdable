use super::OpenSpecRuntimeError;

pub(super) fn validate_change_name(name: &str) -> Result<String, OpenSpecRuntimeError> {
    let name = name.trim();
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.chars().any(char::is_whitespace)
    {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "invalid OpenSpec Change name: {name}"
        )));
    }
    Ok(name.to_string())
}
