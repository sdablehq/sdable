use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Default)]
pub(crate) struct Progress(Option<Arc<dyn Fn(u64) + Send + Sync>>);
impl Progress {
    pub(crate) fn new(emit: impl Fn(u64) + Send + Sync + 'static) -> Self {
        let last = AtomicU64::new(0);
        let start = Instant::now();
        Self(Some(Arc::new(move |bytes| {
            let ms = start.elapsed().as_millis() as u64 + 1;
            if last
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |old| {
                    (old == 0 || ms.saturating_sub(old) >= 100).then_some(ms)
                })
                .is_ok()
            {
                emit(bytes);
            }
        })))
    }

    pub(super) fn report(&self, bytes: u64) {
        if let Some(send) = &self.0 {
            send(bytes);
        }
    }

    // Git LFS writes "<direction> file/total transferred/size path".
    // The path may include spaces and must not escape the transport.
    pub(super) fn read_local(&self, path: &Path) {
        if self.0.is_some()
            && let Some(bytes) = transport::progress_bytes(path)
        {
            self.report(bytes);
        }
    }
}

#[test]
fn reads_last_complete_byte_count_without_exposing_filename() {
    let temp = tempfile::NamedTempFile::new().unwrap();
    fs::write(temp.path(),"download 1/1 512/8192 a file with spaces\ndownload 1/1 4096/8192 a file with spaces\ndownload 1/1 52").unwrap();
    let count = Arc::new(AtomicU64::new(0));
    let saved = count.clone();
    Progress::new(move |bytes| saved.store(bytes, Ordering::Release)).read_local(temp.path());
    assert_eq!(count.load(Ordering::Acquire), 4096);
}
