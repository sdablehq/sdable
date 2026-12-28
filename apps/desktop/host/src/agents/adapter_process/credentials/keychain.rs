use crate::control_plane::blocking;
use sdable_core::error::ErrorInput;
use security_framework::passwords::{
    PasswordOptions, delete_generic_password, generic_password, set_generic_password,
};
use security_framework_sys::base::errSecItemNotFound;

fn decode(data: &[u8]) -> Result<String, ErrorInput> {
    let key =
        std::str::from_utf8(data).map_err(|_| "Invalid API key encoding in system Keychain")?;
    if key.trim().is_empty() || key.contains(['\0', '\r', '\n']) {
        return Err("Invalid API key in system Keychain".into());
    }
    Ok(key.to_owned())
}

#[derive(Clone)]
pub(super) struct Item {
    service: String,
    account: String,
}

impl Item {
    pub(super) fn new(service: &str, account: &str) -> Self {
        Self {
            service: service.to_owned(),
            account: account.to_owned(),
        }
    }

    pub(super) async fn save(self, key: &str) -> Result<(), ErrorInput> {
        #[cfg(feature = "native-acceptance-test-support")]
        if let Some(path) = super::TEST_SECURITY.get() {
            return probe(path, "add-generic-password", key).await.map(|_| ());
        }
        // The security(1) password prompt can silently truncate long keys.
        let bytes = key.as_bytes().to_owned();
        blocking::run("system Keychain write", move || {
            set_generic_password(&self.service, &self.account, &bytes).map_err(ErrorInput::source)
        })
        .await
    }

    pub(super) async fn read(self) -> Result<Option<String>, ErrorInput> {
        #[cfg(feature = "native-acceptance-test-support")]
        if let Some(path) = super::TEST_SECURITY.get() {
            return probe(path, "find-generic-password", "").await;
        }
        blocking::run("system Keychain read", move || {
            let options = PasswordOptions::new_generic_password(&self.service, &self.account);
            let data = match generic_password(options) {
                Ok(data) => data,
                Err(error) if error.code() == errSecItemNotFound => return Ok(None),
                Err(error) => return Err(ErrorInput::source(error)),
            };
            decode(&data).map(Some)
        })
        .await
    }

    pub(super) async fn remove(self) -> Result<(), ErrorInput> {
        #[cfg(feature = "native-acceptance-test-support")]
        if let Some(path) = super::TEST_SECURITY.get() {
            return probe(path, "delete-generic-password", "").await.map(|_| ());
        }
        blocking::run(
            "system Keychain removal",
            move || match delete_generic_password(&self.service, &self.account) {
                Ok(()) => Ok(()),
                Err(error) if error.code() == errSecItemNotFound => Ok(()),
                Err(error) => Err(ErrorInput::source(error)),
            },
        )
        .await
    }
}

#[cfg(feature = "native-acceptance-test-support")]
async fn probe(
    path: &std::path::Path,
    action: &str,
    key: &str,
) -> Result<Option<String>, ErrorInput> {
    let mut command = std::process::Command::new(path);
    command.arg(action);
    let output = crate::control_plane::process::credential_output(
        command,
        Some(key.as_bytes().to_owned()),
        std::time::Duration::from_secs(30),
    )
    .await?;
    if output.status.code() == Some(44) && action == "find-generic-password" {
        return Ok(None);
    }
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        let message = if key.is_empty() {
            detail.into_owned()
        } else {
            detail.replace(key, "[redacted]")
        };
        return Err(ErrorInput::message(message));
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    Ok((!text.is_empty()).then_some(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keychain_rejects_invalid_stored_content_without_echoing_it() {
        assert_eq!(decode(b" fixture ").unwrap(), " fixture ");
        for invalid in [
            b"".as_slice(),
            b"\n",
            b"fixture\nother\n",
            b"fixture\0",
            b"fixture\xff",
        ] {
            assert!(!format!("{:?}", decode(invalid).unwrap_err()).contains("fixture"));
        }
    }

    #[tokio::test]
    #[ignore = "writes and removes an isolated item in the real macOS login Keychain"]
    async fn real_keychain_api_key_round_trip() {
        let service = format!(
            "{}.probe.{}",
            super::super::credential_service().unwrap(),
            uuid::Uuid::new_v4()
        );
        let item = Item::new(&service, "codex");
        assert!(item.clone().read().await.unwrap().is_none());
        struct Cleanup(String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = delete_generic_password(&self.0, "codex");
            }
        }
        let _cleanup = Cleanup(service);
        let short = format!("fake-{}", uuid::Uuid::new_v4());
        let long = format!("sk-proj-{}", "x".repeat(155));
        let large = "z".repeat(6900);
        for key in [&short, &long, &large, &long, &short] {
            item.clone().save(key).await.unwrap();
            let actual = item.clone().read().await.unwrap();
            assert!(actual.as_ref() == Some(key));
            println!("Verified {} bytes", key.len());
        }
        item.clone().remove().await.unwrap();
        assert!(item.clone().read().await.unwrap().is_none());
        item.remove().await.unwrap();
    }
}
