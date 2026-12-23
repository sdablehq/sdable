use sdable_core::diagnostics::ErrorInput;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) pid: i32,
    pub(crate) seconds: i64,
    pub(crate) micros: i64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Member {
    pub(crate) identity: Identity,
    pub(crate) parent: u32,
    pub(crate) group: u32,
    pub(crate) status: u32,
}

#[repr(C)]
#[derive(Default)]
struct NativeObservation {
    seconds: i64,
    micros: i64,
    pid: i32,
    parent: i32,
    group: i32,
    status: i32,
    read_size: usize,
    record_size: usize,
}

unsafe extern "C" {
    fn sdable_observe_process(pid: i32, out: *mut NativeObservation) -> i32;
}

pub(crate) fn observe(pid: i32) -> Result<Option<Member>, ErrorInput> {
    #[cfg(test)]
    if let Some(code) = tests::injected_error(pid) {
        return decode(pid, NativeObservation::default(), code);
    }
    let mut native = NativeObservation::default();
    let error = unsafe { sdable_observe_process(pid, &mut native) };
    decode(pid, native, error)
}

fn decode(pid: i32, native: NativeObservation, error: i32) -> Result<Option<Member>, ErrorInput> {
    if error != 0 {
        return Err(ErrorInput::source(std::io::Error::from_raw_os_error(error))
            .context(format!("Cannot observe process {pid} creation identity")));
    }
    if native.read_size == 0 {
        return Ok(None);
    }
    if native.read_size != native.record_size
        || native.pid != pid
        || pid <= 1
        || native.seconds <= 0
        || !(0..1_000_000).contains(&native.micros)
        || native.parent < 0
        || native.group <= 0
        || native.status <= 0
    {
        return Err(ErrorInput::source(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "Invalid process observation for {pid}: returned {} of {} bytes, identity PID {}",
                native.read_size, native.record_size, native.pid
            ),
        )));
    }
    Ok(Some(Member {
        identity: Identity {
            pid,
            seconds: native.seconds,
            micros: native.micros,
        },
        parent: native.parent as u32,
        group: native.group as u32,
        status: native.status as u32,
    }))
}

#[cfg(test)]
pub(crate) mod tests;
