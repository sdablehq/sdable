use parking_lot::{ArcMutexGuard, Mutex, RawMutex};
use sdable_core::{
    ProjectId,
    error::{ErrorInput, ErrorScope, ScopedError},
};
use std::{
    ops::{Deref, DerefMut},
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};

#[derive(Debug)]
pub(crate) struct ProjectLifecycle(AtomicU8);
impl ProjectLifecycle {
    pub(crate) fn preparing() -> Arc<Self> {
        Arc::new(Self(AtomicU8::new(0)))
    }
    #[cfg(any(test, feature = "definition-command-test-support"))]
    pub(crate) fn active_for_test() -> Arc<Self> {
        let lifecycle = Self::preparing();
        lifecycle.set("Active");
        lifecycle
    }
    pub(crate) fn phase(&self) -> &'static str {
        match self.0.load(Ordering::Acquire) {
            0 => "Preparing",
            1 => "Activating",
            2 => "Active",
            3 => "Quiescing",
            4 => "Closing",
            _ => "Inactive",
        }
    }
    pub(crate) fn set(&self, phase: &str) {
        self.0.store(
            match phase {
                "Preparing" => 0,
                "Activating" => 1,
                "Active" => 2,
                "Quiescing" => 3,
                "Closing" => 4,
                _ => 5,
            },
            Ordering::Release,
        );
    }
    pub(crate) fn is_active(&self) -> bool {
        self.phase() == "Active"
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ClosedProjectStorage(ScopedError);
#[derive(Debug, Clone)]
pub(crate) struct ProjectActivationUnavailable(ScopedError);
impl std::fmt::Display for ProjectActivationUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}
impl std::error::Error for ProjectActivationUnavailable {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}
impl std::fmt::Display for ClosedProjectStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}
impl std::error::Error for ClosedProjectStorage {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

struct Storage<T> {
    project: ProjectId,
    value: Option<T>,
    closed: Option<ClosedProjectStorage>,
    lifecycle: Option<Arc<ProjectLifecycle>>,
    activation_unavailable: ProjectActivationUnavailable,
}
impl<T> Storage<T> {
    fn retire(&mut self, reason: &str) -> Option<T> {
        if self.closed.is_none() {
            let mut error = ErrorScope::named("projectStorageClosed")
                .message("Project storage handle is closed");
            error.context =
                serde_json::json!({"projectId": self.project.as_str(), "retirementReason": reason});
            self.closed = Some(ClosedProjectStorage(error));
        }
        self.value.take()
    }
}
pub(crate) struct ProjectHandle<T>(Arc<Mutex<Storage<T>>>);
#[derive(Clone, Debug)]
pub(crate) struct ProjectContinuation {
    lifecycle: Arc<ProjectLifecycle>,
    alive: Arc<std::sync::atomic::AtomicBool>,
}
impl ProjectContinuation {
    #[cfg(any(test, feature = "definition-command-test-support"))]
    pub(crate) fn set_phase_for_test(&self, phase: &str) {
        self.lifecycle.set(phase);
    }
    pub(crate) fn is_active(&self) -> bool {
        self.alive.load(Ordering::Acquire) && self.lifecycle.is_active()
    }
    pub(crate) fn revoke(&self) {
        self.alive.store(false, Ordering::Release);
    }
}
impl<T> Clone for ProjectHandle<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T> ProjectHandle<T> {
    #[cfg(test)]
    pub(crate) fn new(project: &ProjectId, value: T) -> Self {
        Self(Arc::new(Mutex::new(Storage {
            project: project.clone(),
            value: Some(value),
            closed: None,
            lifecycle: None,
            activation_unavailable: Self::activation_error(project),
        })))
    }
    pub(crate) fn with_lifecycle(
        project: &ProjectId,
        value: T,
        lifecycle: Arc<ProjectLifecycle>,
    ) -> Self {
        Self(Arc::new(Mutex::new(Storage {
            project: project.clone(),
            value: Some(value),
            closed: None,
            lifecycle: Some(lifecycle),
            activation_unavailable: Self::activation_error(project),
        })))
    }
    fn activation_error(project: &ProjectId) -> ProjectActivationUnavailable {
        let mut error = ErrorScope::named("projectPreparation")
            .message("Project activation is not complete or recovery capability is invalid");
        error.context = serde_json::json!({"projectId": project.as_str()});
        ProjectActivationUnavailable(error)
    }
    pub(crate) fn check_available(&self) -> Result<(), ErrorInput> {
        let value = self.0.lock();
        if let Some(error) = &value.closed {
            return Err(ErrorInput::source(error.clone()));
        }
        if value
            .lifecycle
            .as_ref()
            .is_some_and(|phase| !phase.is_active())
        {
            return Err(ErrorInput::source(value.activation_unavailable.clone()));
        }
        Ok(())
    }
    pub(crate) fn check_recovery(
        &self,
        lifecycle: &Arc<ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        let value = self.0.lock();
        if let Some(error) = &value.closed {
            return Err(ErrorInput::source(error.clone()));
        }
        if !value.lifecycle.as_ref().is_some_and(|current| {
            Arc::ptr_eq(current, lifecycle)
                && matches!(
                    current.phase(),
                    "Activating" | "Active" | "Quiescing" | "Closing"
                )
        }) {
            return Err(ErrorInput::source(value.activation_unavailable.clone()));
        }
        Ok(())
    }
    pub(crate) fn check_continuation(
        &self,
        permit: &ProjectContinuation,
    ) -> Result<(), ErrorInput> {
        let value = self.0.lock();
        if let Some(error) = &value.closed {
            return Err(ErrorInput::source(error.clone()));
        }
        if !permit.alive.load(Ordering::Acquire)
            || !value.lifecycle.as_ref().is_some_and(|current| {
                Arc::ptr_eq(current, &permit.lifecycle)
                    && matches!(current.phase(), "Active" | "Quiescing" | "Closing")
            })
        {
            return Err(ErrorInput::source(value.activation_unavailable.clone()));
        }
        Ok(())
    }
    pub(crate) fn lock(&self) -> Result<ProjectGuard<T>, ErrorInput> {
        let value = self.0.lock_arc();
        if let Some(error) = &value.closed {
            return Err(ErrorInput::source(error.clone()));
        }
        if value
            .lifecycle
            .as_ref()
            .is_some_and(|phase| !phase.is_active())
        {
            return Err(ErrorInput::source(value.activation_unavailable.clone()));
        }
        Ok(ProjectGuard {
            value,
            business_admitted: true,
            acquired_at: std::time::Instant::now(),
        })
    }
    pub(crate) fn lock_recovery(
        &self,
        lifecycle: &Arc<ProjectLifecycle>,
    ) -> Result<ProjectGuard<T>, ErrorInput> {
        let value = self.0.lock_arc();
        if let Some(error) = &value.closed {
            return Err(ErrorInput::source(error.clone()));
        }
        if !value.lifecycle.as_ref().is_some_and(|current| {
            Arc::ptr_eq(current, lifecycle)
                && matches!(
                    current.phase(),
                    "Activating" | "Active" | "Quiescing" | "Closing"
                )
        }) {
            return Err(ErrorInput::source(value.activation_unavailable.clone()));
        }
        Ok(ProjectGuard {
            value,
            business_admitted: false,
            acquired_at: std::time::Instant::now(),
        })
    }
    pub(crate) fn lock_continuation(
        &self,
        permit: &ProjectContinuation,
    ) -> Result<ProjectGuard<T>, ErrorInput> {
        let value = self.0.lock_arc();
        if let Some(error) = &value.closed {
            return Err(ErrorInput::source(error.clone()));
        }
        if !permit.alive.load(Ordering::Acquire)
            || !value.lifecycle.as_ref().is_some_and(|current| {
                Arc::ptr_eq(current, &permit.lifecycle)
                    && matches!(current.phase(), "Active" | "Quiescing" | "Closing")
            })
        {
            return Err(ErrorInput::source(value.activation_unavailable.clone()));
        }
        Ok(ProjectGuard {
            value,
            business_admitted: false,
            acquired_at: std::time::Instant::now(),
        })
    }
    pub(crate) fn close(&self) {
        let retired = self.0.lock().retire("closed");
        drop(retired);
    }
    pub(crate) fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub(crate) fn available_to_business(&self) -> bool {
        self.0
            .lock()
            .lifecycle
            .as_ref()
            .is_none_or(|lifecycle| lifecycle.is_active())
    }
}
pub(crate) struct ProjectGuard<T> {
    value: ArcMutexGuard<RawMutex, Storage<T>>,
    business_admitted: bool,
    acquired_at: std::time::Instant,
}
impl<T> Deref for ProjectGuard<T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.value
            .value
            .as_ref()
            .expect("guard acquired open Project")
    }
}
impl<T> ProjectGuard<T> {
    pub(crate) fn continuation(&self) -> Result<ProjectContinuation, ErrorInput> {
        if !self.business_admitted {
            return Err(ErrorInput::source(
                self.value.activation_unavailable.clone(),
            ));
        }
        let lifecycle = self
            .value
            .lifecycle
            .as_ref()
            .ok_or_else(|| ErrorInput::source(self.value.activation_unavailable.clone()))?;
        Ok(ProjectContinuation {
            lifecycle: Arc::clone(lifecycle),
            alive: Arc::new(std::sync::atomic::AtomicBool::new(true)),
        })
    }
}
impl<T> DerefMut for ProjectGuard<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.value
            .value
            .as_mut()
            .expect("guard acquired open Project")
    }
}
impl<T> Drop for ProjectGuard<T> {
    fn drop(&mut self) {
        crate::runtime_log::storage_timing::project_guard(
            self.value.project.as_str(),
            std::any::type_name::<T>(),
            self.acquired_at.elapsed(),
        );
        if std::thread::panicking() {
            self.value.retire("panic");
        }
    }
}
#[cfg(test)]
mod tests;
