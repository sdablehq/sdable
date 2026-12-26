#[cfg(unix)]
#[path = "unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

#[cfg(windows)]
pub use platform::{
    Activation, Usage, bind_suspended, connect_private_pipe, live_birth, read_available,
    resolve_native_program, suspend, watch_job,
};
pub use platform::{Group, child_exited, forced_exit, spawn};

mod pipe;
#[cfg(windows)]
pub use pipe::isolate_standard_pipes;
pub use pipe::try_write_frame;

pub enum Launch {
    Started(std::process::Child, Group),
    CleanupRequired(std::process::Child, Group, std::io::Error),
}
