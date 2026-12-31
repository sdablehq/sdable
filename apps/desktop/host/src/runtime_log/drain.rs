use sdable_core::error::{ErrorScope, ScopedError};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::PathBuf,
    sync::{Arc, Mutex},
    thread::JoinHandle,
};

pub(crate) struct Drain {
    handle: Option<JoinHandle<Result<(), ScopedError>>>,
    failure: Option<ScopedError>,
    context: Value,
    observed: Arc<Mutex<Option<ScopedError>>>,
}

impl Drain {
    #[expect(
        clippy::disallowed_methods,
        reason = "The Tilt Session retains this private Drain and receives the reader result before releasing its child and resource facts."
    )]
    pub(crate) fn start(reader: impl Read + Send + 'static, path: PathBuf, context: Value) -> Self {
        let association = context.clone();
        let observed = Arc::new(Mutex::new(None::<ScopedError>));
        let worker_observed = Arc::clone(&observed);
        let started = std::thread::Builder::new()
            .name("tilt-log-reader".into())
            .spawn(move || {
                let mut outcome = crate::response::unwind::sync(
                    "tiltLogReader",
                    std::panic::AssertUnwindSafe(|| {
                        consume(reader, path, &association, |error| {
                            super::host_diagnostics::record(error);
                            if let Ok(mut observed) = worker_observed.lock() {
                                *observed = Some(error.clone());
                            }
                        })
                    }),
                )
                .and_then(|result| result);
                if let Err(error) = outcome.as_mut() {
                    let prior = worker_observed
                        .lock()
                        .ok()
                        .and_then(|observed| observed.clone());
                    let new_observation = prior
                        .as_ref()
                        .is_none_or(|prior| prior.error_id() != error.error_id());
                    if let Some(mut primary) = prior
                        && primary.error_id() != error.error_id()
                    {
                        primary.handling_failed(error.clone());
                        *error = primary;
                    }
                    if !error.context.is_object() {
                        error.context = json!({});
                    }
                    error.context["reader"] = association;
                    if new_observation {
                        super::host_diagnostics::record(error);
                    }
                    if let Ok(mut observed) = worker_observed.lock() {
                        *observed = Some(error.clone());
                    }
                }
                outcome
            });
        match started {
            Ok(handle) => Self {
                handle: Some(handle),
                failure: None,
                context,
                observed,
            },
            Err(error) => {
                let mut failure = io_failure("spawn", error, &context);
                super::host_diagnostics::record(&mut failure);
                Self {
                    handle: None,
                    failure: Some(failure),
                    context,
                    observed,
                }
            }
        }
    }

    pub(crate) fn poll(&mut self) -> bool {
        if self
            .handle
            .as_ref()
            .is_some_and(|handle| !handle.is_finished())
        {
            return false;
        }
        if let Some(handle) = self.handle.take() {
            self.failure = match handle.join() {
                Ok(result) => result.err(),
                Err(payload) => {
                    let mut failure =
                        crate::response::unwind::panic_failure("tiltLogReaderResult", payload);
                    failure.context["reader"] = self.context.clone();
                    if let Some(mut primary) = self.failure() {
                        primary.handling_failed(failure);
                        failure = primary;
                    }
                    super::host_diagnostics::record(&mut failure);
                    Some(failure)
                }
            };
        }
        true
    }

    pub(crate) fn failure(&self) -> Option<ScopedError> {
        self.failure
            .clone()
            .or_else(|| self.observed.lock().ok().and_then(|error| error.clone()))
    }
}

fn io_failure(stage: &str, error: std::io::Error, context: &Value) -> ScopedError {
    let mut failure = ErrorScope::named("previewResourceManagementFailed").source(error);
    failure.context = json!({"operation":"tiltLogReader", "stage":stage, "reader":context});
    failure
}

fn consume(
    mut reader: impl Read,
    path: PathBuf,
    context: &Value,
    mut report: impl FnMut(&mut ScopedError),
) -> Result<(), ScopedError> {
    let opened = File::create(&path).map_err(|error| io_failure("create", error, context));
    let (mut file, mut primary) = match opened {
        Ok(file) => (Some(file), None),
        Err(error) => (None, Some(error)),
    };
    if let Some(error) = primary.as_mut() {
        report(error);
    }
    let mut size = 0usize;
    let mut bytes = [0u8; 8192];
    loop {
        let count = match reader.read(&mut bytes) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => {
                let error = io_failure("read", error, context);
                if let Some(primary) = primary.as_mut() {
                    primary.handling_failed(error);
                } else {
                    primary = Some(error);
                }
                if let Some(error) = primary.as_mut() {
                    report(error);
                }
                break;
            }
        };
        let saved = (|| -> std::io::Result<()> {
            if file.is_none() {
                return Ok(());
            }
            if size + count > 2 * 1024 * 1024 {
                fs::rename(&path, path.with_extension("log.1"))?;
                file = Some(File::create(&path)?);
                size = 0;
            }
            if let Some(file) = file.as_mut() {
                let started = std::time::Instant::now();
                file.write_all(&bytes[..count])?;
                super::WRITE.observe(count,started);
            }
            size += count;
            Ok(())
        })();
        if let Err(error) = saved {
            file.take();
            let mut error = io_failure("write", error, context);
            report(&mut error);
            primary = Some(error);
        }
    }
    primary.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests;
