use super::*;
use rusqlite::{auto_extension, ffi};
use std::ffi::{c_char, c_int};

static OPENS: Mutex<Vec<(PathBuf, bool)>> = Mutex::new(Vec::new());

unsafe extern "C" fn observe(
    db: *mut ffi::sqlite3,
    error: *mut *mut c_char,
    _: *const ffi::sqlite3_api_routines,
) -> c_int {
    unsafe {
        auto_extension::init_auto_extension(db, error, |connection| {
            if let Some(path) = connection.path().map(Path::new)
                && path.ends_with("project.sqlite3")
            {
                let read_only = connection.is_readonly(rusqlite::MAIN_DB)?;
                OPENS.lock().unwrap().push((path.to_owned(), read_only));
            }
            Ok(())
        })
    }
}

pub(super) struct Observation;

impl Observation {
    pub fn start() -> Self {
        unsafe { auto_extension::register_auto_extension(observe).unwrap() };
        Self
    }
}

impl Drop for Observation {
    fn drop(&mut self) {
        auto_extension::cancel_auto_extension(observe);
    }
}

pub(super) fn count(project: &Project) -> usize {
    let path = database(project);
    let observations = OPENS.lock().unwrap();
    observations
        .iter()
        .filter(|(file, read_only)| {
            if file != &path {
                return false;
            }
            assert!(read_only, "unexpected writable database open {file:?}");
            true
        })
        .count()
}
