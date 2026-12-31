use super::*;
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
};

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Stat {
    name: String,
    count: usize,
    failures: usize,
    interrupted: usize,
    per_minute: Option<f64>,
    mean_us: u64,
    p50_us: u64,
    p90_us: u64,
    max_us: u64,
    #[serde(skip)]
    samples: Vec<u64>,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct Summary {
    first: Option<u64>,
    last: Option<u64>,
    observations: usize,
    error_ids: usize,
    warnings: usize,
    unconfirmed: usize,
    failures: usize,
    interrupted: usize,
    slow: usize,
    hidden: usize,
    top: Vec<Stat>,
}

pub(super) fn summarize(rows: &[Row], limit: usize) -> Summary {
    let mut s = Summary::default();
    let mut ids = HashSet::new();
    let mut groups = BTreeMap::new();
    for row in rows {
        s.observations += 1;
        if let Some(id) = row.fault.as_ref().and_then(|f| f.id.as_ref()) {
            ids.insert(id);
        }
        let failed = row.outcome == "failed" || row.fault.is_some();
        s.unconfirmed += usize::from(row.outcome == "unconfirmed");
        let interrupted = row.outcome == "interrupted";
        s.failures += usize::from(failed);
        s.interrupted += usize::from(interrupted);
        s.warnings += usize::from(
            row.dropped.is_some()
                || matches!(row.outcome.as_str(), "delayed" | "unknown" | "refused"),
        );
        if row.stage == "request" || row.stage == "sending" {
            continue;
        }
        s.first = s.first.or(Some(row.at));
        s.last = Some(row.at);
        if row.duration_us >= 1_000_000 && !interrupted && !row.expected_wait {
            s.slow += 1;
        }
        let name = format!("{} · {} · {}", row.source, row.operation, row.stage);
        let stat = groups.entry(name.clone()).or_insert_with(|| Stat {
            name,
            ..Stat::default()
        });
        stat.samples.push(row.duration_us);
        stat.failures += usize::from(failed);
        stat.interrupted += usize::from(interrupted);
    }
    s.error_ids = ids.len();
    let window = s
        .last
        .unwrap_or_default()
        .saturating_sub(s.first.unwrap_or_default());
    for (_, mut stat) in groups {
        let times = &mut stat.samples;
        times.sort_unstable();
        stat.count = times.len();
        stat.mean_us =
            (times.iter().map(|v| u128::from(*v)).sum::<u128>() / times.len() as u128) as u64;
        stat.p50_us = times[times.len().div_ceil(2) - 1];
        stat.p90_us = times[(times.len() * 9).div_ceil(10) - 1];
        stat.max_us = times[times.len() - 1];
        stat.per_minute = (window > 0).then(|| stat.count as f64 * 60000.0 / window as f64);
        s.top.push(stat);
    }
    s.top.sort_by_key(|r| std::cmp::Reverse(r.count));
    s.hidden = s.top.len().saturating_sub(limit);
    s.top.truncate(limit);
    s
}

/// Reads a chosen file and its sibling, without initializing the app or its storage.
pub(crate) fn offline() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next()?.to_str()? != "--diagnostics-summary" {
        return None;
    }
    let usage = "--diagnostics-summary <operations.ndjson> [minutes, 0=all] [limit]";
    let Some(path) = args.next() else {
        eprintln!("{usage}");
        return Some(2);
    };
    let minutes = args
        .next()
        .map_or(Some(0), |v| v.to_str()?.parse::<u32>().ok());
    let limit = args
        .next()
        .map_or(Some(25), |v| v.to_str()?.parse::<usize>().ok());
    let (Some(minutes), Some(limit)) = (minutes, limit) else {
        eprintln!("{usage}");
        return Some(2);
    };
    if args.next().is_some() || limit == 0 {
        eprintln!("{usage}");
        return Some(2);
    }
    let mut input = report::files(Path::new(&path));
    input.prepare();
    let end = now();
    if minutes > 0 {
        input
            .rows
            .retain(|r| (end.saturating_sub(u64::from(minutes) * 60000)..=end).contains(&r.at));
    }
    let summary = summarize(&input.rows, limit);
    let output = serde_json::json!({"summary":summary,"files":input.files,"missing":input.missing,"invalid":input.invalid,"unreadable":input.unreadable});
    if serde_json::to_writer_pretty(std::io::stdout().lock(), &output).is_err() {
        return Some(1);
    }
    Some(i32::from(input.files == 0 || !input.unreadable.is_empty()))
}
