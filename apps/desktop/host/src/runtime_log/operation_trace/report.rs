use super::*;
use std::{
    collections::{HashMap, HashSet},
    fs::OpenOptions,
    io::{self, Read},
    path::Path,
};

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Input {
    pub rows: Vec<Row>,
    pub bytes: u64,
    pub dropped: u64,
    pub degraded: bool,
    pub invalid: usize,
    pub unreadable: Vec<String>,
    pub files: usize,
    pub missing: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Report {
    run: String,
    build: String,
    read_at: u64,
    enabled: bool,
    limit: u64,
    summary: summary::Summary,
    #[serde(flatten)]
    input: Input,
}

fn valid(row: &Row) -> bool {
    fn safe_fault(f: &Fault) -> bool {
        f.id.as_ref().is_none_or(|v| uuid(v).is_some()) && f.handling.iter().all(safe_fault)
    }
    !row.run.is_empty()
        && row.run.len() <= 64
        && row.run.bytes().all(|c| c.is_ascii_digit() || c == b':')
        && row.at < 8_640_000_000_000_000
        && [&row.trace, &row.span]
            .into_iter()
            .chain(row.channel.iter())
            .chain(row.link.iter())
            .chain(row.page.iter())
            .all(|v| uuid(v).is_some())
        && [&row.source, &row.operation, &row.stage, &row.outcome]
            .into_iter()
            .all(|v| !v.is_empty() && label(v) == *v)
        && row.fault.as_ref().is_none_or(safe_fault)
}

pub(super) fn files(path: &Path) -> Input {
    let mut input = Input::default();
    let mut backup = path.as_os_str().to_owned();
    backup.push(".1");
    for (which, path) in [("retained", Path::new(&backup)), ("active", path)] {
        let mut options = OpenOptions::new();
        store::private(&mut options);
        let mut bytes = Vec::new();
        match options
            .read(true)
            .open(path)
            .and_then(|file| file.take(store::MAX_FILE + 1).read_to_end(&mut bytes))
        {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if which == "active" {
                    input.missing = true;
                }
                continue;
            }
            Err(e) => {
                input.unreadable.push(format!("{which}: {:?}", e.kind()));
                continue;
            }
            Ok(_) => {}
        }
        input.files += 1;
        input.bytes += bytes.len() as u64;
        if bytes.len() as u64 > store::MAX_FILE {
            input.unreadable.push(format!("{which}: oversized"));
            continue;
        }
        for line in bytes.split(|&c| c == b'\n').filter(|line| !line.is_empty()) {
            if line.len() > 64 * 1024 {
                input.invalid += 1;
                continue;
            }
            match serde_json::from_slice::<Row>(line) {
                Ok(row) if valid(&row) => input.rows.push(row),
                _ => input.invalid += 1,
            }
        }
    }
    input
}

impl Input {
    pub(super) fn prepare(&mut self) {
        let mut seen = HashSet::new();
        self.rows
            .retain(|r| seen.insert((r.run.clone(), r.span.clone())));
        self.rows.sort_by_key(|r| r.at);
        // Link only the exact client request within the same run. Ambiguous
        // client keys must not attach a receipt to either host operation.
        let mut links = HashMap::new();
        let mut long_waits = HashSet::new();
        for r in &self.rows {
            if r.expected_wait {
                long_waits.insert((r.run.clone(), r.trace.clone()));
            }
            if r.stage == "request"
                && let Some(link) = &r.link
            {
                links
                    .entry((r.run.clone(), link.clone()))
                    .and_modify(|v| *v = None)
                    .or_insert(Some((r.trace.clone(), r.operation.clone())));
            }
        }
        for r in &mut self.rows {
            if r.source == "page"
                && let Some(link) = &r.link
                && let Some(Some((trace, operation))) = links.get(&(r.run.clone(), link.clone()))
            {
                r.trace.clone_from(trace);
                r.operation.clone_from(operation);
            }
            if matches!(
                r.stage.as_str(),
                "reply" | "execute" | "received" | "rejected" | "unconfirmed"
            ) && long_waits.contains(&(r.run.clone(), r.trace.clone()))
            {
                r.expected_wait = true;
            }
        }
    }
}

pub(crate) fn read(history: bool, minutes: u32) -> io::Result<Report> {
    let store = STORE
        .get()
        .ok_or_else(|| io::Error::other("Trace unavailable"))?;
    let mut input = store.read()?;
    let read_at = now();
    input.prepare();
    input.rows.retain(|r| {
        (r.run != store.run) == history
            && (minutes == 0
                || (read_at.saturating_sub(u64::from(minutes) * 60000)..=read_at).contains(&r.at))
    });
    let summary = summary::summarize(&input.rows, 30);
    Ok(Report {
        run: store.run.clone(),
        build: store.build.clone(),
        read_at,
        enabled: store.enabled,
        limit: store.limit,
        summary,
        input,
    })
}
