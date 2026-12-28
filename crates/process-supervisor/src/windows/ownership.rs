//! Observations only. Keep handles open while sampling external identities.
use super::{Group, persistent::birth};
use std::{
    ffi::OsString,
    fs::OpenOptions,
    io,
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_PIPE_BUSY, WAIT_TIMEOUT},
    NetworkManagement::IpHelper::{GetTcpTable2, MIB_TCP_STATE_LISTEN, MIB_TCPROW2},
    Storage::FileSystem::{SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT},
    System::{
        Pipes::{GetNamedPipeServerProcessId, PeekNamedPipe},
        Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            QueryFullProcessImageNameW, WaitForSingleObject,
        },
    },
    UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetWindowThreadProcessId, IsWindowVisible},
};

fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Native resource does not belong to this process generation",
    )
}

pub fn connect_private_pipe(
    endpoint: &Path,
    child: &mut std::process::Child,
) -> io::Result<Option<std::fs::File>> {
    let name = endpoint
        .to_str()
        .and_then(|s| s.strip_prefix(r"\\.\pipe\sdable-cua-"))
        .ok_or_else(denied)?;
    if name.len() != 32 || !name.bytes().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(denied());
    }
    let pipe = match OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION)
        .open(endpoint)
    {
        Ok(file) => file,
        Err(e)
            if e.kind() == io::ErrorKind::NotFound
                || e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) =>
        {
            return Ok(None);
        }
        Err(e) => return Err(e),
    };
    let mut pid = 0;
    if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if pid != child.id() || child.try_wait()?.is_some() {
        return Err(denied());
    }
    Ok(Some(pipe))
}

/// Read only bytes already available on this single-reader pipe. The caller
/// retains its startup deadline even if a live daemon never sends a reply.
pub fn read_available(pipe: &mut std::fs::File, buffer: &mut [u8]) -> io::Result<usize> {
    use std::io::Read;
    let mut available = 0;
    if unsafe {
        PeekNamedPipe(
            pipe.as_raw_handle(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            &mut available,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let count = (available as usize).min(buffer.len());
    if count == 0 {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    pipe.read(&mut buffer[..count])
}

fn listener(port: u16) -> io::Result<Option<u32>> {
    if port == 0 {
        return Err(denied());
    }
    let mut size = 0u32;
    for _ in 0..5 {
        if size > 64 * 1024 * 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // DWORD count followed by DWORD-aligned rows. Query the size again on churn.
        let mut words = vec![0u32; (size as usize).div_ceil(4)];
        let buffer = if words.is_empty() {
            std::ptr::null_mut()
        } else {
            words.as_mut_ptr().cast()
        };
        match unsafe { GetTcpTable2(buffer, &mut size, 0) } {
            ERROR_INSUFFICIENT_BUFFER => continue,
            0 => {}
            code => return Err(io::Error::from_raw_os_error(code as i32)),
        }
        let Some((&count, rows)) = words.split_first() else {
            return Err(denied());
        };
        if count as usize > std::mem::size_of_val(rows) / size_of::<MIB_TCPROW2>() {
            return Err(denied());
        }
        // MIB_TCPROW2 is repr(C), all fields are 32-bit integers.
        let rows = unsafe {
            std::slice::from_raw_parts(rows.as_ptr().cast::<MIB_TCPROW2>(), count as usize)
        };
        let mut owner = None;
        for row in rows {
            if row.dwState != MIB_TCP_STATE_LISTEN as u32
                || u16::from_be(row.dwLocalPort as u16) != port
            {
                continue;
            }
            if row.dwLocalAddr.to_ne_bytes() != [127, 0, 0, 1]
                || row.dwOwningPid <= 1
                || owner.replace(row.dwOwningPid).is_some()
            {
                return Err(denied());
            }
        }
        return Ok(owner);
    }
    Err(io::ErrorKind::WouldBlock.into())
}

// Event-loop helpers (including Tao's event target) can have WS_VISIBLE
// without being interactive application windows. Never grant them input.
fn activatable(window: *mut std::ffi::c_void) -> io::Result<bool> {
    use windows_sys::Win32::{
        Foundation::{GetLastError, SetLastError},
        UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongW, WS_EX_NOACTIVATE},
    };
    unsafe {
        SetLastError(0);
        let style = GetWindowLongW(window, GWL_EXSTYLE);
        if style == 0 && GetLastError() != 0 {
            return Err(denied());
        }
        Ok(style as u32 & WS_EX_NOACTIVATE == 0)
    }
}

impl Group {
    fn member_handle(&self, pid: u32) -> io::Result<OwnedHandle> {
        let raw = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                pid,
            )
        };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
        if !self.contains(handle.as_handle())?
            || unsafe { WaitForSingleObject(raw, 0) } != WAIT_TIMEOUT
        {
            return Err(denied());
        }
        Ok(handle)
    }

    pub fn listener_image(&self, port: u16) -> io::Result<Option<(u32, u64, PathBuf)>> {
        let Some(pid) = listener(port)? else {
            return Ok(None);
        };
        let process = self.member_handle(pid)?;
        let (started, path) = Self::image(&process)?;
        if listener(port)? != Some(pid)
            || unsafe { WaitForSingleObject(process.as_raw_handle(), 0) } != WAIT_TIMEOUT
        {
            return Err(denied());
        }
        Ok(Some((pid, started, path)))
    }

    pub fn member_image(&self, pid: u32) -> io::Result<(u64, PathBuf)> {
        Self::image(&self.member_handle(pid)?)
    }

    fn image(process: &OwnedHandle) -> io::Result<(u64, PathBuf)> {
        let handle = process.as_raw_handle();
        let started = birth(handle)?;
        let mut path = vec![0u16; 32768];
        let mut size = path.len() as u32;
        if unsafe { QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut size) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if unsafe { WaitForSingleObject(handle, 0) } != WAIT_TIMEOUT {
            return Err(denied());
        }
        Ok((
            started,
            PathBuf::from(OsString::from_wide(&path[..size as usize])),
        ))
    }

    /// Select only an unambiguous input target in this process generation.
    /// A visible but disabled owner is not the active modal dialog.
    pub fn sole_input_window(&self, pid: u32, started: u64) -> io::Result<u32> {
        use windows_sys::Win32::UI::{
            Input::KeyboardAndMouse::IsWindowEnabled, WindowsAndMessaging::EnumWindows,
        };
        struct Search {
            pid: u32,
            found: Option<u32>,
        }
        unsafe extern "system" fn visit(hwnd: *mut std::ffi::c_void, param: isize) -> i32 {
            // EnumWindows invokes this callback synchronously for this call.
            let search = unsafe { &mut *(param as *mut Search) };
            let mut owner = 0;
            if unsafe {
                GetWindowThreadProcessId(hwnd, &mut owner) != 0
                    && owner == search.pid
                    && IsWindowVisible(hwnd) != 0
                    && IsWindowEnabled(hwnd) != 0
                    && GetAncestor(hwnd, GA_ROOT) == hwnd
            } {
                match activatable(hwnd) {
                    Ok(true) => {}
                    Ok(false) => return 1,
                    Err(_) => return 0,
                }
                let Ok(id) = u32::try_from(hwnd as usize) else {
                    return 0;
                };
                if search.found.replace(id).is_some() {
                    return 0;
                }
            }
            1
        }
        let process = self.member_handle(pid)?;
        if birth(process.as_raw_handle())? != started {
            return Err(denied());
        }
        let mut search = Search { pid, found: None };
        if unsafe { EnumWindows(Some(visit), std::ptr::from_mut(&mut search) as isize) } == 0 {
            return Err(denied());
        }
        let id = search.found.ok_or_else(denied)?;
        self.verify_input_window(pid, started, id)?;
        Ok(id)
    }

    /// User-requested presentation only. Do not synthesize input or bypass
    /// Windows foreground restrictions when the caller cannot activate a window.
    pub fn present_input_window(&self, pid: u32, started: u64, id: u32) -> io::Result<()> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindowAsync,
        };
        if self.sole_input_window(pid, started)? != id {
            return Err(denied());
        }
        let window = id as usize as *mut _;
        if unsafe { IsIconic(window) } != 0 {
            if unsafe { ShowWindowAsync(window, SW_RESTORE) } == 0 {
                return Err(denied());
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
            while unsafe { IsIconic(window) } != 0 {
                if std::time::Instant::now() >= deadline {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
        self.verify_input_window(pid, started, id)?;
        if unsafe { GetForegroundWindow() != window && SetForegroundWindow(window) == 0 } {
            return Err(denied());
        }
        self.verify_input_window(pid, started, id)
    }

    pub fn verify_input_window(&self, pid: u32, started: u64, id: u32) -> io::Result<()> {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
        self.verify_visible_window(pid, started, id)?;
        // A modal dialog leaves its owner visible but disables input to it.
        if unsafe { IsWindowEnabled(id as usize as *mut _) } == 0
            || !activatable(id as usize as *mut _)?
        {
            return Err(denied());
        }
        Ok(())
    }

    pub fn verify_visible_window(&self, pid: u32, started: u64, id: u32) -> io::Result<()> {
        let process = self.member_handle(pid)?;
        let handle = process.as_raw_handle();
        let window = id as usize as *mut std::ffi::c_void;
        let mut owner = 0;
        if id == 0
            || birth(handle)? != started
            || unsafe {
                GetAncestor(window, GA_ROOT) != window
                    || IsWindowVisible(window) == 0
                    || GetWindowThreadProcessId(window, &mut owner) == 0
                    || owner != pid
                    || WaitForSingleObject(handle, 0) != WAIT_TIMEOUT
            }
        {
            return Err(denied());
        }
        Ok(())
    }
}
