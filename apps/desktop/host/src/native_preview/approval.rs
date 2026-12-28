use sdable_core::error::ErrorInput;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// A confirmation authorizes exactly one connection. Keep the approved values
// borrowed and immutable until the provider has re-read the live policy.
// Deliberately neither Clone nor deserializable from an IPC payload.
pub(crate) struct ConnectionApproval<'a> {
    validate: Box<dyn Fn() -> Result<(), ErrorInput> + 'a>,
    closed: &'a AtomicBool,
    deadline: Instant,
    lease: &'a str,
    scope: &'a Value,
    manifest: &'a Value,
    change: &'a str,
}

pub(crate) struct VerifiedApproval<'a>(ConnectionApproval<'a>);

pub(crate) fn confirm_connection<'a>(
    app: &tauri::AppHandle,
    closed: &'a AtomicBool,
    lease: &'a str,
    scope: &'a Value,
    manifest: &'a Value,
    change: &'a str,
    validate: impl Fn() -> Result<(), ErrorInput> + 'a,
) -> Result<ConnectionApproval<'a>, ErrorInput> {
    let approval = ConnectionApproval {
        validate: Box::new(validate),
        closed,
        lease,
        scope,
        manifest,
        change,
        deadline: Instant::now() + Duration::from_secs(90),
    };
    approval.check()?;
    #[cfg(windows)]
    super::windows_consent::confirm_connection(
        app,
        closed,
        scope,
        change,
        &approval.validate,
        approval.deadline,
    )?;
    // macOS obtains its system grant from the driver when opening the session.
    #[cfg(not(windows))]
    let _ = app;
    approval.check()?;
    Ok(approval)
}

impl<'a> ConnectionApproval<'a> {
    fn check(&self) -> Result<(), ErrorInput> {
        if self.closed.load(Ordering::Acquire)
            || self.lease.is_empty()
            || Instant::now() >= self.deadline
        {
            return Err(crate::agents::tool_rejection(
                "Native Preview approval expired",
            ));
        }
        (self.validate)()
    }

    pub(crate) fn revalidate(
        self,
        scope: &Value,
        manifest: &Value,
    ) -> Result<VerifiedApproval<'a>, ErrorInput> {
        self.check()?;
        if self.scope != scope || self.manifest != manifest {
            return Err("Native scope changed during authorization; reconnect".into());
        }
        Ok(VerifiedApproval(self))
    }

    #[cfg(test)]
    pub(super) fn fixture(
        lease: &'a str,
        scope: &'a Value,
        manifest: &'a Value,
        change: &'a str,
    ) -> VerifiedApproval<'a> {
        static ACTIVE: AtomicBool = AtomicBool::new(false);
        VerifiedApproval(Self {
            validate: Box::new(|| Ok(())),
            closed: &ACTIVE,
            lease,
            scope,
            manifest,
            change,
            deadline: Instant::now() + Duration::from_secs(90),
        })
    }
}

impl<'a> VerifiedApproval<'a> {
    #[cfg(windows)]
    pub(super) fn lease(&self) -> &str {
        self.0.lease
    }

    pub(super) fn consume(self) -> Result<(&'a str, &'a Value, &'a Value, &'a str), ErrorInput> {
        let approval = self.0;
        approval.check()?;
        Ok((
            approval.lease,
            approval.scope,
            approval.manifest,
            approval.change,
        ))
    }
}

#[test]
fn consent_cannot_outlive_the_turn_deadline_or_reviewed_policy() {
    let scope = serde_json::json!({"pid":42,"windowId":7,"startedAt":"old"});
    let policy = serde_json::json!({"allow":{"tools":["get_window_state"]}});
    let closed = AtomicBool::new(false);
    let revoked = AtomicBool::new(false);
    let make = || ConnectionApproval {
        validate: Box::new(|| {
            if revoked.load(Ordering::Acquire) {
                return Err("Control revoked".into());
            }
            Ok(())
        }),
        closed: &closed,
        lease: "one",
        scope: &scope,
        manifest: &policy,
        change: "review",
        deadline: Instant::now() + Duration::from_secs(1),
    };
    let mut changed = scope.clone();
    changed["startedAt"] = "new".into();
    assert!(make().revalidate(&changed, &policy).is_err());
    assert!(make().revalidate(&scope, &Value::Null).is_err());
    let expired = ConnectionApproval {
        deadline: Instant::now(),
        ..make()
    };
    assert!(expired.revalidate(&scope, &policy).is_err());
    let pending = make().revalidate(&scope, &policy).unwrap();
    revoked.store(true, Ordering::Release);
    assert!(pending.consume().is_err());
    assert!(make().revalidate(&scope, &policy).is_err());
    revoked.store(false, Ordering::Release);
    let accepted = make().revalidate(&scope, &policy).unwrap();
    closed.store(true, Ordering::Release);
    assert!(accepted.consume().is_err());
}
