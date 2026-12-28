#![cfg(test)]
#![cfg(windows)]

use native_filesystem::{create_private, file_identity, sync_directory};
use std::{fs, process::Command};

#[test]
fn publishing_a_staged_directory_survives_a_short_lock_and_never_overwrites() {
    use native_filesystem::{directory_identity, publish_directory, rename_exclusive};
    use std::{os::windows::fs::OpenOptionsExt, time::Duration};
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

    let root = tempfile::tempdir().unwrap();
    let staging = root.path().join("staging");
    let live = root.path().join("live");
    fs::create_dir(&staging).unwrap();
    let executable = staging.join("component.exe");
    fs::write(&executable, b"verified").unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(executable)
        .unwrap();
    assert!(rename_exclusive(&staging, &live).is_err());
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(80));
        drop(held);
    });
    publish_directory(&staging, &live, directory_identity(&staging).unwrap()).unwrap();
    release.join().unwrap();
    fs::create_dir(&staging).unwrap();
    assert!(publish_directory(&staging, &live, directory_identity(&staging).unwrap()).is_err());
    assert!(staging.is_dir());
    assert_eq!(fs::read(live.join("component.exe")).unwrap(), b"verified");
}

#[test]
fn private_file_dacl_is_protected_and_only_grants_owner_and_system() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("私有 data");
    drop(create_private(&file).unwrap());
    sync_directory(directory.path()).unwrap();
    let script = r#"
        $ErrorActionPreference = 'Stop'
        $acl = [System.IO.File]::GetAccessControl($env:SDABLE_ACL_FIXTURE)
        if (!$acl.AreAccessRulesProtected) { exit 1 }
        $rules = $acl.GetAccessRules($true, $true, [System.Security.Principal.SecurityIdentifier])
        if ($rules.Count -ne 2) { exit 2 }
        $ids = @($rules | ForEach-Object {
            if ($_.IsInherited -or $_.AccessControlType -ne 'Allow' -or $_.FileSystemRights -ne 'FullControl') { exit 3 }
            $_.IdentityReference.Value
        })
        if ($ids -notcontains 'S-1-3-4' -or $ids -notcontains 'S-1-5-18') { exit 4 }
    "#;
    let result = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env_remove("PSModulePath")
        .env("SDABLE_ACL_FIXTURE", file)
        .status()
        .unwrap();
    assert!(result.success(), "{result}");
}

#[test]
fn aliases_resolve_to_volume_identity_without_folding_case_sensitive_names() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("Name.txt");
    fs::write(&file, b"data").unwrap();
    let id = file_identity(&file).unwrap();
    let alias = directory.path().join("name.txt");
    if alias.try_exists().unwrap() {
        assert_eq!(file_identity(&alias).unwrap(), id);
    } else {
        fs::write(&alias, b"data").unwrap();
        assert_ne!(file_identity(&alias).unwrap(), id);
    }
    let canonical = fs::canonicalize(&file).unwrap();
    assert_eq!(file_identity(&canonical).unwrap(), id);
}

#[test]
fn automatic_reads_require_a_local_drive_without_redirects() {
    use native_filesystem::require_local_path;
    use std::path::Path;
    for workspace in [
        r"\\host\share",
        r"\\?\UNC\host\share",
        r"\\.\C:\workspace",
        r"C:relative",
    ] {
        let image = Path::new(workspace).join("preview.png");
        assert_eq!(
            require_local_path(&image).unwrap_err().kind(),
            std::io::ErrorKind::InvalidInput
        );
    }
    let root = tempfile::tempdir().unwrap();
    let real = root.path().join("real");
    fs::create_dir(&real).unwrap();
    let file = real.join("preview.png");
    fs::write(&file, b"fixture").unwrap();
    require_local_path(&file).unwrap();
    require_local_path(&fs::canonicalize(&file).unwrap()).unwrap();
    assert!(
        Command::new("cmd.exe")
            .current_dir(root.path())
            .args(["/d", "/c", "mklink", "/J", "alias", "real"])
            .status()
            .unwrap()
            .success()
    );
    assert!(require_local_path(&root.path().join("alias/preview.png")).is_err());
}
