use std::{io, process::ChildStdin};

/// Keep the incoming protocol pipes private before starting worker threads.
/// Redirecting a descendant's standard handles does not exclude unrelated
/// inheritable handles from CreateProcess. A long-lived service would otherwise
/// keep the original caller waiting for EOF after its command already exited.
#[cfg(windows)]
pub fn isolate_standard_pipes() -> io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::{
        Foundation::{HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation},
        Storage::FileSystem::{FILE_TYPE_PIPE, GetFileType},
    };
    for handle in [
        io::stdin().as_raw_handle(),
        io::stdout().as_raw_handle(),
        io::stderr().as_raw_handle(),
    ] {
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            continue;
        }
        if unsafe { GetFileType(handle) } == FILE_TYPE_PIPE
            && unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) } == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

pub fn try_write_frame(slot: &mut Option<ChildStdin>, data: &[u8]) -> io::Result<bool> {
    let input = slot.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
    if data.is_empty() || data.len() > limit(input)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "lifecycle request exceeds the supported atomic pipe frame bound; input remains unchanged",
        ));
    }
    #[cfg(unix)]
    let written = {
        use std::io::Write;
        let mode = nonblocking(input)?;
        let result = input.write(data);
        if let Err(error) = restore(input, mode) {
            slot.take();
            return Err(error);
        }
        result
    };
    #[cfg(windows)]
    let written = write_overlapped(input, data);
    match written {
        Ok(n) if n == data.len() => Ok(true),
        Ok(0) => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(false),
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
fn write_overlapped(input: &ChildStdin, bytes: &[u8]) -> io::Result<usize> {
    use std::{
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Foundation::{ERROR_IO_PENDING, ERROR_OPERATION_ABORTED},
        Storage::FileSystem::WriteFile,
        System::{
            IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
            Threading::CreateEventW,
        },
    };
    let handle = input.as_raw_handle();
    let raw = unsafe { CreateEventW(null(), 1, 0, null()) };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    let event = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut request = OVERLAPPED {
        hEvent: event.as_raw_handle(),
        ..Default::default()
    };
    let mut count = 0;
    if unsafe {
        WriteFile(
            handle,
            bytes.as_ptr(),
            bytes.len() as u32,
            null_mut(),
            &mut request,
        )
    } == 0
    {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
            return Err(error);
        }
        unsafe {
            CancelIoEx(handle, &request);
        }
    }
    if unsafe { GetOverlappedResult(handle, &request, &mut count, 1) } == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_OPERATION_ABORTED as i32) {
            return Err(error);
        }
    }
    Ok(count as usize)
}
