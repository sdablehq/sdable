use std::{
    io::{self, Write},
    process::ChildStdin,
};

pub fn try_write_frame(slot: &mut Option<ChildStdin>, data: &[u8]) -> io::Result<bool> {
    let input = slot.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
    if data.is_empty() || data.len() > limit(input)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "lifecycle request exceeds the supported atomic pipe frame bound; input remains unchanged",
        ));
    }
    let mode = nonblocking(input)?;
    let written = input.write(data);
    if let Err(error) = restore(input, mode) {
        slot.take();
        return Err(error);
    }
    match written {
        Ok(n) if n == data.len() => Ok(true),
        Ok(0) => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(false),
        #[cfg(windows)]
        Err(error)
            if error.raw_os_error()
                == Some(windows_sys::Win32::Foundation::ERROR_PIPE_BUSY as i32) =>
        {
            Ok(false)
        }
        Err(error) => Err(error),
        Ok(_) => {
            slot.take();
            Err(io::Error::other(
                "partial lifecycle write; input closed to prevent replay",
            ))
        }
    }
}

#[cfg(unix)]
use std::os::fd::AsRawFd;

#[cfg(unix)]
fn limit(input: &ChildStdin) -> io::Result<usize> {
    let size = unsafe { libc::fpathconf(input.as_raw_fd(), libc::_PC_PIPE_BUF) };
    if size < 1 {
        return Err(io::Error::last_os_error());
    }
    Ok(size as usize)
}

#[cfg(unix)]
fn nonblocking(input: &ChildStdin) -> io::Result<i32> {
    let flags = unsafe { libc::fcntl(input.as_raw_fd(), libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    restore(input, flags | libc::O_NONBLOCK)?;
    Ok(flags)
}

#[cfg(unix)]
fn restore(input: &ChildStdin, flags: i32) -> io::Result<()> {
    if unsafe { libc::fcntl(input.as_raw_fd(), libc::F_SETFL, flags) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(windows)]
fn limit(_: &ChildStdin) -> io::Result<usize> {
    Ok(4096)
}

#[cfg(windows)]
fn nonblocking(input: &ChildStdin) -> io::Result<u32> {
    use windows_sys::Win32::System::Pipes::{PIPE_NOWAIT, PIPE_WAIT};
    restore(input, PIPE_NOWAIT)?;
    Ok(PIPE_WAIT)
}

#[cfg(windows)]
fn restore(input: &ChildStdin, flags: u32) -> io::Result<()> {
    use std::{os::windows::io::AsRawHandle, ptr::null};
    use windows_sys::Win32::System::Pipes::SetNamedPipeHandleState;
    if unsafe { SetNamedPipeHandleState(input.as_raw_handle(), &flags, null(), null()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
