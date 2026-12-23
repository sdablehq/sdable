mod resources;
pub use resources::check_resources;

use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::{self, Read, Write};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encoding {
    Utf8,
    Base64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub path: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<Encoding>,
}

fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

pub fn verify(files: &[File], entry: Option<&str>, limit: Option<usize>) -> io::Result<String> {
    if files.is_empty() || files.len() > 512 {
        return Err(invalid("Expected 1 to 512 material files"));
    }
    let mut budget = limit;
    let mut seen = BTreeSet::new();
    let mut manifest = Sha256::new();
    let mut found = entry.is_none();
    for file in files {
        let path = &file.path;
        if path.len() > 512
            || path
                .chars()
                .any(|c| c.is_control() || matches!(c, '\\' | ':' | '#' | '?' | '%'))
            || path
                .split('/')
                .any(|s| matches!(s, "" | "." | "..") || s.trim() != s)
            || !seen.insert(path.to_lowercase())
        {
            return Err(invalid("Invalid or duplicate relative material path"));
        }
        if let Some(remaining) = &mut budget {
            *remaining = remaining
                .checked_sub(file.content.len())
                .ok_or_else(|| invalid("Material byte limit exceeded"))?;
        }
        let binary = file.encoding == Some(Encoding::Base64);
        if binary && STANDARD.decode(&file.content).is_err() {
            return Err(invalid("Invalid encoded material"));
        }
        if entry == Some(path.as_str()) {
            if binary || file.content.trim().is_empty() || file.content.contains('\0') {
                return Err(invalid("Expected a nonempty text entry"));
            }
            found = true;
        }
        manifest.update([u8::from(binary)]);
        manifest.update((path.len() as u64).to_le_bytes());
        manifest.update(path.as_bytes());
        manifest.update(Sha256::digest(file.content.as_bytes()));
    }
    if !found {
        return Err(invalid("Missing material entry"));
    }
    Ok(format!("{:x}", manifest.finalize()))
}

pub fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

pub fn compress(value: &str) -> io::Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(value.as_bytes())?;
    encoder.finish()
}

pub fn restore(bytes: &[u8], expected: &str, remaining: &mut usize) -> io::Result<String> {
    let mut value = String::new();
    let mut decoder = ZlibDecoder::new(bytes);
    decoder
        .by_ref()
        .take(remaining.saturating_add(1) as u64)
        .read_to_string(&mut value)?;
    if value.len() > *remaining
        || decoder.total_in() != bytes.len() as u64
        || digest(&value) != expected
    {
        return Err(invalid("Material size or identity mismatch"));
    }
    *remaining -= value.len();
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(path: &str) -> File {
        File {
            path: path.into(),
            content: "hello".into(),
            encoding: None,
        }
    }

    #[test]
    fn portable_manifest_rejects_ambiguous_paths_missing_entry_and_invalid_binary() {
        for bad in [
            "",
            "../a",
            "/a",
            "a//b",
            "a/./b",
            "C:/a",
            "a\\b",
            "%2e%2e/abc",
            "a?b",
            "a#b",
            "a/ b",
        ] {
            assert!(verify(&[file(bad)], None, Some(100)).is_err());
        }
        assert!(verify(&[file("a"), file("A")], None, Some(100)).is_err());
        assert!(verify(&[file("a")], Some("b"), Some(100)).is_err());
        assert!(
            verify(
                &[File {
                    encoding: Some(Encoding::Base64),
                    ..file("a")
                }],
                None,
                Some(100)
            )
            .is_err()
        );
        assert!(verify(&[file("a"), file("b")], Some("a"), None).is_ok());
        assert!(verify(&[file("a")], Some("a"), Some(5)).is_ok());
        assert!(verify(&[file("a"), file("b")], Some("a"), Some(9)).is_err());
    }

    #[test]
    fn bounded_restore_checks_digest_and_remaining_capacity() {
        let compressed = compress("hello").unwrap();
        let mut left = 8;
        assert!(restore(&compressed, "wrong", &mut left).is_err());
        assert_eq!(
            restore(&compressed, &digest("hello"), &mut left).unwrap(),
            "hello"
        );
        assert_eq!(left, 3);
        assert!(restore(&compressed, &digest("hello"), &mut left).is_err());
    }
}
