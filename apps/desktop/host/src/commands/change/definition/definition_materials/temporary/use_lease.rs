use super::*;
use std::{
    fs::{File, OpenOptions},
    os::{
        fd::{AsRawFd, IntoRawFd},
        unix::{fs::OpenOptionsExt, process::CommandExt},
    },
    process::Command,
    time::{Duration, Instant},
};

pub(super) struct UseLease(File);

impl UseLease {
    pub fn acquire_until(
        scope: &record::Scope,
        existing: bool,
        deadline: Instant,
    ) -> Result<Self, ErrorInput> {
        loop {
            match Self::acquire(scope, existing) {
                Ok(lease) => return Ok(lease),
                Err(error) => {
                    let busy = error
                        .find_source::<std::io::Error>()
                        .is_some_and(|error| error.kind() == std::io::ErrorKind::WouldBlock);
                    if !busy || Instant::now() >= deadline {
                        return Err(error);
                    }
                    std::thread::sleep(
                        Duration::from_millis(10)
                            .min(deadline.saturating_duration_since(Instant::now())),
                    );
                }
            }
        }
    }

    pub fn acquire(scope: &record::Scope, existing: bool) -> Result<Self, ErrorInput> {
        let path = scope.record.with_extension("use.lock");
        let mut options = OpenOptions::new();
        options
            .read(true)
            .write(true)
            .create(!existing)
            .truncate(false)
            .custom_flags(libc::O_NOFOLLOW)
            .mode(0o600);
        let file = options.open(&path).map_err(|error| {
            ErrorInput::from(error).context(format!(
                "Definition process-use lock is unavailable: {}",
                path.display()
            ))
        })?;
        if !file.metadata().map_err(ErrorInput::from)?.is_file() {
            return Err(failure("Definition process-use lock is not a regular file"));
        }
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            let error = std::io::Error::last_os_error();
            let detail = if error.kind() == std::io::ErrorKind::WouldBlock {
                "Definition command still occupies its process-use lock"
            } else {
                "Could not acquire Definition process-use exclusion"
            };
            return Err(ErrorInput::from(error).context(format!("{detail}: {}", path.display())));
        }
        Ok(Self(file))
    }

    pub fn inherit(&self, command: &mut Command) {
        let descriptor = self.0.as_raw_fd();
        unsafe {
            command.pre_exec(move || {
                let flags = libc::fcntl(descriptor, libc::F_GETFD);
                if flags < 0
                    || libc::fcntl(descriptor, libc::F_SETFD, flags & !libc::FD_CLOEXEC) < 0
                {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }

    pub fn release(self) -> Result<(), ErrorInput> {
        if unsafe { libc::close(self.0.into_raw_fd()) } != 0 {
            return Err(ErrorInput::from(std::io::Error::last_os_error()));
        }
        Ok(())
    }
}
