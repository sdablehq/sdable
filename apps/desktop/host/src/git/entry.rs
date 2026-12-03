use super::*;

impl Git {
    pub(crate) async fn execute<T: Send + 'static>(
        self: &Arc<Self>,
        label: &'static str,
        work: impl FnOnce(&GitSession) -> Result<T, ErrorInput> + Send + 'static,
    ) -> Result<T, ErrorInput> {
        self.session().execute(label, work).await
    }

    pub(crate) fn execute_sync<T>(
        self: &Arc<Self>,
        work: impl FnOnce(&GitSession) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.session().execute_sync(work)
    }
}

impl GitSession {
    pub(crate) async fn execute<T: Send + 'static>(
        &self,
        label: &'static str,
        work: impl FnOnce(&GitSession) -> Result<T, ErrorInput> + Send + 'static,
    ) -> Result<T, ErrorInput> {
        let session = self.clone();
        crate::control_plane::blocking::run(label, move || work(&session)).await
    }

    pub(crate) fn execute_sync<T>(
        &self,
        work: impl FnOnce(&GitSession) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        work(self)
    }
}

#[cfg(test)]
mod tests;
