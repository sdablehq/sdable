use sdable_core::configuration_storage::ConfigurationIdentity as Identity;
use sdable_core::configuration_storage::SqliteConfiguration;
use sdable_core::error::ErrorInput;
use sdable_core::managed_storage::Revision;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    ops::Deref,
    path::Path,
    sync::{Mutex, MutexGuard},
};

pub(crate) struct ConfigurationStore<T> {
    slot: Mutex<Slot<T>>,
}
struct Slot<T> {
    owner: Option<SqliteConfiguration<T>>,
    fallback: Option<T>,
    cached: Option<ConfigurationView<T>>,
    unavailable: Option<ErrorInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConfigurationView<T> {
    pub revision: Option<Revision>,
    #[serde(flatten)]
    pub data: T,
}
impl<T> Deref for ConfigurationView<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.data
    }
}
pub(crate) struct ConfigurationRead<'a, T> {
    slot: MutexGuard<'a, Slot<T>>,
    value: T,
    revision: Option<Revision>,
}
impl<T> ConfigurationStore<T>
where
    T: Clone + Serialize + DeserializeOwned,
{
    pub(crate) fn open(
        path: &Path,
        identity: Identity,
        validate: impl Fn(&T) -> Result<(), String> + Send + Sync + 'static,
    ) -> Result<Self, ErrorInput> {
        Self::open_with_retired(path, identity, validate, &[])
    }
    pub(crate) fn open_with_retired(
        path: &Path,
        identity: Identity,
        validate: impl Fn(&T) -> Result<(), String> + Send + Sync + 'static,
        retired_fields: &'static [&'static str],
    ) -> Result<Self, ErrorInput> {
        let owner = SqliteConfiguration::open_with_retired(path, identity, validate, retired_fields)
            .map_err(ErrorInput::from)?;
        Ok(Self {
            slot: Mutex::new(Slot {
                owner: Some(owner),
                fallback: None,
                cached: None,
                unavailable: None,
            }),
        })
    }
    #[cfg(test)]
    pub(crate) fn fixture(
        path: &Path,
        identity: Identity,
        initial: T,
        validate: impl Fn(&T) -> Result<(), String> + Send + Sync + 'static,
    ) -> Result<Self, ErrorInput> {
        if !path.exists() {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(ErrorInput::from)?;
            }
            let db = rusqlite::Connection::open(path).map_err(ErrorInput::from)?;
            sdable_core::configuration_storage::initialize_schema(&db).map_err(ErrorInput::from)?;
            sdable_core::configuration_storage::insert_initial(
                &db,
                &identity,
                &serde_json::to_value(initial).map_err(ErrorInput::from)?,
            )
            .map_err(ErrorInput::from)?;
        }
        Self::open(path, identity, validate)
    }
    pub(crate) fn unavailable(value: T, reason: ErrorInput) -> Self {
        Self {
            slot: Mutex::new(Slot {
                owner: None,
                fallback: Some(value),
                cached: None,
                unavailable: Some(reason),
            }),
        }
    }
    pub(crate) fn is_available(&self) -> bool {
        self.slot.lock().is_ok_and(|slot| slot.owner.is_some())
    }
    pub(crate) fn lock(&self) -> Result<ConfigurationRead<'_, T>, ErrorInput> {
        self.read(false)
    }
    pub(crate) fn verified(&self) -> Result<ConfigurationRead<'_, T>, ErrorInput> {
        self.read(true)
    }
    pub(crate) fn cached(&self) -> Result<ConfigurationRead<'_, T>, ErrorInput> {
        let mut slot = self.slot.lock().map_err(|_| "Configuration owner lock poisoned")?;
        let snapshot = match &slot.cached {
            Some(snapshot) => snapshot.clone(),
            None => {
                let owner = slot.owner.as_ref().ok_or_else(|| slot.unavailable_error())?;
                let saved = owner.verified_snapshot().map_err(ErrorInput::from)?;
                let snapshot = ConfigurationView { data: saved.value, revision: Some(saved.revision) };
                slot.cached = Some(snapshot.clone());
                snapshot
            }
        };
        Ok(ConfigurationRead { slot, value: snapshot.data, revision: snapshot.revision })
    }

    fn read(&self, verify: bool) -> Result<ConfigurationRead<'_, T>, ErrorInput> {
        let slot = self
            .slot
            .lock()
            .map_err(|_| "Configuration owner lock poisoned")?;
        let (value, revision) = match &slot.owner {
            Some(owner) => {
                let snapshot = if verify {
                    owner.verified_snapshot()
                } else {
                    owner.snapshot()
                }
                .map_err(ErrorInput::from)?;
                (snapshot.value, Some(snapshot.revision))
            }
            None if !verify => (
                slot.fallback
                    .as_ref()
                    .ok_or("Missing safe projection")?
                    .clone(),
                None,
            ),
            None => return Err(ErrorInput::from(slot.unavailable_error())),
        };
        Ok(ConfigurationRead {
            slot,
            value,
            revision,
        })
    }
    pub(crate) fn view(&self) -> Result<ConfigurationView<T>, ErrorInput> {
        Ok(self.lock()?.view())
    }
}
impl<T> Slot<T> {
    fn unavailable_error(&self) -> ErrorInput {
        self.unavailable
            .clone()
            .unwrap_or_else(|| "Storage is unavailable".into())
    }
}
impl<T> Deref for ConfigurationRead<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}
impl<T> ConfigurationRead<'_, T>
where
    T: Clone + Serialize + DeserializeOwned,
{
    pub(crate) fn revision(&self) -> Result<&Revision, ErrorInput> {
        self.revision
            .as_ref()
            .ok_or_else(|| self.slot.unavailable_error())
    }
    pub(crate) fn require_revision(&self, expected: &Revision) -> Result<(), ErrorInput> {
        if self.revision()? != expected {
            return Err(crate::agents::tool_rejection(
                "Configuration changed; reload before saving",
            ));
        }
        Ok(())
    }
    pub(crate) fn view(&self) -> ConfigurationView<T> {
        ConfigurationView {
            revision: self.revision.clone(),
            data: self.value.clone(),
        }
    }
    pub(crate) fn commit(&mut self, candidate: T) -> Result<(), ErrorInput> {
        let owner = self
            .slot
            .owner
            .as_ref()
            .ok_or_else(|| self.slot.unavailable_error())?;
        let next = owner
            .update(self.revision()?, |value| {
                *value = candidate;
                Ok(())
            })
            .map_err(ErrorInput::from)?;
        self.value = next.value;
        self.revision = Some(next.revision);
        if self.slot.cached.is_some() {
            self.slot.cached = Some(self.view());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) fn principle_fixture(
    path: &Path,
) -> ConfigurationStore<sdable_core::principle::PrincipleStore> {
    use sdable_core::principle::PrincipleStore;
    ConfigurationStore::fixture(
        path,
        PrincipleStore::global_storage_identity(),
        PrincipleStore::default(),
        PrincipleStore::validate_application_storage,
    )
    .unwrap()
}

#[cfg(test)]
pub(crate) fn fixture_envelope(path: &Path, identity: &Identity) -> serde_json::Value {
    let db =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let bytes: Vec<u8> = db
        .query_row(
            "SELECT envelope FROM configuration_values WHERE kind=?1",
            [&identity.kind],
            |row| row.get(0),
        )
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[cfg(test)]
pub(crate) fn replace_fixture_envelope(
    path: &Path,
    identity: &Identity,
    envelope: &serde_json::Value,
) {
    use sha2::{Digest, Sha256};
    let bytes = serde_json::to_vec(envelope).unwrap();
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let db = rusqlite::Connection::open(path).unwrap();
    assert_eq!(
        db.execute(
            "UPDATE configuration_values SET envelope=?1,checksum=?2 WHERE kind=?3",
            (&bytes, digest, &identity.kind)
        )
        .unwrap(),
        1
    );
}

#[cfg(test)]
pub(crate) fn fixture_value<T: DeserializeOwned>(path: &Path, identity: &Identity) -> T {
    let db =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let snapshot = sdable_core::configuration_storage::read_value(&db, identity).unwrap();
    serde_json::from_value(snapshot.value).unwrap()
}
