#![cfg(test)]
use super::*;
use std::os::unix::fs::PermissionsExt;
#[test]
fn bounded_launch_uses_exact_private_host_authorized_manifest() {
    let root = tempfile::tempdir().unwrap();
    let driver = root.path().join("driver");
    let receipt = root.path().join("policy.json");
    std::fs::write(
        &driver,
        format!(
            r#"#!/usr/bin/env python3
import sys,socket,json,os
assert sys.argv[sys.argv.index('--permission-mode')+1]=='bounded'
assert '--approve-capability-manifest' in sys.argv
path=sys.argv[sys.argv.index('--capability-manifest')+1]
assert os.path.dirname(path)==os.path.dirname(sys.argv[sys.argv.index('--socket')+1])
assert 'CUA_DRIVER_PERMISSION_MODE' not in os.environ
with open(path) as f: policy=json.load(f)
with open({:?},'w') as f: json.dump(policy,f)
s=socket.socket(socket.AF_UNIX)
s.bind(sys.argv[sys.argv.index('--socket')+1]);s.listen()
sys.stdin.buffer.read()
"#,
            receipt.to_str().unwrap()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o755)).unwrap();
    let manifest = json!({"version":3,"allow":{"tools":["get_window_state"]},"resources":{"desktop":{"display":false}}});
    let runtime = Runtime::start_bounded(&driver, &manifest, None).unwrap();
    let actual: Value = serde_json::from_slice(&std::fs::read(&receipt).unwrap()).unwrap();
    assert_eq!(actual, manifest);
    let path = runtime.directory.path().to_path_buf();
    drop(runtime);
    assert!(!path.exists(), "runtime and its policy disappear together");
}
