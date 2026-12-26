use std::path::PathBuf;

macro_rules! repository_source {
    ($relative:literal) => {{
        let _ = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../", $relative));
        $relative
    }};
}
pub(super) use repository_source;

pub(super) fn repository_root() -> PathBuf {
    let _ = repository_source!("Cargo.toml");
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

pub(super) fn staged_driver() -> PathBuf {
    let root = std::env::var_os("SDABLE_TEST_CUA_ROOT")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_dir())
        .expect("explicit CUA material root is required for native acceptance");
    root.join(if cfg!(windows) { "cua-driver.exe" } else { "cua-driver" })
}
