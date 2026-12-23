#![cfg(test)]

use super::*;
use handy_recorder::testing::{FakeError, FakeMic};
use std::time::Duration;

#[test]
fn user_terms_keep_phrases_and_first_appearance_order() {
    assert_eq!(
        vocabulary("  Tauri\r\n\n Claude Code \nTauri\n中文术语\n"),
        ["Tauri", "Claude Code", "中文术语"]
    );
    assert!(vocabulary("   \r\n").is_empty());
}

#[test]
fn incompatible_recorder_is_rejected_before_capture() {
    let mic = FakeMic::new(48_000, 2);
    let recorder = mic
        .open(RecorderConfig::default(), None, Duration::from_secs(5))
        .unwrap();
    assert!(matches!(
        Capture::from_recorder(recorder),
        Err(Error::Format)
    ));
}

#[test]
fn a_device_failure_does_not_produce_a_complete_instruction() {
    let mic = FakeMic::new(SAMPLE_RATE, 1);
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let timeout = Duration::from_secs(5);
    let recorder = mic
        .open(
            RecorderConfig::speech(),
            Some(Box::new(move |err| {
                tx.send(err.kind()).unwrap();
            })),
            timeout,
        )
        .unwrap();
    let capture = Capture::from_recorder(recorder).unwrap();
    assert!(mic.push(&[0.1; 480]));
    assert!(mic.report_error(FakeError::DeviceNotAvailable));
    assert_eq!(
        rx.recv_timeout(timeout).unwrap(),
        handy_recorder::ErrorKind::DeviceLost
    );
    assert!(matches!(capture.finish(), Err(Error::Incomplete { .. })));
}

#[test]
fn cancelling_a_capture_releases_the_device() {
    let mic = FakeMic::new(SAMPLE_RATE, 1);
    let recorder = mic
        .open(RecorderConfig::speech(), None, Duration::from_secs(5))
        .unwrap();
    let capture = Capture::from_recorder(recorder).unwrap();
    assert!(mic.is_streaming());
    drop(capture);
    assert!(!mic.is_streaming());
}
