use sdable_core::error::ErrorInput;
use std::process::Command;

pub(super) fn configure(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
}

#[cfg(target_os = "macos")]
mod native {
    use super::*;
    use std::{collections::BTreeMap, mem};

    use crate::process_observation::{Identity, Member, observe};

    pub(super) fn group(pgid: u32) -> Result<Vec<i32>, ErrorInput> {
        let mut capacity = 64;
        loop {
            let mut pids = vec![0_i32; capacity];
            unsafe {
                *libc::__error() = 0;
            }
            let count = unsafe {
                libc::proc_listpids(2, pgid, pids.as_mut_ptr().cast(), (capacity * 4) as i32)
            };
            if count < 0 || count == 0 && unsafe { *libc::__error() } != 0 {
                return Err(ErrorInput::source(std::io::Error::last_os_error()));
            }
            let count = count as usize / mem::size_of::<i32>();
            if count < capacity {
                return Ok(pids
                    .into_iter()
                    .take(count)
                    .filter(|pid| *pid > 1)
                    .collect());
            }
            capacity *= 2;
            if capacity > 65536 {
                return Err("ACP controlled group exceeds observable bound".into());
            }
        }
    }
    pub(super) struct Scope {
        pub(super) root: Identity,
        known: BTreeMap<i32, Identity>,
        completed: BTreeMap<i32, Identity>,
        root_reaped: bool,
        unknown: bool,
    }
    impl Scope {
        pub(super) fn new(pid: u32) -> Result<Self, ErrorInput> {
            let root =
                observe(pid as i32)?.ok_or("ACP root identity unavailable before publication")?;
            if root.group != pid {
                return Err("ACP launch did not establish its dedicated process group".into());
            }
            let mut scope = Self {
                root: root.identity,
                known: BTreeMap::new(),
                completed: BTreeMap::new(),
                root_reaped: false,
                unknown: false,
            };
            scope.known.insert(pid as i32, root.identity);
            Ok(scope)
        }
        pub(super) fn root_reaped(&mut self) {
            self.root_reaped = true;
        }
        fn register(&mut self, member: Member) {
            self.known.insert(member.identity.pid, member.identity);
            if member.status == libc::SZOMB {
                self.completed.insert(member.identity.pid, member.identity);
            }
        }
        pub(super) fn refresh(&mut self) -> Result<bool, ErrorInput> {
            self.refresh_with(observe, group)
        }
        fn refresh_with(
            &mut self,
            mut read: impl FnMut(i32) -> Result<Option<Member>, ErrorInput>,
            mut enumerate: impl FnMut(u32) -> Result<Vec<i32>, ErrorInput>,
        ) -> Result<bool, ErrorInput> {
            let mut errors = Vec::new();
            let mut observations = BTreeMap::new();
            let mut anchor_failed = false;
            let anchored = if self.root_reaped {
                false
            } else {
                match read(self.root.pid) {
                    Ok(member) => {
                        observations.insert(self.root.pid, member);
                        let matches = member.is_some_and(|member| {
                            member.identity == self.root && member.group == self.root.pid as u32
                        });
                        if !matches {
                            self.unknown = true;
                            errors.push("ACP root identity lost or replaced; original group cannot be adopted".into());
                        }
                        matches
                    }
                    Err(error) => {
                        anchor_failed = true;
                        errors.push(error);
                        false
                    }
                }
            };
            let pids = match enumerate(self.root.pid as u32) {
                Ok(pids) => pids,
                Err(error) => {
                    errors.push(error);
                    Vec::new()
                }
            };
            let mut pending = pids;
            pending.extend(self.known.iter().filter_map(|(pid, identity)| {
                (self.completed.get(pid) != Some(identity)).then_some(*pid)
            }));
            pending.sort_unstable();
            pending.dedup();
            for pid in pending {
                if pid == self.root.pid {
                    continue;
                }
                match read(pid) {
                    Ok(member) => {
                        observations.insert(pid, member);
                    }
                    Err(error) => errors.push(error),
                }
            }
            let members = observations
                .values()
                .flatten()
                .filter(|member| member.group == self.root.pid as u32)
                .copied()
                .collect::<Vec<_>>();
            if anchored {
                for member in &members {
                    self.register(*member);
                }
            } else {
                let mut changed = true;
                while changed {
                    changed = false;
                    for member in &members {
                        if self.known.contains_key(&member.identity.pid) {
                            continue;
                        }
                        if members.iter().any(|parent| {
                            parent.identity.pid == member.parent as i32
                                && self.known.get(&parent.identity.pid) == Some(&parent.identity)
                        }) {
                            self.register(*member);
                            changed = true;
                        }
                    }
                }
                if !anchor_failed
                    && errors.is_empty()
                    && members.iter().any(|member| {
                        self.known.get(&member.identity.pid) != Some(&member.identity)
                    })
                {
                    self.unknown = true;
                }
            }
            for (pid, identity) in &self.known {
                if observations.get(pid).is_some_and(|entry| {
                    entry.is_none_or(|member| {
                        member.identity != *identity || member.status == libc::SZOMB
                    })
                }) {
                    self.completed.insert(*pid, *identity);
                }
            }
            let mut live = false;
            for identity in self.known.values() {
                if let Some(Some(member)) = observations.get(&identity.pid) {
                    if member.identity != *identity {
                        continue;
                    }
                    if member.group != self.root.pid as u32 && member.status != libc::SZOMB {
                        self.unknown = true;
                    }
                    live |= member.status != libc::SZOMB;
                }
            }
            if errors.is_empty() {
                if live || self.unknown {
                    return Ok(false);
                }
                let mut complete = true;
                for pid in enumerate(self.root.pid as u32)? {
                    match read(pid) {
                        Ok(None) => {}
                        Ok(Some(member)) => {
                            let registered = self.known.get(&pid) == Some(&member.identity);
                            complete &= registered
                                && member.group == self.root.pid as u32
                                && member.status == libc::SZOMB;
                            if anchored && member.group == self.root.pid as u32 {
                                self.register(member);
                            } else if registered && member.status != libc::SZOMB {
                                self.unknown = true;
                            }
                        }
                        Err(error) => errors.push(error),
                    }
                }
                if errors.is_empty() {
                    Ok(complete)
                } else {
                    Err(ErrorInput::combined(
                        "ACP final process observation failed",
                        errors,
                    ))
                }
            } else {
                Err(ErrorInput::combined(
                    "ACP controlled process observation failed",
                    errors,
                ))
            }
        }
        fn signal(identity: Identity, group: u32, signal: i32) -> Result<(), ErrorInput> {
            let Some(member) = observe(identity.pid)? else {
                return Ok(());
            };
            if member.identity != identity || member.status == libc::SZOMB {
                return Ok(());
            }
            if member.group != group {
                return Err(
                    "Registered ACP process left its supported controlled group; force refused"
                        .into(),
                );
            }
            if unsafe { libc::kill(identity.pid, signal) } != 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::ESRCH) {
                    return Err(ErrorInput::source(error));
                }
            }
            Ok(())
        }
        fn close_stopped(
            frozen: &[Identity],
            settled: &mut Vec<Identity>,
            mut read: impl FnMut(i32) -> Result<Option<Member>, ErrorInput>,
            mut kill: impl FnMut(Identity) -> Result<(), ErrorInput>,
        ) -> Vec<ErrorInput> {
            let mut errors = Vec::new();
            for identity in frozen {
                if settled.contains(identity) {
                    continue;
                }
                match read(identity.pid) {
                    Ok(Some(member))
                        if member.identity == *identity && member.status != libc::SZOMB =>
                    {
                        if member.status != libc::SSTOP {
                            continue;
                        }
                        if let Err(error) = kill(*identity) {
                            errors.push(error);
                        }
                    }
                    Err(error) => errors.push(error),
                    _ => {}
                }
                settled.push(*identity);
            }
            errors
        }
        pub(super) fn force(&mut self, deadline: std::time::Instant) -> Result<bool, ErrorInput> {
            use std::{
                thread,
                time::{Duration, Instant},
            };
            let mut errors = Vec::new();
            let mut observation_failed = false;
            if let Err(error) = self.refresh() {
                errors.push(error);
                observation_failed = true;
            }
            let mut attempted = Vec::new();
            let mut frozen = Vec::new();
            let mut settled = Vec::new();
            let complete = loop {
                for identity in self.known.values().copied().collect::<Vec<_>>() {
                    if attempted.contains(&identity)
                        || self.completed.get(&identity.pid) == Some(&identity)
                    {
                        continue;
                    }
                    if Instant::now() >= deadline {
                        break;
                    }
                    attempted.push(identity);
                    if let Err(error) = Self::signal(identity, self.root.pid as u32, libc::SIGSTOP)
                    {
                        errors.push(error);
                        continue;
                    }
                    frozen.push(identity);
                }
                errors.extend(Self::close_stopped(
                    &frozen,
                    &mut settled,
                    observe,
                    |identity| Self::signal(identity, self.root.pid as u32, libc::SIGKILL),
                ));
                if !observation_failed {
                    match self.refresh() {
                        Ok(true) => break true,
                        Err(error) => {
                            errors.push(error);
                            observation_failed = true;
                        }
                        Ok(false) => {}
                    }
                }
                if observation_failed
                    && frozen.iter().all(|id| settled.contains(id))
                    && self
                        .known
                        .values()
                        .all(|id| attempted.contains(id) || self.completed.get(&id.pid) == Some(id))
                {
                    break false;
                }
                if Instant::now() >= deadline {
                    break false;
                }
                thread::sleep(Duration::from_millis(5));
            };
            for identity in frozen {
                if let Err(error) = Self::signal(identity, self.root.pid as u32, libc::SIGCONT) {
                    errors.push(error);
                }
            }
            if errors.is_empty() {
                Ok(complete)
            } else {
                Err(ErrorInput::combined(
                    "ACP controlled force close failed",
                    errors,
                ))
            }
        }
    }
    #[cfg(test)]
    mod tests;
}

pub(super) struct ProcessScope {
    #[cfg(target_os = "macos")]
    native: native::Scope,
}
impl ProcessScope {
    #[cfg(target_os = "macos")]
    pub(super) fn root_identity(&self) -> crate::process_observation::Identity {
        self.native.root
    }

    // A saved identity can veto a competing writer, never authorize a signal.
    #[cfg(target_os = "macos")]
    pub(super) fn previous_group_gone(
        root: crate::process_observation::Identity,
    ) -> Result<bool, ErrorInput> {
        use crate::process_observation::observe;
        if let Some(current) = observe(root.pid)? {
            if current.identity != root {
                // The OS cannot reuse a process group leader PID while its group exists.
                return Ok(true);
            }
            if current.status != libc::SZOMB {
                return Ok(false);
            }
        }
        for pid in native::group(root.pid as u32)? {
            if observe(pid)?.is_some_and(|m| m.group == root.pid as u32 && m.status != libc::SZOMB)
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn establish(pid: u32) -> Result<Self, ErrorInput> {
        #[cfg(target_os = "macos")]
        {
            Ok(Self {
                native: native::Scope::new(pid)?,
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = pid;
            Ok(Self {})
        }
    }
    pub(super) fn observe(&mut self) -> Result<bool, ErrorInput> {
        #[cfg(target_os = "macos")]
        {
            self.native.refresh()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Err("ACP controlled resource verification is unavailable on this platform".into())
        }
    }
    pub(super) fn root_reaped(&mut self) {
        #[cfg(target_os = "macos")]
        self.native.root_reaped();
    }
    pub(super) fn force(&mut self, deadline: std::time::Instant) -> Result<bool, ErrorInput> {
        #[cfg(target_os = "macos")]
        {
            self.native.force(deadline)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = deadline;
            Err("Verified ACP force close is unavailable on this platform".into())
        }
    }
}
