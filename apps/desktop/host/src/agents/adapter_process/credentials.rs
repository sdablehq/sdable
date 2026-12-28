use sdable_core::error::ErrorInput;

#[cfg(any(target_os = "macos", windows))]
fn credential_service() -> Result<&'static str, ErrorInput> {
    use crate::application_configuration::{ApplicationConfiguration, Environment};
    let configuration = ApplicationConfiguration::embedded()
        .map_err(|_| ErrorInput::message("Cannot determine credential environment".to_string()))?;
    Ok(match configuration.environment {
        Environment::Production => "com.sdable.harness.agent-api-key",
        Environment::Test => "com.sdable.harness.agent-api-key.test",
    })
}

#[cfg(windows)]
fn credential(adapter: &str) -> Result<credential_store::Entry, ErrorInput> {
    credential_store::Entry::new(credential_service()?, adapter).map_err(ErrorInput::source)
}

pub(crate) fn api_key_env_name(adapter: &str) -> Result<&'static str, ErrorInput> {
    match adapter {
        "codex" => Ok("OPENAI_API_KEY"),
        "claude" => Ok("ANTHROPIC_API_KEY"),
        "deepseek" => Ok("DEEPSEEK_API_KEY"),
        _ => Err(sdable_core::error::ErrorInput::message(format!(
            "{adapter} uses its native provider login flow"
        ))),
    }
}

#[cfg(target_os = "macos")]
mod keychain;

#[cfg(feature = "native-acceptance-test-support")]
pub(crate) static TEST_SECURITY: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

pub(crate) async fn store_agent_api_key(adapter: &str, api_key: &str) -> Result<(), ErrorInput> {
    api_key_env_name(adapter)?;
    if api_key.trim().is_empty() || api_key.contains(['\0', '\r', '\n']) {
        return Err("API key must be a single non-empty line".into());
    }
    #[cfg(target_os = "macos")]
    {
        keychain::Item::new(credential_service()?, adapter)
            .save(api_key)
            .await
    }
    #[cfg(windows)]
    {
        credential(adapter)?
            .store(api_key)
            .map_err(ErrorInput::source)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    Err("secure API key storage is unavailable".into())
}

pub(crate) async fn load_stored_api_key(adapter: &str) -> Result<Option<String>, ErrorInput> {
    api_key_env_name(adapter)?;
    #[cfg(target_os = "macos")]
    {
        keychain::Item::new(credential_service()?, adapter)
            .read()
            .await
    }
    #[cfg(windows)]
    {
        credential(adapter)?.read().map_err(ErrorInput::source)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    Ok(None)
}

pub(crate) async fn remove_stored_api_key(adapter: &str) -> Result<(), ErrorInput> {
    api_key_env_name(adapter)?;
    #[cfg(target_os = "macos")]
    {
        keychain::Item::new(credential_service()?, adapter)
            .remove()
            .await
    }
    #[cfg(windows)]
    {
        credential(adapter)?.remove().map_err(ErrorInput::source)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    Err("secure API key storage is unavailable".into())
}
