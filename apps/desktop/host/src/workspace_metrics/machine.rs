use super::*;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    ffi::{CStr, CString},
    path::Path,
};

unsafe extern "C" {
    fn sdable_machine(
        root: *const libc::c_char,
        paths: *const *const libc::c_char,
        count: usize,
    ) -> *mut libc::c_char;
    fn sdable_births(pids: *mut u32, births: *mut i64, capacity: i32) -> i32;
    fn sdable_counters(pid: u32, birth: i64, values: *mut u64) -> i32;
}

pub(crate) fn load(root: &Path, workspaces: Vec<std::path::PathBuf>) -> Result<Value, ErrorInput> {
    let path =
        CString::new(root.as_os_str().as_encoded_bytes()).map_err(|_| "Invalid data location")?;
    let paths = workspaces
        .iter()
        .filter_map(|w| CString::new(w.as_os_str().as_encoded_bytes()).ok())
        .collect::<Vec<_>>();
    let pointers = paths.iter().map(|p| p.as_ptr()).collect::<Vec<_>>();
    let raw = unsafe { sdable_machine(path.as_ptr(), pointers.as_ptr(), pointers.len()) };
    if raw.is_null() {
        return Err("Host metrics unavailable".into());
    }
    let result = serde_json::from_slice::<Value>(unsafe { CStr::from_ptr(raw) }.to_bytes());
    unsafe { libc::free(raw.cast()) };
    let mut value = result.map_err(ErrorInput::from)?;
    value["at"] = json!(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(ErrorInput::source)?
            .as_millis()
    );
    Ok(value)
}

type Births = BTreeMap<u32, i64>;
pub(crate) fn births() -> Result<Births, ErrorInput> {
    const LIMIT: usize = 65536;
    let mut ids = vec![0; LIMIT];
    let mut starts = vec![0; LIMIT];
    let n = unsafe { sdable_births(ids.as_mut_ptr(), starts.as_mut_ptr(), LIMIT as i32) };
    if n <= 0 {
        return Err("Cannot establish process creation times".into());
    }
    Ok(ids
        .into_iter()
        .zip(starts)
        .take(n as usize)
        .filter(|(_, start)| *start > 0)
        .collect())
}

pub(crate) async fn capture() -> Result<Snapshot, ErrorInput> {
    collect_snapshot(process_sample_command()).await
}

pub(crate) struct Census<'a> {
    sample: &'a Snapshot,
    stable: Births,
    claims: BTreeMap<u32, BTreeSet<usize>>,
}
impl<'a> Census<'a> {
    pub(crate) fn new(sample: &'a Snapshot, mut stable: Births) -> Result<Self, ErrorInput> {
        let after = births()?;
        stable.retain(|pid, start| after.get(pid) == Some(start));
        Ok(Self {
            sample,
            stable,
            claims: BTreeMap::new(),
        })
    }
    pub(crate) fn claim(&mut self, index: usize, metrics: &Metrics) {
        for process in &metrics.processes {
            self.claims.entry(process.pid).or_default().insert(index);
        }
    }
    fn descendants(&self, root: u32) -> BTreeSet<u32> {
        let mut ids = BTreeSet::from([root]);
        loop {
            let before = ids.len();
            for row in &self.sample.rows {
                if ids.contains(&row.parent) && !row.identity.status.starts_with('Z') {
                    ids.insert(row.identity.pid);
                }
            }
            if ids.len() == before {
                return ids;
            }
        }
    }
    pub(crate) fn agent(&mut self, index: usize, pid: u32, start: Option<i64>) -> bool {
        if start.is_none() || self.stable.get(&pid).copied() != start {
            return false;
        }
        let mut pids = self.descendants(pid);
        pids.extend(
            self.sample
                .rows
                .iter()
                .filter(|r| r.identity.group == pid)
                .map(|r| r.identity.pid),
        );
        for id in pids {
            self.claims.entry(id).or_default().insert(index);
        }
        true
    }
    pub(crate) fn report(self, mut groups: Vec<Value>) -> Result<Value, ErrorInput> {
        let host = std::process::id();
        let app = self.descendants(host);
        let mut rows = Vec::new();
        let mut missed = 0;
        let mut limited = 0;
        for row in &self.sample.rows {
            let pid = row.identity.pid;
            if row.identity.status.starts_with('Z') {
                continue;
            }
            let claims = self.claims.get(&pid);
            let kind = match claims {
                Some(set) if set.len() > 1 => "shared",
                Some(_) => "work",
                None if pid == host => "host",
                None if app.contains(&pid) => "unassigned",
                None => continue,
            };
            let Some(&birth) = self.stable.get(&pid) else {
                // ps starts after the first identity snapshot and observes itself.
                if row.parent != host
                    || Path::new(&row.metric.name).file_name() != Some("ps".as_ref())
                {
                    missed += 1;
                }
                continue;
            };
            let mut bytes = [0u64; 4];
            let counters = unsafe { sdable_counters(pid, birth, bytes.as_mut_ptr()) } != 0;
            if !counters {
                limited += 1
            }
            let owners = claims.into_iter().flatten().copied().collect::<Vec<_>>();
            for &index in &owners {
                if let Some(group) = groups.get_mut(index) {
                    group["measured"] = json!(true);
                    if owners.len() > 1 {
                        group["shared"] = json!(true);
                    }
                }
            }
            let name = Path::new(&row.metric.name)
                .file_name()
                .and_then(|v| v.to_str())
                .unwrap_or("—");
            rows.push(json!({"pid":pid,"birth":birth,"parent":row.parent,"kind":kind,"descendant":pid!=host && app.contains(&pid),
                "owner":if owners.len()==1 {owners.first()} else {None},
                "name":name.chars().take(96).collect::<String>(),"cpu":row.metric.cpu_cores,
                "rss":row.metric.rss_bytes,"read":counters.then_some(bytes[0]),"write":counters.then_some(bytes[1]),
                "cpuMs":counters.then_some(bytes[2]/1_000_000),"footprint":counters.then_some(bytes[3])}));
        }
        if !rows.iter().any(|row| row["kind"] == "host") {
            return Err("Host process unavailable".into());
        }
        Ok(
            json!({"at":self.sample.sampled_at_ms,"groups":groups,"rows":rows,"scanned":self.sample.rows.len(),"missed":missed,"limited":limited}),
        )
    }
}
