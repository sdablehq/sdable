#[cfg(unix)]
#[path = "unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

pub use platform::{Group, child_exited, forced_exit, spawn};

pub enum Launch {
    Started(std::process::Child, Group),
    CleanupRequired(std::process::Child, Group, std::io::Error),
}
