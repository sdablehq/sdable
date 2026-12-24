use std::{
    io,
    os::unix::process::{CommandExt, ExitStatusExt},
    process::{Child, Command, ExitStatus},
};

pub struct Group {
    leader: u32,
}

impl Group {
    pub fn leader(&self) -> u32 {
        self.leader
    }
}

pub fn spawn(command: &mut Command) -> io::Result<super::Launch> {
    let child = command.process_group(0).spawn()?;
    let leader = child.id();
    Ok(super::Launch::Started(child, Group { leader }))
}

pub fn child_exited(child: &Child) -> io::Result<bool> {
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    let result = unsafe {
        libc::waitid(
            libc::P_PID,
            child.id() as libc::id_t,
            &mut info,
            libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
        )
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { info.si_pid() } != 0)
}

pub fn forced_exit(status: ExitStatus) -> bool {
    status.signal() == Some(libc::SIGKILL)
}
