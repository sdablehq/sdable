use super::{EvidenceError, EvidenceKind, hash};
use crate::error::ErrorInput;
use std::{fs, path::Path};

use crate::material_references::IMAGE_PREFIX as PREFIX;

fn reference(content: &str) -> Result<(&str, &Path), String> {
    let (digest, path) = content
        .strip_prefix(PREFIX)
        .and_then(|value| value.split_once(':'))
        .ok_or("Invalid image resource reference")?;
    if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("Invalid image resource digest".into());
    }
    let path = Path::new(path);
    if !path.is_absolute()
        || path.file_name().and_then(|name| name.to_str()) != Some(&format!("{digest}.image"))
    {
        return Err("Image reference is outside its content-addressed resource path".into());
    }
    Ok((digest, path))
}

pub fn content_hash(kind: EvidenceKind, content: &str) -> Result<String, EvidenceError> {
    if kind == EvidenceKind::Image && content.starts_with("sdable-image-") {
        reference(content)
            .map(|(digest, _)| format!("sha256:{digest}"))
            .map_err(EvidenceError::Persistence)
    } else {
        Ok(hash(content))
    }
}

pub fn retain(directory: &Path, original: &str) -> Result<String, ErrorInput> {
    if !original.starts_with("data:image/") || !original.contains(";base64,") {
        return Err(EvidenceError::InvalidImageDataUri.into_admission_input());
    }
    fs::create_dir_all(directory).map_err(ErrorInput::source)?;
    let digest = hash(original);
    let path = directory.join(format!("{}.image", digest.trim_start_matches("sha256:")));
    if path.exists() {
        if fs::read_to_string(&path).map_err(ErrorInput::source)? != original {
            return Err("Immutable image resource digest collision or corruption".into());
        }
    } else {
        let temporary = directory.join(format!(
            ".image-{}-{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(ErrorInput::source)?
                .as_nanos()
        ));
        durable_write(&temporary, original.as_bytes())?;
        let publication = fs::hard_link(&temporary, &path);
        let _ = fs::remove_file(&temporary);
        if let Err(error) = publication {
            if error.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(ErrorInput::source(error));
            }
            if fs::read_to_string(&path).map_err(ErrorInput::source)? != original {
                return Err("Immutable image resource digest collision or corruption".into());
            }
        }
    }

    sync_directory(directory)?;
    Ok(format!(
        "{PREFIX}{}:{}",
        digest.trim_start_matches("sha256:"),
        path.display()
    ))
}

pub fn read_from(directory: &Path, reference: &str) -> Result<String, ErrorInput> {
    let (_, path) = self::reference(reference).map_err(ErrorInput::message)?;
    let path = fs::canonicalize(path)
        .map_err(|error| ErrorInput::source(error).context("Image original unavailable"))?;
    let root = fs::canonicalize(directory).map_err(ErrorInput::source)?;
    if path.parent() != Some(root.as_path()) {
        return Err("Image reference is outside the authorized resource directory".into());
    }
    read(reference)
}

pub fn read(reference: &str) -> Result<String, ErrorInput> {
    let (digest, path) = self::reference(reference).map_err(ErrorInput::message)?;
    let original = fs::read_to_string(path)
        .map_err(|error| ErrorInput::source(error).context("Image original unavailable"))?;
    if hash(&original) != format!("sha256:{digest}") {
        return Err("Image original digest mismatch".into());
    }
    if !original.starts_with("data:image/") || !original.contains(";base64,") {
        return Err("Image Evidence has no supported original data URI".into());
    }
    Ok(original)
}

fn sync_directory(path: &Path) -> Result<(), ErrorInput> {
    fs::File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(ErrorInput::source)
}

fn durable_write(path: &Path, bytes: &[u8]) -> Result<(), ErrorInput> {
    use std::io::Write;
    let mut file = fs::File::create(path).map_err(ErrorInput::source)?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(ErrorInput::source)
}
