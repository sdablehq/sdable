use super::{
    AppResponse, AppUpdate, ErrorInput, ErrorScope, Update, UpdateSnapshot, publish_snapshot,
};
use sdable_core::error::ScopedError;
use std::{future::Future, panic::AssertUnwindSafe, sync::Mutex};
use tauri::{Manager, Runtime};
use tauri_plugin_updater::UpdaterExt;

#[derive(Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CheckStatus {
    pub(super) phase: String,
    pub(super) version: Option<String>,
    pub(super) notes: Option<String>,
    pub(super) error: Option<AppResponse>,
}

#[derive(Default)]
struct DiscoveryState {
    status: CheckStatus,
    candidate: Option<Update>,
}

#[derive(Default)]
pub(super) struct UpdateDiscovery {
    operation: tokio::sync::Mutex<()>,
    state: Mutex<DiscoveryState>,
}

impl UpdateDiscovery {
    pub(super) fn status(&self) -> Result<CheckStatus, ErrorInput> {
        Ok(self
            .state
            .lock()
            .map_err(|_| "update discovery lock poisoned")?
            .status
            .clone())
    }

    pub(super) fn candidate(&self) -> Result<Update, ErrorInput> {
        self.state
            .lock()
            .map_err(|_| "update discovery lock poisoned")?
            .candidate
            .clone()
            .ok_or_else(|| "Check for an available update before downloading".into())
    }

    fn replace(&self, status: CheckStatus, candidate: Option<Update>) -> Result<(), ErrorInput> {
        *self
            .state
            .lock()
            .map_err(|_| "update discovery lock poisoned")? = DiscoveryState { status, candidate };
        Ok(())
    }
}

const SCOPE: ErrorScope = ErrorScope::named("check_app_update");

impl UpdateDiscovery {
    async fn receive_check<T>(
        &self,
        work: impl Future<Output = Result<Option<Update>, ErrorInput>>,
        mut publish: impl FnMut(),
        snapshot: impl Fn() -> Result<T, ErrorInput>,
    ) -> Result<T, ScopedError> {
        let Ok(_operation) = self.operation.try_lock() else {
            return snapshot().map_err(|error| SCOPE.capture(error));
        };
        let mut admitted = false;
        let result = crate::response::unwind::future(
            "appUpdateCheck",
            AssertUnwindSafe(async {
                self.replace(
                    CheckStatus {
                        phase: "checking".into(),
                        ..Default::default()
                    },
                    None,
                )?;
                admitted = true;
                publish();
                let candidate = work.await?;
                self.replace(
                    CheckStatus {
                        phase: if candidate.is_some() {
                            "available"
                        } else {
                            "current"
                        }
                        .into(),
                        notes: candidate.as_ref().and_then(|update| update.body.clone()),
                        version: candidate.as_ref().map(|update| update.version.clone()),
                        error: None,
                    },
                    candidate,
                )?;
                publish();
                snapshot()
            }),
        )
        .await
        .map_err(ErrorInput::from)
        .and_then(std::convert::identity)
        .map_err(|error| SCOPE.capture(error));
        match result {
            Ok(snapshot) => Ok(snapshot),
            Err(mut primary) => {
                if admitted {
                    let handled = crate::response::unwind::sync(
                        "appUpdateCheckFailureSettlement",
                        AssertUnwindSafe(|| -> Result<(), ErrorInput> {
                            let failed = {
                                let mut state = self
                                    .state
                                    .lock()
                                    .map_err(|_| "update discovery lock poisoned")?;
                                if state.status.phase == "checking" {
                                    *state = DiscoveryState {
                                        status: CheckStatus {
                                            phase: "failed".into(),
                                            notes: None,
                                            error: Some(AppResponse::failure(
                                                super::OutputLocale::EnUs,
                                                primary.clone(),
                                            )),
                                            ..Default::default()
                                        },
                                        candidate: None,
                                    };
                                    true
                                } else {
                                    false
                                }
                            };
                            if failed {
                                publish();
                            }
                            Ok(())
                        }),
                    );
                    match handled {
                        Ok(Ok(())) => {}
                        Ok(Err(handling)) => primary.handling_failed(
                            ErrorScope::named("errorHandlingFailed").capture(handling),
                        ),
                        Err(handling) => primary.handling_failed(handling),
                    }
                }
                Err(primary)
            }
        }
    }
}

pub(super) async fn check<R: Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<UpdateSnapshot, ErrorInput> {
    let owner = app.state::<AppUpdate>();
    owner.require_enabled(SCOPE)?;
    owner
        .discovery
        .receive_check(
            async {
                let candidate = owner
                    .updater_builder(app.updater_builder())?
                    .build()
                    .map_err(ErrorInput::source)?
                    .check()
                    .await
                    .map_err(ErrorInput::source)?;
                if candidate.as_ref().is_some_and(|update| {
                    !owner
                        .environment
                        .permits_network_url(update.download_url.as_str())
                }) {
                    return Err(
                        "App update package source does not match the application environment"
                            .into(),
                    );
                }
                Ok(candidate)
            },
            || publish_snapshot(app),
            || owner.snapshot(),
        )
        .await
        .map_err(ErrorInput::from)
}

#[cfg(test)]
mod tests;
