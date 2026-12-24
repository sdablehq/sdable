use std::{io, path::Path};

pub fn run_if_requested() -> Option<i32> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).and_then(|s| s.to_str()) != Some("--sdable-cleanup-worker") {
        return None;
    }
    let result = (|| {
        if args.len() != if cfg!(windows) { 6 } else { 5 } {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected path, device and inode",
            ));
        }
        let parse = |i: usize| {
            args[i]
                .to_str()
                .and_then(|s| s.parse::<u128>().ok())
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "invalid directory identity")
                })
        };
        let stdout = io::stdout();
        #[cfg(unix)]
        unix::nonblocking_stdout()?;
        #[cfg(windows)]
        {
            let removal: worktree_git::Removal =
                serde_json::from_str(args[5].to_str().ok_or(io::ErrorKind::InvalidInput)?)?;
            let receipt = &removal.receipt;
            if receipt.path != Path::new(&args[2])
                || receipt
                    .workspace
                    .ok_or(io::ErrorKind::InvalidInput)?
                    .local()?
                    != (
                        parse(3)?
                            .try_into()
                            .map_err(|_| io::ErrorKind::InvalidInput)?,
                        parse(4)?,
                    )
            {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            worktree_git::remove_registered_contents(&removal, &mut stdout.lock())
        }
        #[cfg(unix)]
        remove_contents(
            Path::new(&args[2]),
            parse(3)?
                .try_into()
                .map_err(|_| io::ErrorKind::InvalidInput)?,
            parse(4)?
                .try_into()
                .map_err(|_| io::ErrorKind::InvalidInput)?,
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
#[cfg(any(unix, test))]
use worktree_git::remove_contents;

#[cfg(test)]
#[path = "cleanup_worker/tests.rs"]
mod tests;
