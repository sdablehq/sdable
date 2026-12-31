use crate::control_plane::blocking;
use sdable_core::error::ErrorInput;
use security_framework::passwords::{
    PasswordOptions, delete_generic_password, generic_password, set_generic_password,
};
use security_framework_sys::base::errSecItemNotFound;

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
        // The security(1) password prompt can silently truncate long keys.
        let bytes = key.as_bytes().to_owned();
        blocking::run("system Keychain write", move || {
            set_generic_password(&self.service, &self.account, &bytes).map_err(ErrorInput::source)
        })
        .await
    }

    pub(super) async fn read(self) -> Result<Option<String>, ErrorInput> {
        blocking::run("system Keychain read", move || {
            let options = PasswordOptions::new_generic_password(&self.service, &self.account);
            let data = match generic_password(options) {
                Ok(data) => data,
                Err(error) if error.code() == errSecItemNotFound => return Ok(None),
                Err(error) => return Err(ErrorInput::source(error)),
            };
            let key = String::from_utf8(data)
                .map_err(|_| "Invalid API key encoding in system Keychain")?;
            Ok((!key.trim().is_empty()).then_some(key))
        })
        .await
    }

    pub(super) async fn remove(self) -> Result<(), ErrorInput> {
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
