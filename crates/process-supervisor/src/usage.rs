//! Only inspect verified Job members, never the system-wide process table.
use super::*;
use std::os::windows::io::AsHandle;
use windows_sys::Win32::{
    Foundation::{ERROR_INVALID_PARAMETER, FILETIME},
    System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        SystemInformation::GetSystemTimeAsFileTime,
        Threading::{
            GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW,
        },
    },
};

pub struct Usage {
    pub pid: u32,
    pub created: u64,
    pub name: String,
    pub cpu_cores: f64,
    pub rss_bytes: u64,
}

fn ticks(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}
impl Group {
    pub fn usage(&self) -> io::Result<Vec<Usage>> {
        let mut rows = Vec::new();
        for (pid, created) in self.members()? {
            let raw = unsafe {
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                    0,
                    pid,
                )
            };
            if raw.is_null() {
                let error = io::Error::last_os_error();
                if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32)
                    && !self.members()?.iter().any(|m| m.0 == pid)
                {
                    continue;
                }
                return Err(error);
            }
            let process = unsafe { OwnedHandle::from_raw_handle(raw) };
            if !self.contains(process.as_handle())? || persistent::birth(raw)? != created {
                return Err(io::Error::other(
                    "Windows Job member changed while sampling",
                ));
            }
            let mut memory = PROCESS_MEMORY_COUNTERS::default();
            let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            let mut path = vec![0u16; 32768];
            let mut len = path.len() as u32;
            let [mut birth, mut end, mut kernel, mut user, mut now] = [FILETIME::default(); 5];
            if unsafe {
                GetProcessTimes(raw, &mut birth, &mut end, &mut kernel, &mut user) == 0
                    || K32GetProcessMemoryInfo(raw, &mut memory, size) == 0
                    || QueryFullProcessImageNameW(
                        raw,
                        PROCESS_NAME_WIN32,
                        path.as_mut_ptr(),
                        &mut len,
                    ) == 0
            } {
                let error = io::Error::last_os_error();
                if unsafe { WaitForSingleObject(raw, 0) } == WAIT_OBJECT_0 {
                    continue;
                }
                return Err(error);
            }
            unsafe { GetSystemTimeAsFileTime(&mut now) };
            let elapsed = ticks(now).saturating_sub(created);
            if elapsed == 0 {
                continue;
            }
            let path = String::from_utf16_lossy(&path[..len as usize]);
            rows.push(Usage {
                pid,
                created,
                name: path.rsplit('\\').next().unwrap_or_default().to_owned(),
                cpu_cores: (ticks(kernel) + ticks(user)) as f64 / elapsed as f64,
                rss_bytes: memory.WorkingSetSize as u64,
            });
        }
        Ok(rows)
    }
}
