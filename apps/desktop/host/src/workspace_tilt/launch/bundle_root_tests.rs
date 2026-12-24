#![cfg(test)]
#![cfg(unix)]
use super::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn launch_gate_passes_shared_bundle_root_to_child() {
    let root = tempfile::tempdir().unwrap();
    let bundle_root = root.path().join("shared materials/bundles");
    let mut spec = super::super::tests::fixture(root.path(), "root-environment");
    let owner_path = ownership::owner_path(&spec.runtime_root, &spec.bindings[0]);
    spec.directory = owner_path.parent().unwrap().join("generation");
    fs::create_dir_all(&spec.directory).unwrap();
    spec.tilt_binary = root.path().join("inspect-environment");
    fs::write(
        &spec.tilt_binary,
        "#!/bin/sh\nprintf '%s' \"$SDABLE_PREVIEW_BUNDLE_ROOT\"\n",
    )
    .unwrap();
    fs::set_permissions(&spec.tilt_binary, fs::Permissions::from_mode(0o755)).unwrap();
    let owner = ownership::claim(&spec, &owner_path).unwrap();
    freeze(&spec, Path::new("/fixture-worker")).unwrap();
    ownership::prepare(&owner, &spec).unwrap();

    let output = spawn(&spec, &bundle_root, 0, &owner)
        .unwrap()
        .wait_with_output()
        .unwrap();
    ownership::stopped(&owner).unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text, bundle_root.display().to_string());
    assert!(!spec.runtime_root.join("bundles").exists());
}
