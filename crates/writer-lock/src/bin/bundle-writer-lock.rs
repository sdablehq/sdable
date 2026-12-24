use std::{
    env,
    io::{self, Write},
    path::Path,
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};
use writer_lock::{LockError, WriterLease};

fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let target = args.next().ok_or("missing lock target")?;
    if target == "--sync-directory" {
        let directory = args.next().ok_or("missing directory")?;
        if args.next().is_some() || !Path::new(&directory).is_absolute() {
            return Err("expected a single absolute directory".into());
        }
        native_filesystem::sync_directory(Path::new(&directory)).map_err(|e| e.to_string())?;
        return writeln!(io::stdout(), "SYNCED").map_err(|e| e.to_string());
    }
    let timeout_ms: u64 = args
        .next()
        .ok_or("missing timeout")?
        .to_string_lossy()
        .parse()
        .map_err(|_| "invalid timeout")?;
    if args.next().is_some() {
        return Err("unexpected lock argument".into());
    }
    if timeout_ms == 0 || timeout_ms > 300_000 {
        return Err("lock timeout is out of range".into());
    }
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let lease = loop {
        match WriterLease::try_acquire(Path::new(&target)) {
            Ok(lease) => break lease,
            Err(LockError::Busy) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(25));
            }
            Err(LockError::Busy) => {
                return Err("Timed out waiting for the Service operation".into());
            }
            Err(error) => return Err(format!("Service writer lease failed: {error}")),
        }
    };
    io::stdout()
        .write_all(b"READY\n")
        .map_err(|error| error.to_string())?;
    io::stdout().flush().map_err(|error| error.to_string())?;
    io::copy(&mut io::stdin().lock(), &mut io::sink()).map_err(|error| error.to_string())?;
    lease
        .release()
        .map_err(|error| format!("Service writer lease release failed: {error}"))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr(), "{error}");
            ExitCode::FAILURE
        }
    }
}
