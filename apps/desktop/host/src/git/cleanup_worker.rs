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
    use std::time::{Duration, Instant};
    use std::{
        ffi::{CStr, CString},
        io::{self, Write},
        os::{
            fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
            unix::ffi::OsStrExt,
        },
        path::Path,
    };

    fn cvt(value: libc::c_int) -> io::Result<libc::c_int> {
        if value < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(value)
        }
    }
    fn stat_at(fd: RawFd, name: &CStr) -> io::Result<libc::stat> {
        let mut stat = std::mem::MaybeUninit::uninit();
        cvt(unsafe {
            libc::fstatat(
                fd,
                name.as_ptr(),
                stat.as_mut_ptr(),
                libc::AT_SYMLINK_NOFOLLOW,
            )
        })?;
        Ok(unsafe { stat.assume_init() })
    }
    fn stat_fd(fd: RawFd) -> io::Result<libc::stat> {
        let mut stat = std::mem::MaybeUninit::uninit();
        cvt(unsafe { libc::fstat(fd, stat.as_mut_ptr()) })?;
        Ok(unsafe { stat.assume_init() })
    }
    fn open_dir(fd: RawFd, name: &CStr) -> io::Result<OwnedFd> {
        let raw = cvt(unsafe {
            libc::openat(
                fd,
                name.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        })?;
        Ok(unsafe { OwnedFd::from_raw_fd(raw) })
    }
    fn same(a: &libc::stat, b: &libc::stat) -> bool {
        a.st_dev == b.st_dev
            && a.st_ino == b.st_ino
            && (a.st_mode & libc::S_IFMT) == (b.st_mode & libc::S_IFMT)
    }
    fn changed() -> io::Error {
        io::Error::new(io::ErrorKind::Other, "cleanup entry identity changed")
    }
    fn monotonic_ns() -> io::Result<u64> {
        let mut value = std::mem::MaybeUninit::<libc::timespec>::uninit();
        cvt(unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, value.as_mut_ptr()) })?;
        let value = unsafe { value.assume_init() };
        Ok((value.tv_sec as u64) * 1_000_000_000 + value.tv_nsec as u64)
    }
    pub(super) fn nonblocking_stdout() -> io::Result<()> {
        let flags = cvt(unsafe { libc::fcntl(libc::STDOUT_FILENO, libc::F_GETFL) })?;
        cvt(unsafe { libc::fcntl(libc::STDOUT_FILENO, libc::F_SETFL, flags | libc::O_NONBLOCK) })?;
        Ok(())
    }
    struct Progress<'a> {
        count: u64,
        last_ns: Option<u64>,
        published: Instant,
        output: &'a mut dyn Write,
    }
    impl Progress<'_> {
        fn removed(&mut self) -> io::Result<()> {
            self.count += 1;
            self.last_ns = Some(monotonic_ns()?);
            if self.published.elapsed() >= Duration::from_millis(250) {
                self.publish()?;
            }
            Ok(())
        }
        fn publish(&mut self) -> io::Result<()> {
            if let Some(time) = self.last_ns {
                let frame = format!(
                    "{{\"successful_deletions\":{},\"last_success_monotonic_ns\":{time}}}\n",
                    self.count
                );
                match self.output.write(frame.as_bytes()) {
                    Ok(n) if n == frame.len() => (),
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => (),
                    Ok(_) => {
                        return Err(io::Error::new(
                            io::ErrorKind::WriteZero,
                            "partial cleanup sample",
                        ));
                    }
                    Err(error) => return Err(error),
                }
                self.published = Instant::now();
            }
            Ok(())
        }
    }
    struct Dir(*mut libc::DIR);
    impl Drop for Dir {
        fn drop(&mut self) {
            unsafe {
                libc::closedir(self.0);
            }
        }
    }
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    unsafe fn errno_ptr() -> *mut libc::c_int {
        unsafe { libc::__error() }
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    unsafe fn errno_ptr() -> *mut libc::c_int {
        unsafe { libc::__errno_location() }
    }
    fn walk(fd: RawFd, root: bool, progress: &mut Progress<'_>) -> io::Result<()> {
        let duplicate = cvt(unsafe { libc::dup(fd) })?;
        let dir = unsafe { libc::fdopendir(duplicate) };
        if dir.is_null() {
            unsafe {
                libc::close(duplicate);
            }
            return Err(io::Error::last_os_error());
        }
        let dir = Dir(dir);
        loop {
            unsafe {
                *errno_ptr() = 0;
            }
            let entry = unsafe { libc::readdir(dir.0) };
            if entry.is_null() {
                let error = io::Error::last_os_error();
                return if error.raw_os_error() == Some(0) {
                    Ok(())
                } else {
                    Err(error)
                };
            }
            let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
            if name.to_bytes() == b"."
                || name.to_bytes() == b".."
                || (root && name.to_bytes() == b".git")
            {
                continue;
            }
            let before = match stat_at(fd, name) {
                Ok(s) => s,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };
            let directory = before.st_mode & libc::S_IFMT == libc::S_IFDIR;
            if directory {
                let child = match open_dir(fd, name) {
                    Ok(c) => c,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e),
                };
                if !same(&before, &stat_fd(child.as_raw_fd())?) {
                    return Err(changed());
                }
                walk(child.as_raw_fd(), false, progress)?;
            }
            let current = match stat_at(fd, name) {
                Ok(s) => s,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };
            if !same(&before, &current) {
                return Err(changed());
            }
            let flags = if directory { libc::AT_REMOVEDIR } else { 0 };
            match cvt(unsafe { libc::unlinkat(fd, name.as_ptr(), flags) }) {
                Ok(_) => progress.removed()?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
        }
    }
    pub(super) fn remove_contents(
        path: &Path,
        dev: u64,
        ino: u64,
        output: &mut dyn Write,
    ) -> io::Result<()> {
        if !path.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "workspace path must be absolute",
            ));
        }
        let path = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid path"))?;
        let fd = open_dir(libc::AT_FDCWD, &path)?;
        let stat = stat_fd(fd.as_raw_fd())?;
        if stat.st_dev as u64 != dev || stat.st_ino as u64 != ino {
            return Err(changed());
        }
        let mut progress = Progress {
            count: 0,
            last_ns: None,
            published: Instant::now(),
            output,
        };
        let result = walk(fd.as_raw_fd(), true, &mut progress);
        let publication = progress.publish();
        result.and(publication)?;
        let current = open_dir(libc::AT_FDCWD, &path)?;
        if !same(&stat, &stat_fd(current.as_raw_fd())?) {
            return Err(changed());
        }
        Ok(())
    }
}
#[cfg(unix)]
use unix::remove_contents;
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
