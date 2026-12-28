use crate::control_plane::task_supervisor::TaskLifetime;
use sdable_core::error::ErrorInput;
use sdable_core::error::ErrorScope;
use std::{
    collections::BTreeMap,
    process::{Child, Command, ExitStatus},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

mod readers;
pub(crate) use readers::{ProcessReader, start_owned_reader, start_owned_reader_with_settlement};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Admission {
    Open,
    Closing,
    Forced,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Finite,
    Cleanup,
    Protocol,
}

static ADMISSION: Mutex<Admission> = Mutex::new(Admission::Open);
static OWNED: Mutex<BTreeMap<u64, Arc<Registration>>> = Mutex::new(BTreeMap::new());
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static EXECUTOR_COUNT: AtomicUsize = AtomicUsize::new(0);

struct Registration {
    identity: u64,
    pid: u32,
    #[cfg(windows)]
    group: process_supervisor::Group,
    kind: Kind,
    closing: AtomicBool,
    forced: AtomicBool,
    close_signals: AtomicU32,
    reaped: AtomicBool,
    group_killed: AtomicBool,
    retired: AtomicBool,
    failure: Mutex<Option<ErrorInput>>,
    retirement: parking_lot::Mutex<Option<RetiredChild>>,
    output_owner: parking_lot::Mutex<Option<super::output::SharedOutput>>,
    receiving: AtomicBool,
}
struct RetiredChild {
    child: Child,
    readers: Vec<ProcessReader>,
}
impl Registration {
    fn executor_owned(&self) -> bool {
        self.kind != Kind::Protocol || self.retired.load(Ordering::Acquire)
    }
    fn failure(&self, error: ErrorInput) {
        if let Ok(mut slot) = self.failure.lock() {
            *slot = Some(match slot.take() {
                Some(primary) => {
                    let mut primary = ErrorScope::named("processTaskFailed").capture(primary);
                    primary.handling_failed(ErrorScope::named("processTaskFailed").capture(error));
                    primary.into()
                }
                None => error,
            });
        }
    }
}

pub(crate) struct ProcessActivityGuard(Arc<Registration>);
pub(super) struct ReceptionGuard(Arc<Registration>);
impl Drop for ReceptionGuard {
    fn drop(&mut self) {
        self.0.receiving.store(false, Ordering::Release);
    }
}

impl ProcessActivityGuard {
    #[cfg(windows)]
    pub(crate) fn verify_child_image(
        &self,
        pid: u32,
        expected: &std::path::Path,
    ) -> Result<u64, ErrorInput> {
        if self.0.pid == pid {
            return Err("Expected a child of the protocol worker".into());
        }
        let (birth, path) = self.0.group.member_image(pid)?;
        if path.canonicalize()? != expected.canonicalize()? {
            return Err("The protocol child executable changed".into());
        }
        Ok(birth)
    }

    #[cfg(windows)]
    pub(crate) fn interrupt_handle(
        &self,
    ) -> impl Fn() -> std::io::Result<()> + Send + Sync + 'static {
        let activity = Arc::downgrade(&self.0);
        move || match activity.upgrade() {
            Some(record) => record.group.request_force(),
            None => Ok(()),
        }
    }

    pub(super) fn register(
        pid: u32,
        kind: Kind,
        closing: bool,
        #[cfg(windows)] group: process_supervisor::Group,
    ) -> Result<Self, ErrorInput> {
        let record = Arc::new(Registration {
            identity: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            pid,
            #[cfg(windows)]
            group,
            kind,
            closing: AtomicBool::new(closing),
            forced: AtomicBool::new(false),
            close_signals: AtomicU32::new(0),
            reaped: AtomicBool::new(false),
            group_killed: AtomicBool::new(false),
            retired: AtomicBool::new(false),
            failure: Mutex::new(None),
            retirement: parking_lot::Mutex::new(None),
            output_owner: parking_lot::Mutex::new(None),
            receiving: AtomicBool::new(false),
        });
        OWNED
            .lock()
            .map_err(|_| "process ownership lock poisoned")?
            .insert(record.identity, Arc::clone(&record));
        if kind != Kind::Protocol {
            EXECUTOR_COUNT.fetch_add(1, Ordering::AcqRel);
        }
        Ok(Self(record))
    }
    pub(crate) fn is_closing(&self) -> bool {
        self.0.closing.load(Ordering::Acquire)
    }
    pub(crate) fn close_signal_sent(&self) -> bool {
        self.0.close_signals.load(Ordering::Acquire) != 0
    }
    pub(crate) fn stopped_by_close(&self, status: ExitStatus) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            let observed = match status.signal() {
                Some(libc::SIGTERM) => 1,
                Some(libc::SIGKILL) => 2,
                _ => 0,
            };
            self.0.close_signals.load(Ordering::Acquire) & observed != 0
        }
        #[cfg(not(unix))]
        {
            self.close_signal_sent() && process_supervisor::forced_exit(status)
        }
    }
    pub(crate) fn begin_close(&self) -> Result<(), ErrorInput> {
        let _owned = OWNED
            .lock()
            .map_err(|_| "process ownership lock poisoned")?;
        self.0.closing.store(true, Ordering::Release);
        Ok(())
    }
    pub(crate) fn try_wait(&self, child: &mut Child) -> Result<Option<ExitStatus>, ErrorInput> {
        let _owned = OWNED
            .lock()
            .map_err(|_| "process ownership lock poisoned")?;
        let status = child.try_wait().map_err(ErrorInput::from)?;
        if status.is_some() {
            self.0.reaped.store(true, Ordering::Release);
        }
        Ok(status)
    }
    pub(super) fn try_wait_async(
        &self,
        child: &mut tokio::process::Child,
    ) -> Result<Option<ExitStatus>, ErrorInput> {
        let _owned = OWNED
            .lock()
            .map_err(|_| "process ownership lock poisoned")?;
        let status = child.try_wait().map_err(ErrorInput::from)?;
        if status.is_some() {
            self.0.reaped.store(true, Ordering::Release);
        }
        Ok(status)
    }
    pub(super) fn implicit_cleanup(&self) -> Result<(), ErrorInput> {
        let _owned = OWNED
            .lock()
            .map_err(|_| "process ownership lock poisoned")?;
        if (cfg!(windows) || !self.0.reaped.load(Ordering::Acquire))
            && (!self.is_closing() || self.0.forced.load(Ordering::Acquire))
        {
            self.kill_group_before_reap()?;
        }
        Ok(())
    }
    fn kill_group_before_reap(&self) -> Result<(), ErrorInput> {
        if !self.0.group_killed.load(Ordering::Acquire) {
            #[cfg(windows)]
            self.0.group.request_force()?;
            #[cfg(unix)]
            if let Err(error) = signal_process_group_checked(self.0.pid, libc::SIGKILL) {
                if !confirmed_exited_group(self.0.pid, &error)? {
                    return Err(error);
                }
            }
            self.0.group_killed.store(true, Ordering::Release);
        }
        Ok(())
    }
    pub(super) fn try_wait_settling_group(
        &self,
        child: &mut tokio::process::Child,
    ) -> Result<Option<ExitStatus>, ErrorInput> {
        let _owned = OWNED
            .lock()
            .map_err(|_| "process ownership lock poisoned")?;
        if !self.0.reaped.load(Ordering::Acquire) {
            #[cfg(unix)]
            {
                let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
                let result = unsafe {
                    libc::waitid(
                        libc::P_PID,
                        self.0.pid,
                        &mut info,
                        libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
                    )
                };
                if result != 0 {
                    return Err(std::io::Error::last_os_error().into());
                }
                if unsafe { info.si_pid() } == 0 {
                    return Ok(None);
                }
                self.kill_group_before_reap()?;
            }
            #[cfg(windows)]
            {
                let Some(status) = child.try_wait()? else {
                    return Ok(None);
                };
                self.0.reaped.store(true, Ordering::Release);
                return Ok(Some(status));
            }
        }
        let status = child.try_wait().map_err(ErrorInput::from)?;
        if status.is_some() {
            self.0.reaped.store(true, Ordering::Release);
        }
        Ok(status)
    }
    pub(super) fn owned_group_exists(&self) -> Result<bool, ErrorInput> {
        #[cfg(unix)]
        {
            if unsafe { libc::kill(-(self.0.pid as libc::pid_t), 0) } == 0 {
                return Ok(true);
            }
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::ESRCH) {
                Ok(false)
            } else {
                let error = ErrorInput::from(error);
                match observed_group_after_permission_error(self.0.pid, &error)? {
                    Some(exists) => Ok(exists),
                    None => Err(error),
                }
            }
        }
        #[cfg(not(unix))]
        {
            Ok(!self.0.group.is_empty()?)
        }
    }
    pub(super) fn failure_recorder(&self) -> impl Fn(ErrorInput) + Send + 'static {
        let record = Arc::clone(&self.0);
        move |error| record.failure(error)
    }
    pub(super) fn reception_guard(&self) -> ReceptionGuard {
        ReceptionGuard(Arc::clone(&self.0))
    }
    pub(super) fn retain_output(&self, owner: super::output::SharedOutput) {
        *self.0.output_owner.lock() = Some(owner);
        self.0.receiving.store(true, Ordering::Release);
    }
    pub(super) fn release_output(&self) {
        self.0.output_owner.lock().take();
        self.0.receiving.store(false, Ordering::Release);
    }
    pub(super) fn begin_output_reception(&self) -> bool {
        !self.0.receiving.swap(true, Ordering::AcqRel)
    }
    pub(super) fn record_failure(&self, error: ErrorInput) {
        self.0.failure(error);
    }
}

fn confirmed_exited_group(group: u32, primary: &ErrorInput) -> Result<bool, ErrorInput> {
    Ok(matches!(
        observed_group_after_permission_error(group, primary)?,
        Some(false)
    ))
}

#[cfg(target_os = "macos")]
fn observed_group_after_permission_error(
    group: u32,
    primary: &ErrorInput,
) -> Result<Option<bool>, ErrorInput> {
    if primary
        .find_source::<std::io::Error>()
        .and_then(|error| error.raw_os_error())
        != Some(libc::EPERM)
    {
        return Ok(None);
    }
    group_has_live_members(group)
        .map(Some)
        .map_err(|observation| {
            ErrorInput::combined(
                "Could not confirm owned process-group exit",
                vec![primary.clone(), observation],
            )
        })
}

#[cfg(not(target_os = "macos"))]
fn observed_group_after_permission_error(
    _group: u32,
    _primary: &ErrorInput,
) -> Result<Option<bool>, ErrorInput> {
    Ok(None)
}

#[cfg(target_os = "macos")]
fn group_has_live_members(group: u32) -> Result<bool, ErrorInput> {
    use std::mem;
    let mut capacity = 64;
    loop {
        let mut members = vec![0_i32; capacity];
        unsafe {
            *libc::__error() = 0;
        }
        let count = unsafe {
            libc::proc_listpgrppids(
                group as i32,
                members.as_mut_ptr().cast(),
                (capacity * mem::size_of::<i32>()) as i32,
            )
        };
        if count < 0 || count == 0 && unsafe { *libc::__error() } != 0 {
            return Err(ErrorInput::source(std::io::Error::last_os_error())
                .context("Could not read owned process-group members"));
        }
        if count as usize == capacity {
            capacity *= 2;
            if capacity > 65536 {
                return Err("Owned process group exceeds observable bound".into());
            }
            continue;
        }
        members.truncate(count as usize);
        for pid in members.into_iter().filter(|pid| *pid > 1) {
            if crate::process_observation::observe(pid)?
                .is_some_and(|member| member.group == group && member.status != libc::SZOMB)
            {
                return Ok(true);
            }
        }
        return Ok(false);
    }
}
impl Drop for ProcessActivityGuard {
    fn drop(&mut self) {
        if self.0.retirement.lock().is_some() || self.0.output_owner.lock().is_some() {
            return;
        }
        if let Ok(mut owned) = OWNED.lock() {
            if owned
                .get(&self.0.identity)
                .is_some_and(|entry| Arc::ptr_eq(entry, &self.0))
            {
                owned.remove(&self.0.identity);
                if self.0.executor_owned() {
                    EXECUTOR_COUNT.fetch_sub(1, Ordering::AcqRel);
                }
            }
        }
    }
}

#[cfg(windows)]
pub(crate) fn owned_job_receipt(pid: u32) -> Result<String, ErrorInput> {
    let records = OWNED
        .lock()
        .map_err(|_| "process ownership lock poisoned")?;
    let mut matching = records
        .values()
        .filter(|r| r.pid == pid && !r.reaped.load(Ordering::Acquire));
    let record = matching.next().ok_or("Missing registered Windows Job")?;
    if matching.next().is_some() {
        return Err("Ambiguous Windows Job ownership".into());
    }
    let record = record.clone();
    drop(records);
    super::launch::retain(&record.group)
}

pub(crate) fn begin_exit() -> Result<(), ErrorInput> {
    let mut admission = ADMISSION
        .lock()
        .map_err(|_| "process admission lock poisoned")?;
    if *admission == Admission::Open {
        *admission = Admission::Closing;
    }
    for record in OWNED
        .lock()
        .map_err(|_| "process ownership lock poisoned")?
        .values()
    {
        record.closing.store(true, Ordering::Release);
    }
    Ok(())
}
pub(crate) fn resume_admission() {
    if let Ok(mut admission) = ADMISSION.lock() {
        *admission = Admission::Open;
    }
}
pub(super) fn with_admission<T>(
    cleanup: bool,
    launch: impl FnOnce(bool) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    let admission = ADMISSION
        .lock()
        .map_err(|_| "process admission lock poisoned")?;
    if *admission != Admission::Open && !cleanup {
        return Err(
            crate::control_plane::resource_closing::ResourceClosing::interrupted(
                "Application process owner",
            ),
        );
    }
    launch(*admission != Admission::Open)
}
fn spawn(
    command: &mut Command,
    kind: Kind,
    cleanup: bool,
    #[cfg(windows)] deferred: Option<&mut Option<process_supervisor::Activation>>,
) -> Result<(Child, ProcessActivityGuard), ErrorInput> {
    let (child, registration) = with_admission(cleanup, |closing| {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        #[cfg(windows)]
        process_supervisor::suspend(command);
        let launched = command.spawn();
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(command, 0);
        let child = launched.map_err(ErrorInput::from)?;
        let register = || -> Result<ProcessActivityGuard, ErrorInput> {
            #[cfg(windows)]
            let (group, activation) = process_supervisor::bind_suspended(
                std::os::windows::io::AsHandle::as_handle(&child),
            )?;
            let activity = ProcessActivityGuard::register(
                child.id(),
                kind,
                closing,
                #[cfg(windows)]
                group,
            )?;
            #[cfg(windows)]
            if let Some(slot) = deferred {
                *slot = Some(activation);
            } else {
                activation.resume()?;
            }
            Ok(activity)
        };
        let registration = register();
        Ok((child, registration))
    })?;
    match registration {
        Ok(activity) => Ok((child, activity)),
        Err(error) => Err(super::rollback_launch(child, error)),
    }
}
pub(crate) fn spawn_owned(
    command: &mut Command,
) -> Result<(Child, ProcessActivityGuard), ErrorInput> {
    spawn(
        command,
        Kind::Finite,
        false,
        #[cfg(windows)]
        None,
    )
}
pub(crate) fn spawn_owned_for_cleanup(
    command: &mut Command,
) -> Result<(Child, ProcessActivityGuard), ErrorInput> {
    spawn(
        command,
        Kind::Finite,
        true,
        #[cfg(windows)]
        None,
    )
}
pub(crate) fn spawn_protocol_owned(
    command: &mut Command,
) -> Result<(Child, ProcessActivityGuard), ErrorInput> {
    spawn(
        command,
        Kind::Protocol,
        false,
        #[cfg(windows)]
        None,
    )
}
#[cfg(windows)]
pub(crate) fn spawn_protocol_suspended(
    command: &mut Command,
) -> Result<(Child, ProcessActivityGuard, process_supervisor::Activation), ErrorInput> {
    let mut deferred = None;
    let (child, activity) = spawn(command, Kind::Protocol, false, Some(&mut deferred))?;
    Ok((
        child,
        activity,
        deferred.ok_or("Missing Windows protocol activation")?,
    ))
}
pub(crate) fn active_process_count() -> usize {
    EXECUTOR_COUNT.load(Ordering::Acquire) + super::launch::pending()
}
pub(crate) fn active_process_ids() -> Result<Vec<u32>, ErrorInput> {
    Ok(OWNED
        .lock()
        .map_err(|_| "process ownership lock poisoned")?
        .values()
        .filter(|r| r.executor_owned())
        .map(|r| r.pid)
        .collect())
}
pub(crate) async fn wait_for_idle(timeout: Duration) -> bool {
    tokio::time::timeout(timeout, async {
        while active_process_count() > 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .is_ok()
}
pub(crate) struct ProcessCloseObservation(Vec<Arc<Registration>>, std::sync::OnceLock<Instant>);
pub(crate) fn request_stop(
    mode: crate::control_plane::shutdown::StopMode,
) -> Result<ProcessCloseObservation, ErrorInput> {
    let observation = capture_stop(mode)?;
    notify_stop(&observation, mode)?;
    retry_pending_retirements();
    Ok(observation)
}

pub(super) fn capture_stop(
    mode: crate::control_plane::shutdown::StopMode,
) -> Result<ProcessCloseObservation, ErrorInput> {
    begin_exit()?;
    if super::launch::retry() != 0 {
        return Err("A failed launch is still being reaped".into());
    }
    if mode == crate::control_plane::shutdown::StopMode::Force {
        *ADMISSION
            .lock()
            .map_err(|_| "process admission lock poisoned")? = Admission::Forced;
    }
    let records = OWNED
        .lock()
        .map_err(|_| "process ownership lock poisoned")?
        .values()
        .filter(|record| record.executor_owned())
        .cloned()
        .collect();
    Ok(ProcessCloseObservation(records, std::sync::OnceLock::new()))
}

pub(super) fn notify_stop(
    observation: &ProcessCloseObservation,
    mode: crate::control_plane::shutdown::StopMode,
) -> Result<(), ErrorInput> {
    let force = mode == crate::control_plane::shutdown::StopMode::Force;
    let owned = OWNED
        .lock()
        .map_err(|_| "process ownership lock poisoned")?;
    for record in &observation.0 {
        if !owned
            .get(&record.identity)
            .is_some_and(|current| Arc::ptr_eq(current, record))
        {
            continue;
        }
        record.closing.store(true, Ordering::Release);
        if force {
            record.forced.store(true, Ordering::Release);
        }
        if let Ok(mut failure) = record.failure.lock() {
            failure.take();
        }
        if (cfg!(unix) && record.reaped.load(Ordering::Acquire))
            || record.group_killed.load(Ordering::Acquire)
        {
            continue;
        }
        if !force && record.kind != Kind::Finite {
            continue;
        }
        #[cfg(unix)]
        let result = signal_process_group_checked(
            record.pid,
            if force { libc::SIGKILL } else { libc::SIGTERM },
        );
        #[cfg(windows)]
        let result = if force {
            record.group.request_force().map_err(ErrorInput::from)
        } else {
            continue;
        };
        if let Err(error) = result {
            record.failure(error);
        } else {
            record
                .close_signals
                .fetch_or(if force { 2 } else { 1 }, Ordering::AcqRel);
            if force {
                record.group_killed.store(true, Ordering::Release);
            }
        }
    }
    Ok(())
}

impl ProcessCloseObservation {
    pub(crate) async fn wait_settled(
        &self,
        deadline: Instant,
    ) -> crate::control_plane::shutdown::CloseReport {
        let deadline = *self.1.get_or_init(|| deadline);
        loop {
            let report = self.report();
            if report.settled() || Instant::now() >= deadline {
                return report;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
    fn report(&self) -> crate::control_plane::shutdown::CloseReport {
        use crate::control_plane::shutdown::{CloseFailure, CloseReport};
        let owned = match OWNED.lock() {
            Ok(owned) => owned,
            Err(_) => return CloseReport::failed("process ownership lock poisoned".into()),
        };
        let mut report = CloseReport::default();
        for record in &self.0 {
            if !owned
                .get(&record.identity)
                .is_some_and(|current| Arc::ptr_eq(current, record))
            {
                continue;
            }
            report.pending.push(format!(
                "Managed process PID {} is still closing",
                record.pid
            ));
            match record.failure.lock() {
                Ok(error) => {
                    if let Some(error) = error.as_ref() {
                        report.failures.push(CloseFailure {
                            resource: None,
                            summary: format!("Managed process PID {} failed to close", record.pid),
                            error: error.clone(),
                        });
                    }
                }
                Err(_) => report.failures.push(CloseFailure {
                    resource: None,
                    summary: "Process diagnostic unavailable".into(),
                    error: "process diagnostic lock poisoned".into(),
                }),
            }
        }
        report
    }
}
#[cfg(test)]
pub(crate) async fn request_close(timeout: Duration) -> Result<Vec<u32>, ErrorInput> {
    request_stop(crate::control_plane::shutdown::StopMode::Normal)?
        .wait_settled(Instant::now() + timeout)
        .await;
    close_result()
}
#[cfg(test)]
pub(crate) async fn force_close(timeout: Duration) -> Result<Vec<u32>, ErrorInput> {
    request_stop(crate::control_plane::shutdown::StopMode::Force)?
        .wait_settled(Instant::now() + timeout)
        .await;
    close_result()
}
#[cfg(test)]
fn close_result() -> Result<Vec<u32>, ErrorInput> {
    let owned = OWNED
        .lock()
        .map_err(|_| "process ownership lock poisoned")?;
    let mut pending = Vec::new();
    let mut failures = Vec::new();
    for record in owned.values().filter(|record| record.executor_owned()) {
        pending.push(record.pid);
        match record.failure.lock() {
            Ok(error) => {
                if let Some(error) = error.as_ref() {
                    failures.push(error.clone());
                }
            }
            Err(_) => failures.push("process diagnostic lock poisoned".into()),
        }
    }
    if failures.is_empty() {
        Ok(pending)
    } else {
        Err(ErrorInput::combined(
            "Managed process cleanup failed",
            failures,
        ))
    }
}

pub(crate) fn retire_owned_child(child: Child, activity: ProcessActivityGuard) {
    retire_owned_child_with_readers(child, activity, Vec::new());
}

pub(crate) fn retire_owned_child_with_readers(
    mut child: Child,
    activity: ProcessActivityGuard,
    readers: Vec<ProcessReader>,
) {
    child.stdin.take();
    if let Err(error) = activity.try_wait(&mut child) {
        activity.record_failure(error);
    }
    *activity.0.retirement.lock() = Some(RetiredChild { child, readers });
    if !activity.0.retired.swap(true, Ordering::AcqRel) && activity.0.kind == Kind::Protocol {
        EXECUTOR_COUNT.fetch_add(1, Ordering::AcqRel);
    }
    if let Err(error) = activity.implicit_cleanup() {
        activity.record_failure(error);
    }
    if !activity.is_closing() || activity.0.forced.load(Ordering::Acquire) {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match poll_retired_now(&activity.0) {
                Ok(true) => {
                    activity.0.retirement.lock().take();
                    return;
                }
                Ok(false) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Ok(false) => break,
                Err(error) => {
                    activity.record_failure(error);
                    break;
                }
            }
        }
    }
    receive_retirement(activity);
}

fn poll_retired_now(record: &Registration) -> Result<bool, ErrorInput> {
    let mut slot = record.retirement.lock();
    let Some(owner) = slot.as_mut() else {
        return Ok(true);
    };
    let reaped = {
        let _owned = OWNED
            .lock()
            .map_err(|_| "process ownership lock poisoned")?;
        let status = owner.child.try_wait().map_err(ErrorInput::from)?;
        if status.is_some() {
            record.reaped.store(true, Ordering::Release);
        }
        status.is_some()
    };
    if !reaped {
        return Ok(false);
    }
    #[cfg(windows)]
    if !record.group.is_empty()? {
        return Ok(false);
    }
    let mut pending = Vec::new();
    for mut reader in std::mem::take(&mut owner.readers) {
        match reader.try_finish() {
            Some(Ok(())) => {}
            Some(Err(_)) => {}
            None => pending.push(reader),
        }
    }
    owner.readers = pending;
    Ok(owner.readers.is_empty())
}

async fn reap_retired(record: Arc<Registration>) -> Result<(), ErrorInput> {
    loop {
        if poll_retired_now(&record)? {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn receive_retirement(activity: ProcessActivityGuard) {
    if activity.0.receiving.swap(true, Ordering::AcqRel) {
        return;
    }
    let record = Arc::clone(&activity.0);
    let work_record = Arc::clone(&record);
    let work = async move { super::tasks::outcome(reap_retired(work_record).await) };
    let received_record = Arc::clone(&record);
    let settle = move |outcome: Result<Result<(), ErrorInput>, sdable_core::error::ScopedError>| async move {
        let record = received_record;
        let _reception = ReceptionGuard(Arc::clone(&record));
        if let Err(error) = outcome.map_err(ErrorInput::from).and_then(|result| result) {
            activity.record_failure(error.clone());
            super::tasks::report(ErrorScope::named("processTaskFailed").capture(error));
        }
        if matches!(poll_retired_now(&record), Ok(true)) {
            record.retirement.lock().take();
        }
        drop(activity);
        Ok(())
    };
    if let Err(rejected) =
        super::tasks::try_submit("processRetirement", TaskLifetime::Shutdown, work, settle)
    {
        record.receiving.store(false, Ordering::Release);
        record.failure(rejected.error.clone().into());
        super::tasks::report(rejected.error);
    }
}

fn retry_pending_retirements() {
    let pending = match OWNED.lock() {
        Ok(owned) => owned.values().cloned().collect::<Vec<_>>(),
        Err(_) => return,
    };
    for record in pending {
        if record.receiving.load(Ordering::Acquire) {
            continue;
        }
        let output = record.output_owner.lock().clone();
        if let Some(output) = output {
            super::output::retry_cleanup(output);
        } else if record.retirement.lock().is_some() {
            receive_retirement(ProcessActivityGuard(record));
        }
    }
}

#[cfg(test)]
#[path = "ownership/tests.rs"]
mod tests;

pub(crate) fn wait_owned_child(child: &mut Child, timeout: Duration) -> Result<bool, ErrorInput> {
    let deadline = Instant::now() + timeout;
    loop {
        if child.try_wait().map_err(ErrorInput::from)?.is_some() {
            return Ok(true);
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
pub(crate) fn force_owned_child(child: &mut Child, timeout: Duration) -> Result<bool, ErrorInput> {
    #[cfg(unix)]
    {
        if child.try_wait()?.is_some() {
            return Ok(true);
        }
        signal_process_group_checked(child.id(), libc::SIGKILL)?;
        wait_owned_child(child, timeout)
    }
    #[cfg(windows)]
    {
        let deadline = Instant::now() + timeout;
        let record = {
            let owned = OWNED
                .lock()
                .map_err(|_| "process ownership lock poisoned")?;
            use std::os::windows::io::AsHandle;
            let mut registered = None;
            for candidate in owned.values().filter(|record| record.pid == child.id()) {
                if candidate.group.contains(child.as_handle())? {
                    if registered.is_some() {
                        return Err("Ambiguous Windows Job ownership".into());
                    }
                    registered = Some(candidate.clone());
                }
            }
            registered.ok_or("Missing Windows Job registration")?
        };
        if !record.group.force(deadline)? {
            return Ok(false);
        }
        wait_owned_child(child, deadline.saturating_duration_since(Instant::now()))
    }
}
#[cfg(unix)]
fn signal_process_group_checked(pid: u32, signal: libc::c_int) -> Result<(), ErrorInput> {
    if pid > 0 && unsafe { libc::kill(-(pid as libc::pid_t), signal) } != 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(ErrorInput::from(error)
                .context(format!("Could not signal owned process group {pid}")));
        }
    }
    Ok(())
}
