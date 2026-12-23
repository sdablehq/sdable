use std::{io, path::Path};

pub fn run_if_requested() -> Option<i32> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).and_then(|s| s.to_str()) != Some("--sdable-cleanup-worker") {
        return None;
    }
    let result = (|| {
        if args.len() != 5 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected path, device and inode",
            ));
        }
        let parse = |i: usize| {
            args[i]
                .to_str()
                .and_then(|s| s.parse::<u64>().ok())
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "invalid directory identity")
                })
        };
        let stdout = io::stdout();
        #[cfg(unix)]
        unix::nonblocking_stdout()?;
        remove_contents(
            Path::new(&args[2]),
            parse(3)?,
            parse(4)?,
            &mut stdout.lock(),
        )
    })();
    Some(match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("cleanup worker: {error}");
            1
        }
    })
}

#[cfg(unix)]
mod unix {
    use std::io;
    fn cvt(value: libc::c_int) -> io::Result<libc::c_int> {
        if value < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(value)
        }
    }
    pub(super) fn nonblocking_stdout() -> io::Result<()> {
        let flags = cvt(unsafe { libc::fcntl(libc::STDOUT_FILENO, libc::F_GETFL) })?;
        cvt(unsafe { libc::fcntl(libc::STDOUT_FILENO, libc::F_SETFL, flags | libc::O_NONBLOCK) })?;
        Ok(())
    }
}
#[cfg(unix)]
use worktree_git::remove_contents;
#[cfg(not(unix))]
fn remove_contents(_: &Path, _: u64, _: u64, _: &mut dyn io::Write) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "cleanup worker is not available on this platform",
    ))
}

#[cfg(all(test, unix))]
#[path = "cleanup_worker/tests.rs"]
mod tests;
