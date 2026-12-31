use super::*;
use crash_handler::{CrashEventResult, CrashHandler};
use std::os::fd::AsRawFd;

unsafe extern "C" {
    fn clock_gettime_nsec_np(clock: libc::clockid_t) -> u64;
    fn sdable_save_abort();
    fn sdable_chain_abort() -> i32;
    fn sdable_image_base() -> u64;
    fn sdable_thread_frames(thread: u32, frames: *mut u64, limit: usize) -> usize;
}

pub(super) fn thread_port() -> u32 {
    // Borrowed for the lifetime of the thread, never deallocate this right.
    unsafe { libc::pthread_mach_thread_np(libc::pthread_self()) }
}

pub(super) fn frames(thread: u32) -> Value {
    let mut frames = [0u64; 24];
    // SAFETY: only this buffer is written, bounded by the supplied length.
    let n = unsafe { sdable_thread_frames(thread, frames.as_mut_ptr(), frames.len()) };
    json!({"imageBase":format!("{:#x}", unsafe { sdable_image_base() }),
        "frames": addresses(&frames[..n])})
}

fn addresses(frames: &[u64]) -> Vec<String> {
    frames.iter().map(|pc| format!("{pc:#x}")).collect()
}

const WORDS: usize = 33;
const FORMAT: u64 = 0x534441420001;

pub(super) fn attach(file: File) -> io::Result<CrashHandler> {
    let base = unsafe { sdable_image_base() };
    let requested = AtomicBool::new(false);
    // The library calls this with the other threads suspended. Use a fixed
    // buffer and pre-opened descriptor only, then return to the OS handler.
    let callback = unsafe {
        crash_handler::make_crash_event(move |context| {
            if let Some(exception) = context.exception
                && !requested.swap(true, Ordering::Relaxed)
            {
                let mut words = [0u64; WORDS];
                words[0] = FORMAT;
                words[1] = clock_gettime_nsec_np(libc::CLOCK_REALTIME) / 1_000_000;
                words[2] = u64::from(context.thread);
                words[3] = u64::from(exception.kind);
                words[4] = exception.code;
                words[5] = exception.subcode.unwrap_or(0);
                words[6] = u64::from(exception.subcode.is_some());
                words[7] = base;
                words[8] =
                    sdable_thread_frames(context.thread, words.as_mut_ptr().add(9), WORDS - 9)
                        as u64;
                libc::write(file.as_raw_fd(), words.as_ptr().cast(), size_of_val(&words));
            }
            CrashEventResult::Handled(false)
        })
    };
    // Preserve the pre-existing disposition. On Darwin crash-handler's
    // SIGABRT bridge by itself returns to the sender after observation.
    unsafe {
        sdable_save_abort();
    }
    let handler = CrashHandler::attach(callback).map_err(io::Error::other)?;
    if unsafe { sdable_chain_abort() } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(handler)
}

pub(super) fn decode(bytes: &[u8]) -> Option<(u64, Value)> {
    if bytes.len() != WORDS * 8 {
        return None;
    }
    let mut w = [0u64; WORDS];
    for (word, bytes) in w.iter_mut().zip(bytes.chunks_exact(8)) {
        *word = u64::from_ne_bytes(bytes.try_into().ok()?);
    }
    if w[0] != FORMAT || w[8] > (WORDS - 9) as u64 {
        return None;
    }
    Some((
        w[1],
        json!({
            "machThread":w[2],"exception":w[3],"code":format!("{:#x}",w[4]),
            "subcode":(w[6] == 1).then(||format!("{:#x}",w[5])),
            "imageBase":format!("{:#x}",w[7]),"frames":addresses(&w[9..9+w[8] as usize])
        }),
    ))
}
