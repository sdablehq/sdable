use sdable_core::error::{ErrorInput, OperationRejection, ScopedError};

#[derive(Debug)]
pub(crate) struct ResourceClosing(&'static str);

impl ResourceClosing {
    pub(crate) fn interrupted(owner: &'static str) -> ErrorInput {
        ErrorInput::source(OperationRejection::from_source(Self(owner)))
    }

    pub(crate) fn in_input(error: &ErrorInput) -> bool {
        error.is_rejection() && error.find_source::<Self>().is_some()
    }

    pub(crate) fn in_scoped(error: &ScopedError) -> bool {
        Self::in_input(&ErrorInput::from(error.clone()))
    }
}

impl std::fmt::Display for ResourceClosing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} closed while the admitted operation was in progress",
            self.0
        )
    }
}
impl std::error::Error for ResourceClosing {}
