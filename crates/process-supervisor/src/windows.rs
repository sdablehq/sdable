use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::{
    io,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    process::{Child, Command, ExitStatus},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
        },
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
            JobObjectBasicAccountingInformation, QueryInformationJobObject, TerminateJobObject,
        },
        Threading::{
            CREATE_NO_WINDOW, CREATE_SUSPENDED, GetProcessIdOfThread, OpenThread, ResumeThread,
            THREAD_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME, WaitForSingleObject,
        },
    },
};

#[path = "windows/ownership.rs"]
mod ownership;
#[path = "persistent.rs"]
mod persistent;
pub use ownership::{connect_private_pipe, read_available};
#[path = "usage.rs"]
mod usage;
pub use persistent::{live_birth, watch_job};
pub use usage::Usage;

const FORCED: u32 = 0xE000_0001;

pub struct Group {
    job: OwnedHandle,
    leader: u32,
    key: Option<String>,
    can_stop: bool,
    stopping: std::sync::Mutex<Option<Vec<(u32, u64)>>>,
    durable: Arc<AtomicBool>,
}

impl Group {
    pub fn leader(&self) -> u32 {
        self.leader
    }

    pub fn contains(&self, process: std::os::windows::io::BorrowedHandle<'_>) -> io::Result<bool> {
        use windows_sys::Win32::System::JobObjects::IsProcessInJob;
        let mut member = 0;
        if unsafe {
            IsProcessInJob(
                process.as_raw_handle(),
                self.job.as_raw_handle(),
                &mut member,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(member != 0)
    }

    pub fn leader_start(&self) -> io::Result<u64> {
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, self.leader) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let process = unsafe { OwnedHandle::from_raw_handle(raw) };
        if !self.contains(std::os::windows::io::AsHandle::as_handle(&process))? {
            return Err(io::Error::other(
                "Process no longer belongs to the registered Job",
            ));
        }
        persistent::birth(process.as_raw_handle())
    }

    fn inactive(&self) -> io::Result<bool> {
        let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        let ok = unsafe {
            QueryInformationJobObject(
                self.job.as_raw_handle(),
                JobObjectBasicAccountingInformation,
                (&mut info as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(info.ActiveProcesses == 0)
    }

    pub fn is_empty(&self) -> io::Result<bool> {
        if !self.observed_empty()? {
            return Ok(false);
        }
        if self.durable.load(Ordering::Acquire) {
            return Ok(!self.keeper_stopping()?);
        }
        Ok(true)
    }

    fn observed_empty(&self) -> io::Result<bool> {
        if !self.inactive()? {
            return Ok(false);
        }
        // Windows may account the Job as empty before signalling the process.
        // An expired waiter must leave that observation for the next caller.
        let mut stopping = self
            .stopping
            .lock()
            .map_err(|_| io::Error::other("Job observation lock poisoned"))?;
        if let Some(pending) = stopping.as_mut() {
            while let Some(&(pid, created)) = pending.last() {
                if live_birth(pid)? == Some(created) {
                    return Ok(false);
                }
                pending.pop();
            }
        }
        Ok(true)
    }

    pub fn request_force(&self) -> io::Result<()> {
        if !self.can_stop {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if self.durable.load(Ordering::Acquire) {
            return self.signal_keeper();
        }
        self.terminate_locally()
    }

    fn terminate_locally(&self) -> io::Result<()> {
        let mut stopping = self
            .stopping
            .lock()
            .map_err(|_| io::Error::other("Job observation lock poisoned"))?;
        if stopping.is_some() || self.inactive()? {
            return Ok(());
        }
        let pending = self.members()?;
        if unsafe { TerminateJobObject(self.job.as_raw_handle(), FORCED) } == 0 {
            return Err(io::Error::last_os_error());
        }
        *stopping = Some(pending);
        Ok(())
    }

    pub fn force(&self, deadline: Instant) -> io::Result<bool> {
        if self.is_empty()? {
            return Ok(true);
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        self.request_force()?;
        while !self.is_empty()? {
            let wait = deadline.saturating_duration_since(Instant::now());
            if wait.is_zero() {
                return Ok(false);
            }
            std::thread::sleep(wait.min(Duration::from_millis(5)));
        }
        Ok(true)
    }
}

pub fn child_exited(child: &Child) -> io::Result<bool> {
    match unsafe { WaitForSingleObject(child.as_raw_handle(), 0) } {
        WAIT_OBJECT_0 => Ok(true),
        WAIT_TIMEOUT => Ok(false),
        _ => Err(io::Error::last_os_error()),
    }
}

pub fn forced_exit(status: ExitStatus) -> bool {
    status.code().is_some_and(|code| code as u32 == FORCED)
}

pub fn spawn(command: &mut Command) -> io::Result<super::Launch> {
    spawn_with(command, activate, rollback)
}

fn spawn_with(
    command: &mut Command,
    activate: impl FnOnce(&Child) -> io::Result<()>,
    cleanup: impl FnOnce(&mut Child, &Group, bool) -> io::Result<()>,
) -> io::Result<super::Launch> {
    let raw = unsafe { CreateJobObjectW(null(), null()) };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    let job = unsafe { OwnedHandle::from_raw_handle(raw) };
    let launched = command
        .creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED)
        .spawn();
    command.creation_flags(0);
    let mut child = launched?;
    let group = Group {
        job,
        leader: child.id(),
        key: None,
        can_stop: true,
        stopping: Default::default(),
        durable: Arc::default(),
    };
    let assigned =
        unsafe { AssignProcessToJobObject(group.job.as_raw_handle(), child.as_raw_handle()) } != 0;
    let start = if assigned {
        activate(&child)
    } else {
        Err(io::Error::last_os_error())
    };
    if let Err(error) = start {
        if let Err(cleanup) = cleanup(&mut child, &group, assigned) {
            let cause = io::Error::other(format!(
                "Job setup failed: {error}. Cleanup pending: {cleanup}"
            ));
            return Ok(super::Launch::CleanupRequired(child, group, cause));
        }
        return Err(error);
    }
    Ok(super::Launch::Started(child, group))
}

fn rollback(child: &mut Child, group: &Group, assigned: bool) -> io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(5);
    if assigned {
        if !group.force(deadline)? {
            return Err(io::ErrorKind::TimedOut.into());
        }
    } else if !child_exited(child)? {
        child.kill()?;
    }
    while child.try_wait()?.is_none() {
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

fn activate(child: &Child) -> io::Result<()> {
    let thread = initial_thread(child.id())?;
    if child_exited(child)? {
        return Err(io::Error::other("Child exited before Job activation"));
    }
    resume_thread(thread)
}

pub struct Activation {
    thread: OwnedHandle,
    signal: OwnedHandle,
    job: OwnedHandle,
    durable: Arc<AtomicBool>,
}

impl Activation {
    pub fn resume(self) -> io::Result<()> {
        resume_thread(self.thread)?;
        if !self.durable.load(Ordering::Acquire) {
            // Ordinary commands retain their existing shutdown contract.
            persistent::kill_on_close(&self.job, false)?;
        }
        if unsafe { windows_sys::Win32::System::Threading::SetEvent(self.signal.as_raw_handle()) }
            == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

fn resume_thread(thread: OwnedHandle) -> io::Result<()> {
    let previous = unsafe { ResumeThread(thread.as_raw_handle()) };
    match previous {
        1 => Ok(()),
        u32::MAX => Err(io::Error::last_os_error()),
        _ => Err(io::Error::other(
            "Suspended child thread changed before activation",
        )),
    }
}

pub fn suspend(command: &mut Command) {
    command.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
}

pub fn bind_suspended(
    handle: std::os::windows::io::BorrowedHandle<'_>,
) -> io::Result<(Group, Activation)> {
    let process = handle.as_raw_handle();
    let leader = unsafe { windows_sys::Win32::System::Threading::GetProcessId(process) };
    if leader == 0 {
        return Err(io::Error::last_os_error());
    }
    let key = persistent::key(leader, process)?;
    let job = persistent::create(&key)?;
    let activated = persistent::activation(&key)?;
    // A launcher crash at any point after assignment must release a suspended child.
    persistent::kill_on_close(&job, true)?;
    let durable = Arc::new(AtomicBool::new(false));
    let activation_job = job.try_clone()?;
    if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let thread = initial_thread(leader)?;
    if unsafe { WaitForSingleObject(process, 0) } != WAIT_TIMEOUT {
        return Err(io::Error::other("Child exited before registration"));
    }
    Ok((
        Group {
            job,
            leader,
            key: Some(key),
            can_stop: true,
            stopping: Default::default(),
            durable: durable.clone(),
        },
        Activation {
            thread,
            signal: activated,
            job: activation_job,
            durable,
        },
    ))
}

fn initial_thread(pid: u32) -> io::Result<OwnedHandle> {
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut entry = THREADENTRY32 {
        dwSize: size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    let mut found = None;
    let mut ok = unsafe { Thread32First(snapshot.as_raw_handle(), &mut entry) };
    while ok != 0 {
        if (entry.dwSize as usize)
            < std::mem::offset_of!(THREADENTRY32, th32OwnerProcessID) + size_of::<u32>()
        {
            return Err(io::Error::other("Missing thread owner"));
        }
        if entry.th32OwnerProcessID == pid {
            if found.is_some() {
                return Err(io::Error::other(
                    "Cannot identify one suspended child thread",
                ));
            }
            found = Some(entry.th32ThreadID);
        }
        entry.dwSize = size_of::<THREADENTRY32>() as u32;
        ok = unsafe { Thread32Next(snapshot.as_raw_handle(), &mut entry) };
    }
    let end = io::Error::last_os_error();
    if end.raw_os_error() != Some(ERROR_NO_MORE_FILES as i32) {
        return Err(end);
    }
    let id = found.ok_or_else(|| io::Error::other("No suspended child thread"))?;
    let raw = unsafe {
        OpenThread(
            THREAD_QUERY_LIMITED_INFORMATION | THREAD_SUSPEND_RESUME,
            0,
            id,
        )
    };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    let thread = unsafe { OwnedHandle::from_raw_handle(raw) };
    if unsafe { GetProcessIdOfThread(thread.as_raw_handle()) } != pid {
        return Err(io::Error::other("Suspended thread owner changed"));
    }
    Ok(thread)
}

#[cfg(test)]
mod tests;

pub fn resolve_native_program(name: &str) -> Option<std::path::PathBuf> {
    let mut roots = Vec::new();
    if let Some(path) = std::env::var_os("Path") {
        roots.extend(std::env::split_paths(&path));
    }
    if let Some(home) = std::env::var_os("USERPROFILE")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
    {
        roots.push(home.join(".local/bin"));
        roots.push(home.join("scoop/shims"));
    }
    native_in(name, roots)
}

fn native_in(name: &str, roots: Vec<std::path::PathBuf>) -> Option<std::path::PathBuf> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return None;
    }
    let suffix = std::path::Path::new(name).extension();
    let executable = match suffix {
        None if !name.starts_with('.') => format!("{name}.exe"),
        Some(ext) if ext.eq_ignore_ascii_case(std::ffi::OsStr::new("exe")) => name.to_owned(),
        _ => return None,
    };
    roots
        .into_iter()
        .filter(|p| p.is_absolute())
        .map(|p| p.join(&executable))
        .find(|p| p.is_file())
}
