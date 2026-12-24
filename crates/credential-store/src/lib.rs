#![cfg(windows)]
use std::{io, ptr};
use windows_sys::Win32::{
    Foundation::ERROR_NOT_FOUND,
    Security::Credentials::{
        CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW,
        CredDeleteW, CredFree, CredReadW, CredWriteW,
    },
};

pub struct Entry {
    target: Vec<u16>,
    account: Vec<u16>,
}

fn valid(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

fn failure(error: io::Error) -> io::Result<()> {
    if error.raw_os_error() == Some(ERROR_NOT_FOUND as i32) {
        Ok(())
    } else {
        Err(error)
    }
}

impl Entry {
    pub fn new(service: &str, account: &str) -> io::Result<Self> {
        if !valid(service) || !valid(account) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Self {
            target: wide(&format!("{service}/{account}")),
            account: wide(account),
        })
    }

    pub fn store(&self, value: &str) -> io::Result<()> {
        if value.trim().is_empty()
            || value.contains(['\0', '\r', '\n'])
            || value.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: self.target.as_ptr().cast_mut(),
            UserName: self.account.as_ptr().cast_mut(),
            CredentialBlobSize: value.len() as u32,
            CredentialBlob: value.as_ptr().cast_mut(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        if unsafe { CredWriteW(&credential, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn read(&self) -> io::Result<Option<String>> {
        let mut raw = ptr::null_mut();
        if unsafe { CredReadW(self.target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut raw) } == 0 {
            return failure(io::Error::last_os_error()).map(|_| None);
        }
        if raw.is_null() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let credential = unsafe { &*raw };
        let bytes = credential.CredentialBlob;
        let size = credential.CredentialBlobSize;
        let result = if bytes.is_null() || size == 0 || size > CRED_MAX_CREDENTIAL_BLOB_SIZE {
            Err(io::Error::from(io::ErrorKind::InvalidData))
        } else {
            let data = unsafe { std::slice::from_raw_parts(bytes, size as usize) };
            std::str::from_utf8(data)
                .ok()
                .filter(|s| !s.trim().is_empty() && !s.contains(['\0', '\r', '\n']))
                .map(|s| Some(s.to_owned()))
                .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))
        };
        unsafe { CredFree(raw.cast()) };
        result
    }

    pub fn remove(&self) -> io::Result<()> {
        if unsafe { CredDeleteW(self.target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
            return failure(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
