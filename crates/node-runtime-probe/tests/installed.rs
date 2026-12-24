#![cfg(test)]

use node_runtime_probe::{NodeProbe, discover_node_paths, probe_npm_beside};

#[test]
#[ignore = "requires a selected installation of Node with npm"]
fn installed_node_and_its_own_npm_execute_twice() {
    let node = std::path::PathBuf::from(std::env::var_os("SDABLE_TEST_NODE").unwrap());
    let resolved = node.canonicalize().unwrap();
    assert!(
        discover_node_paths()
            .iter()
            .any(|(p, _)| p.canonicalize().ok().as_ref() == Some(&resolved))
    );
    let run = || {
        let observed = NodeProbe::new(&node)
            .run(|mut command, _| command.output())
            .unwrap();
        let npm = probe_npm_beside(&node, |mut command, _| command.output()).unwrap();
        assert!(node_runtime_probe::parse_node_version(&npm.version).is_some());
        (observed, npm)
    };
    assert_eq!(run(), run());
}
