#![cfg(test)]
use super::*;
use crate::error_catalog::ErrorScope;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn native_capture_is_once_but_context_and_handling_stay_current() {
    #[derive(Debug)]
    struct Once {
        display: Arc<AtomicUsize>,
        source: Arc<AtomicUsize>,
    }
    impl fmt::Display for Once {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            assert_eq!(self.display.fetch_add(1, Ordering::Relaxed), 0);
            f.write_str("captured native cause")
        }
    }
    impl Error for Once {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            assert_eq!(self.source.fetch_add(1, Ordering::Relaxed), 0);
            None
        }
    }
    let display = Arc::new(AtomicUsize::new(0));
    let source = Arc::new(AtomicUsize::new(0));
    let mut error = ErrorScope::named("agentTurnFailed").source(Once {
        display: display.clone(),
        source: source.clone(),
    });
    let original = error.diagnostic_data();
    error.context = json!({"phase":"closing"});
    error.handling_failed(
        ErrorScope::named("errorHandlingFailed").source(std::io::Error::from_raw_os_error(13)),
    );
    let updated = error.diagnostic_data();
    assert_eq!(original["errorId"], updated["errorId"]);
    assert_eq!(updated["context"]["phase"], "closing");
    assert_eq!(
        updated["handlingErrors"][0]["data"]["sources"][0]["rawOsError"],
        13
    );
    assert_eq!(display.load(Ordering::Relaxed), 1);
    assert_eq!(source.load(Ordering::Relaxed), 1);
    assert!(error.source().unwrap().is::<Once>());
    assert!(updated.get("projectionIncomplete").is_none());
}

#[test]
fn display_and_source_panics_preserve_partial_evidence_and_identity() {
    #[derive(Debug)]
    struct Broken;
    impl fmt::Display for Broken {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("collected before failure")?;
            panic!("display failed")
        }
    }
    impl Error for Broken {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            panic!("source failed")
        }
    }
    let error = ErrorScope::named("agentTurnFailed").source(Broken);
    let data = error.diagnostic_data();
    assert!(error.error_id().is_some());
    assert_eq!(data["sources"][0]["message"], "collected before failure");
    assert_eq!(data["diagnosticLosses"][0]["reason"], "displayFailed");
    assert_eq!(data["diagnosticLosses"][1]["reason"], "sourceFailed");
    assert_eq!(error.diagnostic_data(), data);
    assert_eq!(error.minimal_diagnostic_data()["sources"], data["sources"]);
}

#[test]
fn cycles_deep_chains_and_long_messages_report_the_loss() {
    #[derive(Debug)]
    struct Circular;
    impl fmt::Display for Circular {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("circular")
        }
    }
    impl Error for Circular {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            Some(self)
        }
    }
    let circular = ErrorScope::named("agentTurnFailed")
        .source(Circular)
        .diagnostic_data();
    assert!(circular["sources"].as_array().unwrap().len() <= 2);
    assert_eq!(circular["diagnosticLosses"][0]["reason"], "cycle");
    let mut chain = ErrorInput::from("deep native cause");
    for _ in 0..100 {
        chain = chain.context("wrapper");
    }
    let deep = ErrorScope::named("agentTurnFailed")
        .capture(chain)
        .diagnostic_data();
    assert_eq!(deep["sources"].as_array().unwrap().len(), SOURCE_LIMIT);
    assert_eq!(deep["diagnosticLosses"][0]["reason"], "sourceLimit");
    let long = ErrorScope::named("agentTurnFailed")
        .source(std::io::Error::other("汉".repeat(10_000)))
        .diagnostic_data();
    assert!(long["sources"][0]["message"].as_str().unwrap().len() <= SOURCE_TEXT_LIMIT);
    assert_eq!(long["diagnosticLosses"][0]["reason"], "textLimit");
}

#[test]
fn transparent_newtypes_keep_classified_identity_and_native_causes() {
    crate::module_failure!(pub ModuleFailure, "agentTurnFailed");
    let primary = ErrorScope::named("previewIntegrationProtocol")
        .source(std::io::Error::from_raw_os_error(13));
    let id = primary.error_id().unwrap().to_owned();
    let outer = ErrorScope::named("agentTurnFailed").source(ModuleFailure(primary));
    assert_eq!(outer.error_id(), Some(id.as_str()));
    assert_eq!(
        outer.code,
        ErrorScope::named("previewIntegrationProtocol")
            .descriptor()
            .code
    );
    assert!(
        outer.diagnostic_data()["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| source["rawOsError"] == 13)
    );
    #[derive(Debug)]
    struct IoWrapper(std::io::Error);
    impl fmt::Display for IoWrapper {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("IO operation failed")
        }
    }
    impl Error for IoWrapper {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            Some(&self.0)
        }
    }
    let error = ErrorScope::named("agentTurnFailed")
        .source(IoWrapper(std::io::Error::from_raw_os_error(13)));
    assert_eq!(error.diagnostic_data()["sources"][1]["rawOsError"], 13);
    assert!(
        error
            .diagnostic_data()
            .get("projectionIncomplete")
            .is_none()
    );
}
