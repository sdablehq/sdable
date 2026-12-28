use crate::agents;
use sdable_core::error::ErrorInput;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

fn decision(
    reply: Receiver<bool>,
    closed: &AtomicBool,
    mut validate: impl FnMut() -> Result<(), ErrorInput>,
    deadline: Instant,
) -> Result<(), ErrorInput> {
    loop {
        if closed.load(Ordering::Acquire) || Instant::now() >= deadline {
            return Err(agents::tool_rejection("Native Preview approval expired"));
        }
        validate()?;
        match reply.recv_timeout(Duration::from_millis(150)) {
            Ok(true) if !closed.load(Ordering::Acquire) && Instant::now() < deadline => {
                return validate();
            }
            Err(RecvTimeoutError::Timeout) => (),
            _ => {
                return Err(agents::tool_rejection(
                    "Native Preview control was not approved",
                ));
            }
        }
    }
}

pub(crate) fn confirm_connection(
    app: &tauri::AppHandle,
    closed: &AtomicBool,
    scope: &serde_json::Value,
    change: &str,
    validate: impl FnMut() -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    let exe = scope["executablePath"]
        .as_str()
        .ok_or("Missing Preview executable")?;
    let (send, recv) = mpsc::channel();
    let name: String = change
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(100)
        .collect();
    app.dialog().message(format!(
        "Allow this agent to capture the window, read its controls and edit text fields?\n\nThis connection only. Use Stop agent and take control to revoke access.\n\nProcess {} · Window {}\n{}\n\nChange: {}",
        scope["pid"],scope["windowId"],exe,name))
        .title("Sdable · Native Preview")
        .buttons(MessageDialogButtons::OkCancelCustom("Allow this connection".into(),"Cancel".into()))
        .show(move |allow| { let _=send.send(allow); });
    decision(
        recv,
        closed,
        validate,
        Instant::now() + Duration::from_secs(90),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_current_explicit_consent_and_revalidates_on_return() {
        for (choice, ended, expired, allowed) in [
            (Some(true), false, false, true),
            (Some(false), false, false, false),
            (None, false, false, false),
            (Some(true), true, false, false),
            (Some(true), false, true, false),
        ] {
            let (tx, rx) = mpsc::channel();
            if let Some(value) = choice {
                tx.send(value).unwrap();
            }
            drop(tx);
            let deadline = Instant::now() + Duration::from_secs(if expired { 0 } else { 2 });
            assert_eq!(
                decision(rx, &AtomicBool::new(ended), || Ok(()), deadline).is_ok(),
                allowed
            );
        }
        let (tx, rx) = mpsc::channel();
        tx.send(true).unwrap();
        let mut checked = false;
        assert!(
            decision(
                rx,
                &AtomicBool::new(false),
                || {
                    if checked {
                        return Err("Lease revoked during approval".into());
                    }
                    checked = true;
                    Ok(())
                },
                Instant::now() + Duration::from_secs(2)
            )
            .is_err()
        );
    }
}
