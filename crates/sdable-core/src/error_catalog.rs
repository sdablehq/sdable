use crate::diagnostics::{ErrorCode, ErrorDescriptor, ErrorInput, ScopedError};
use std::{collections::BTreeMap, error::Error, sync::LazyLock};

pub fn catalog() -> &'static BTreeMap<String, ErrorDescriptor> {
    static CATALOG: LazyLock<BTreeMap<String, ErrorDescriptor>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../../../contracts/errors/catalog.json"))
            .expect("validated error catalog")
    });
    &CATALOG
}

#[derive(Debug, Clone, Copy)]
pub struct ErrorScope(&'static str);

impl ErrorScope {
    pub const fn named(key: &'static str) -> Self {
        Self(key)
    }

    pub fn descriptor(self) -> &'static ErrorDescriptor {
        catalog().get(self.0).expect("declared error scope")
    }

    pub fn message(self, detail: impl Into<String>) -> ScopedError {
        self.descriptor().message(detail)
    }

    pub fn rejection(self, message: impl Into<String>) -> ScopedError {
        self.descriptor().rejection(message)
    }

    pub fn source(self, source: impl Error + Send + Sync + 'static) -> ScopedError {
        self.descriptor().source(source)
    }

    pub fn propagate(self, error: ScopedError) -> ScopedError {
        self.descriptor().propagate(error)
    }

    pub fn capture(self, error: impl Into<ErrorInput>) -> ScopedError {
        self.descriptor().capture(error)
    }
}

impl ScopedError {
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        let descriptor = catalog()
            .values()
            .find(|descriptor| descriptor.code == code);
        Self::with_descriptor(code, detail, descriptor)
    }
}
