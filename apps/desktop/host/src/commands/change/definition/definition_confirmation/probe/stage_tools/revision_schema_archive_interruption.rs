use super::*;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

pub(super) struct ArchiveStop {
    directory: tempfile::TempDir,
    node: PathBuf,
}

impl ArchiveStop {
    pub(super) fn install(state: &RegistryState) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let node = crate::commands::selected_node_command(state)
            .unwrap()
            .unwrap();
        let preload = directory.path().join("interrupt.cjs");
        let marker = directory.path().join("written.json");
        fs::write(
            &preload,
            format!(
                r#"
const fs = require('node:fs');
const write = fs.promises.writeFile;
fs.promises.writeFile = async function (path, content, ...options) {{
  await write.call(this, path, content, ...options);
  if (!String(path).endsWith('/openspec/specs/tools/probe/spec.md')) return;
  fs.writeFileSync({marker}, JSON.stringify({{ path, pid: process.pid, signal: 'SIGKILL' }}));
  process.kill(process.pid, 'SIGKILL');
}};
"#,
                marker = json!(marker)
            ),
        )
        .unwrap();
        let quote = |path: &Path| format!("'{}'", path.to_str().unwrap().replace('\'', "'\"'\"'"));
        let wrapper = directory.path().join("node");
        fs::write(
            &wrapper,
            format!(
                r#"#!/bin/sh
case "$(pwd):$2" in
  */accept-archive-*:archive) exec {node} --require {preload} "$@" ;;
  *) exec {node} "$@" ;;
esac
"#,
                node = quote(&node),
                preload = quote(&preload)
            ),
        )
        .unwrap();
        fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
        select_node(state, &wrapper);
        Self { directory, node }
    }

    pub(super) fn observe_and_restore(
        self,
        state: &RegistryState,
        name: &str,
        spec_path: &str,
    ) -> Value {
        select_node(state, &self.node);
        let mut event: Value =
            serde_json::from_slice(&fs::read(self.directory.path().join("written.json")).unwrap())
                .unwrap();
        let path = Path::new(event["path"].as_str().unwrap());
        let scratch = path
            .ancestors()
            .nth(Path::new(spec_path).components().count())
            .unwrap();
        assert!(scratch.join("openspec/changes").join(name).is_dir());
        let archive_entries: Vec<_> = fs::read_dir(scratch.join("openspec/changes/archive"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(archive_entries.iter().all(|entry| entry.starts_with('.')));
        assert!(
            archive_entries
                .iter()
                .any(|entry| entry == ".openspec-archive.lock")
        );
        let text = fs::read_to_string(path).unwrap();
        assert!(text.contains("SHALL retain the archive marker"));
        event["currentSpecWritten"] = json!(text);
        event["activeChangeDirectoryPresent"] = json!(true);
        event["archiveDirectoryEntries"] = json!(archive_entries);
        event
    }
}
