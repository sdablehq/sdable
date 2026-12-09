#![cfg(test)]
use super::*;

fn error_reason(error: &ErrorInput) -> Option<&str> {
    error
        .as_error()
        .downcast_ref::<crate::response::AppError>()?
        .context
        .get("reason")?
        .as_str()
}

#[test]
fn source_deserializes_from_the_frontend_shape() {
    let session: Source = serde_json::from_value(serde_json::json!({
        "kind": "session",
        "sessionId": "session:one"
    }))
    .unwrap();
    assert!(matches!(session, Source::Session { session_id } if session_id == "session:one"));

    let document: Source = serde_json::from_value(serde_json::json!({
        "kind": "document",
        "path": "/workspace/docs/guide.md"
    }))
    .unwrap();
    assert!(matches!(document, Source::Document { path } if path == "/workspace/docs/guide.md"));
}

#[test]
fn relative_target_joins_the_source_base_and_absolute_targets_ignore_it() {
    let base = PathBuf::from("/workspace/openspec/changes/example");
    assert_eq!(
        referenced_path("docs/guide.md", Some(base.clone())),
        base.join("docs/guide.md")
    );
    assert_eq!(
        referenced_path("/tmp/report.html", Some(base)),
        PathBuf::from("/tmp/report.html")
    );
}

#[test]
fn document_source_uses_its_parent_directory_and_requires_an_absolute_path() {
    assert_eq!(
        document_base("/workspace/docs/guide.md", "assets/a.png").unwrap(),
        PathBuf::from("/workspace/docs")
    );
    let failure = document_base("docs/guide.md", "assets/a.png").unwrap_err();
    assert_eq!(error_reason(&failure), Some("sourceUnavailable"));
}

#[test]
fn classify_accepts_regular_documents_and_rejects_missing_directory_and_launchable_targets() {
    let root = tempfile::tempdir().unwrap();
    let document = root.path().join("report.html");
    std::fs::write(&document, "<html></html>").unwrap();
    assert_eq!(
        classify("report.html", &document).unwrap(),
        document.canonicalize().unwrap()
    );

    let missing = root.path().join("missing.md");
    assert_eq!(
        error_reason(&classify("missing.md", &missing).unwrap_err()),
        Some("missing")
    );

    let directory = root.path().join("folder");
    std::fs::create_dir(&directory).unwrap();
    assert_eq!(
        error_reason(&classify("folder", &directory).unwrap_err()),
        Some("directory")
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let launchable = root.path().join("run.command");
        std::fs::write(&launchable, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&launchable, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            error_reason(&classify("run.command", &launchable).unwrap_err()),
            Some("unsupported")
        );
    }
}

#[test]
fn symbolic_links_are_classified_by_their_actual_target() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let document = root.path().join("actual.md");
        std::fs::write(&document, "# document").unwrap();
        let link = root.path().join("linked.md");
        symlink(&document, &link).unwrap();
        assert_eq!(
            classify("linked.md", &link).unwrap(),
            document.canonicalize().unwrap()
        );
    }
}
