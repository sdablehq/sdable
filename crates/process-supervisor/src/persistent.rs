use super::*;
use std::{os::windows::io::AsHandle, process::Stdio};
use windows_sys::Win32::{
    Foundation::{
        ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, FILETIME, GetLastError, HANDLE,
    },
    System::{
        JobObjects::{
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation, OpenJobObjectW,
            SetInformationJobObject,
        },
        SystemServices::{JOB_OBJECT_QUERY, JOB_OBJECT_TERMINATE},
        Threading::{
            CreateEventW, EVENT_MODIFY_STATE, GetProcessTimes, OpenEventW, OpenProcess,
            PROCESS_QUERY_LIMITED_INFORMATION, SetEvent,
        },
    },
};

pub(super) fn birth(process: HANDLE) -> io::Result<u64> {
    let mut start = FILETIME::default();
    let mut end = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    if unsafe { GetProcessTimes(process, &mut start, &mut end, &mut kernel, &mut user) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(u64::from(start.dwHighDateTime) << 32 | u64::from(start.dwLowDateTime))
}

pub fn live_birth(pid: u32) -> io::Result<Option<u64>> {
    use windows_sys::Win32::System::Threading::PROCESS_SYNCHRONIZE;
    let raw = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        )
    };
    if raw.is_null() {
        let error = io::Error::last_os_error();
        if error.raw_os_error()
            == Some(windows_sys::Win32::Foundation::ERROR_INVALID_PARAMETER as i32)
        {
            return Ok(None);
        }
        return Err(error);
    }
    let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
    match unsafe { WaitForSingleObject(handle.as_raw_handle(), 0) } {
        WAIT_OBJECT_0 => Ok(None),
        WAIT_TIMEOUT => birth(handle.as_raw_handle()).map(Some),
        _ => Err(io::Error::last_os_error()),
    }
}

pub(super) fn key(pid: u32, process: HANDLE) -> io::Result<String> {
    Ok(format!(
        "win-job-v2-{pid}-{}-{}",
        birth(process)?,
        uuid::Uuid::new_v4().simple()
    ))
}

fn parse(key: &str) -> io::Result<(u32, u64)> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Invalid Windows Job receipt");
    let mut parts = key
        .strip_prefix("win-job-v2-")
        .ok_or_else(invalid)?
        .split('-');
    let pid = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|p| *p > 1)
        .ok_or_else(invalid)?;
    let created = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|p| *p > 0)
        .ok_or_else(invalid)?;
    let id = parts
        .next()
        .and_then(|s| uuid::Uuid::parse_str(s).ok())
        .ok_or_else(invalid)?;
    if key != format!("win-job-v2-{pid}-{created}-{}", id.simple()) || id.get_version_num() != 4 {
        return Err(invalid());
    }
    Ok((pid, created))
}

fn name(key: &str, suffix: &str) -> Vec<u16> {
    format!(r"Global\Sdable-{key}{suffix}")
        .encode_utf16()
        .chain([0])
        .collect()
}

fn unique(handle: HANDLE) -> io::Result<OwnedHandle> {
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    if exists {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(handle)
}

pub(super) fn create(key: &str) -> io::Result<OwnedHandle> {
    let path = name(key, "");
    unique(unsafe { CreateJobObjectW(null(), path.as_ptr()) })
}

pub(super) fn activation(key: &str) -> io::Result<OwnedHandle> {
    let name = name(key, "-active");
    unique(unsafe { CreateEventW(null(), 1, 0, name.as_ptr()) })
}

pub(super) fn kill_on_close(job: &OwnedHandle, enabled: bool) -> io::Result<()> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    if enabled {
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    }
    if unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of_val(&limits) as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl Group {
    pub fn persistent_receipt(&self, mut keeper: Command) -> io::Result<String> {
        let key = self.key.as_deref().ok_or(io::ErrorKind::Unsupported)?;
        if parse(key)? != (self.leader, self.leader_start()?) {
            return Err(io::Error::other("Windows Job identity changed"));
        }
        let ready = name(key, "-ready");
        let event = unique(unsafe { CreateEventW(null(), 1, 0, ready.as_ptr()) })?;
        let mut child = keeper
            .arg(key)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        if unsafe { WaitForSingleObject(event.as_raw_handle(), 5000) } != WAIT_OBJECT_0 {
            if child.kill().is_ok() {
                child.wait()?;
            }
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Windows Job keeper did not register",
            ));
        }
        self.durable.store(true, Ordering::Release);
        Ok(key.to_owned())
    }

    pub fn reopen(pid: u32, key: &str, stop: bool) -> io::Result<Option<Self>> {
        let (owner, created) = parse(key)?;
        if pid != owner {
            return Err(io::Error::other("Job leader does not match receipt"));
        }
        let access = JOB_OBJECT_QUERY | if stop { JOB_OBJECT_TERMINATE } else { 0 };
        let path = name(key, "");
        let raw = unsafe { OpenJobObjectW(access, 0, path.as_ptr()) };
        if raw.is_null() {
            let err = io::Error::last_os_error();
            if err.raw_os_error() != Some(ERROR_FILE_NOT_FOUND as i32) {
                return Err(err);
            }
            if live_birth(pid)? == Some(created) {
                return Err(io::Error::other("Job missing for a known process"));
            }
            return Ok(None);
        }
        let group = Self {
            job: unsafe { OwnedHandle::from_raw_handle(raw) },
            leader: pid,
            key: Some(key.to_owned()),
            stopping: Default::default(),
            durable: Arc::new(AtomicBool::new(true)),
        };
        if group.member_ids()?.contains(&pid) && group.leader_start()? != created {
            return Err(io::Error::other("Job leader creation time changed"));
        }
        Ok(Some(group))
    }

    fn member_ids(&self) -> io::Result<Vec<u32>> {
        for capacity in [32, 256, 2048, 16384, 131072] {
            let offset = 8 / size_of::<usize>();
            let mut data = vec![0usize; capacity + offset];
            if unsafe {
                QueryInformationJobObject(
                    self.job.as_raw_handle(),
                    JobObjectBasicProcessIdList,
                    data.as_mut_ptr().cast(),
                    std::mem::size_of_val(data.as_slice()) as u32,
                    null_mut(),
                )
            } == 0
            {
                let error = io::Error::last_os_error();
                if error.raw_os_error() == Some(ERROR_MORE_DATA as i32) {
                    continue;
                }
                return Err(error);
            }
            // The two DWORD counts precede a variable-length ULONG_PTR array.
            let header = unsafe {
                &*data.as_ptr().cast::<windows_sys::Win32::System::JobObjects::JOBOBJECT_BASIC_PROCESS_ID_LIST>()
            };
            let assigned = header.NumberOfAssignedProcesses as usize;
            let count = header.NumberOfProcessIdsInList as usize;
            if count != assigned || count > capacity {
                continue;
            }
            return Ok(data[offset..offset + count]
                .iter()
                .map(|v| *v as u32)
                .collect());
        }
        Err(io::Error::other("Cannot enumerate complete Windows Job"))
    }

    pub fn members(&self) -> io::Result<Vec<(u32, u64)>> {
        let mut members = Vec::new();
        for pid in self.member_ids()? {
            let raw = unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION
                        | windows_sys::Win32::System::Threading::PROCESS_SYNCHRONIZE,
                    0,
                    pid,
                )
            };
            if raw.is_null() {
                let error = io::Error::last_os_error();
                if error.raw_os_error()
                    == Some(windows_sys::Win32::Foundation::ERROR_INVALID_PARAMETER as i32)
                    && !self.member_ids()?.contains(&pid)
                {
                    continue;
                }
                return Err(error);
            }
            let process = unsafe { OwnedHandle::from_raw_handle(raw) };
            match unsafe { WaitForSingleObject(process.as_raw_handle(), 0) } {
                WAIT_OBJECT_0 => continue,
                WAIT_TIMEOUT => {}
                _ => return Err(io::Error::last_os_error()),
            }
            if !self.contains(process.as_handle())? {
                return Err(io::Error::other("Windows Job membership changed"));
            }
            members.push((pid, birth(process.as_raw_handle())?));
        }
        Ok(members)
    }
}

pub fn watch_job(key: &str) -> io::Result<()> {
    let (pid, _) = parse(key)?;
    let group = Group::reopen(pid, key, false)?.ok_or(io::ErrorKind::NotFound)?;
    let ready = name(key, "-ready");
    let raw = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, ready.as_ptr()) };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    let event = unsafe { OwnedHandle::from_raw_handle(raw) };
    let activated = name(key, "-active");
    let raw = unsafe {
        OpenEventW(
            windows_sys::Win32::System::Threading::SYNCHRONIZATION_SYNCHRONIZE,
            0,
            activated.as_ptr(),
        )
    };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    let signal = unsafe { OwnedHandle::from_raw_handle(raw) };
    if unsafe { SetEvent(event.as_raw_handle()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // If registration crashes before activation, release the last handle to
    // the kill-on-close job rather than retaining a suspended child forever.
    if unsafe { WaitForSingleObject(signal.as_raw_handle(), 30_000) } != WAIT_OBJECT_0 {
        return Err(io::ErrorKind::TimedOut.into());
    }
    while !group.is_empty()? {
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}
