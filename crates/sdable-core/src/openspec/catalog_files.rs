use super::{OpenSpecCatalog, OpenSpecError, SemanticDocument};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    io::BufRead,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecSpecEntry {
    pub path: PathBuf,
    pub key: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecSpecDirectory {
    pub specs_root: PathBuf,
    pub entries: Vec<OpenSpecSpecEntry>,
}

pub struct CurrentSpecFile {
    pub path: PathBuf,
    target: PathBuf,
}

impl CurrentSpecFile {
    pub fn target(&self) -> &Path {
        &self.target
    }

    pub fn read_title(&self) -> Result<String, OpenSpecError> {
        let file = fs::File::open(&self.target).map_err(|error| read_error(&self.path, error))?;
        let mut reader = io::BufReader::new(file);
        let mut line = String::new();
        loop {
            line.clear();
            let read = reader
                .read_line(&mut line)
                .map_err(|error| read_error(&self.path, error))?;
            if read == 0 {
                break;
            }
            if let Some(title) = heading_title(&line) {
                return Ok(title);
            }
        }
        Ok(fallback_title(&self.path))
    }

    pub fn read_source(&self) -> Result<String, OpenSpecError> {
        fs::read_to_string(&self.target).map_err(|error| read_error(&self.path, error))
    }
}

pub struct CurrentSpecLocation {
    pub path: PathBuf,
    pub key: String,
}

impl CurrentSpecLocation {
    pub fn capability_id(&self) -> &str {
        self.key.strip_suffix("/spec").unwrap_or(&self.key)
    }
}

impl OpenSpecCatalog {
    pub fn locate_document(project: &Path, key: &str) -> Result<CurrentSpecFile, OpenSpecError> {
        Self::find_document(project, key)?
            .ok_or_else(|| OpenSpecError::ReadFailed(format!("Current Spec is unavailable: {key}")))
    }

    pub fn find_document(
        project: &Path,
        key: &str,
    ) -> Result<Option<CurrentSpecFile>, OpenSpecError> {
        let Some(capability) = key.strip_suffix("/spec") else {
            return Ok(None);
        };
        let mut directory = project.join("openspec/specs");
        if !specs_directory(project, &directory)? {
            return Ok(None);
        }
        for segment in capability.split('/') {
            if segment.starts_with('.') {
                return Ok(None);
            }
            let Some(entry) = exact_entry(&directory, segment)? else {
                return Ok(None);
            };
            directory = entry.path();
            if !entry
                .file_type()
                .map_err(|e| read_error(&directory, e))?
                .is_dir()
            {
                return Ok(None);
            }
        }
        let Some(entry) = exact_entry(&directory, "spec.md")? else {
            return Ok(None);
        };
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| read_error(&path, e))?;
        resolve_file(project, path, kind)
    }

    pub fn locations(project: &Path) -> Result<Vec<CurrentSpecLocation>, OpenSpecError> {
        if !project.is_dir() {
            return Err(OpenSpecError::SourceMissing(project.to_path_buf()));
        }
        let root = project.join("openspec/specs");
        let mut locations = Vec::new();
        if specs_directory(project, &root)? {
            visit_spec_files(project, &root, &root, &mut |file| {
                let key = document_key(&file.path, &root)?;
                locations.push(CurrentSpecLocation {
                    path: file.path,
                    key,
                });
                Ok(())
            })?;
            locations.sort_by(|left, right| left.path.cmp(&right.path));
        }
        Ok(locations)
    }

    pub fn list_spec_ids(
        project: &Path,
    ) -> Result<std::collections::BTreeSet<String>, OpenSpecError> {
        Ok(Self::locations(project)?
            .into_iter()
            .map(|location| location.capability_id().to_owned())
            .collect())
    }
}

fn exact_entry(directory: &Path, name: &str) -> Result<Option<fs::DirEntry>, OpenSpecError> {
    for entry in fs::read_dir(directory).map_err(|e| read_error(directory, e))? {
        let entry = entry.map_err(|e| read_error(directory, e))?;
        if entry.file_name() == name {
            return Ok(Some(entry));
        }
    }
    Ok(None)
}

fn read_error(path: &Path, error: io::Error) -> OpenSpecError {
    OpenSpecError::ReadFailed(format!("{}: {error}", path.display()))
        .with_cause(crate::error::ErrorInput::source(error))
}

fn specs_directory(project: &Path, root: &Path) -> Result<bool, OpenSpecError> {
    for (path, label) in [
        (project.join("openspec"), "OpenSpec root"),
        (root.to_owned(), "OpenSpec specs root"),
    ] {
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => {
                return Err(OpenSpecError::ReadFailed(format!(
                    "{label} must be a regular directory: {}",
                    path.display()
                )));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(read_error(&path, error)),
        }
    }
    Ok(true)
}

fn resolve_file(
    project: &Path,
    path: PathBuf,
    kind: fs::FileType,
) -> Result<Option<CurrentSpecFile>, OpenSpecError> {
    let target = if kind.is_file() {
        path.clone()
    } else if kind.is_symlink() {
        match fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => return Ok(None),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(read_error(&path, error)),
        }
        let target = path.canonicalize().map_err(|e| read_error(&path, e))?;
        let root = project.canonicalize().map_err(|e| read_error(project, e))?;
        if !target.starts_with(&root) {
            return Err(OpenSpecError::ReadFailed(format!(
                "OpenSpec Spec link leaves the project: {}",
                path.display()
            )));
        }
        target
    } else {
        return Ok(None);
    };
    Ok(Some(CurrentSpecFile { path, target }))
}

pub(super) fn scan_documents(
    project: &Path,
    root: &Path,
) -> Result<Vec<SemanticDocument>, OpenSpecError> {
    let mut documents = Vec::new();
    if specs_directory(project, root)? {
        visit_spec_files(project, root, root, &mut |file| {
            let contents = file.read_source()?;
            let key = document_key(&file.path, root)?;
            documents.push(SemanticDocument {
                title: first_heading_from_contents(&contents, &file.path),
                path: file.path,
                key,
                fingerprint: format!("sha256:{:x}", Sha256::digest(contents.as_bytes())),
                requirements: Vec::new(),
                raw_source: contents,
            });
            Ok(())
        })?;
        documents.sort_by(|left, right| left.path.cmp(&right.path));
    }
    Ok(documents)
}

pub(super) fn scan_directory(
    project: &Path,
    root: &Path,
) -> Result<Vec<OpenSpecSpecEntry>, OpenSpecError> {
    let mut entries = Vec::new();
    if specs_directory(project, root)? {
        visit_spec_files(project, root, root, &mut |file| {
            let key = document_key(&file.path, root)?;
            let title = file.read_title()?;
            entries.push(OpenSpecSpecEntry {
                path: file.path,
                key,
                title,
            });
            Ok(())
        })?;
        entries.sort_by(|left, right| left.path.cmp(&right.path));
    }
    Ok(entries)
}

fn document_key(path: &Path, root: &Path) -> Result<String, OpenSpecError> {
    let relative = path
        .strip_prefix(root)
        .map_err(|error| OpenSpecError::ReadFailed(error.to_string()))?;
    Ok(relative
        .with_extension("")
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/"))
}

fn visit_spec_files(
    project: &Path,
    root: &Path,
    directory: &Path,
    on_spec: &mut impl FnMut(CurrentSpecFile) -> Result<(), OpenSpecError>,
) -> Result<(), OpenSpecError> {
    for entry in fs::read_dir(directory).map_err(|e| read_error(directory, e))? {
        let entry = entry.map_err(|e| read_error(directory, e))?;
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| read_error(&path, e))?;
        if kind.is_dir() {
            visit_spec_files(project, root, &path, on_spec)?;
        } else if directory != root
            && entry.file_name() == "spec.md"
            && let Some(file) = resolve_file(project, path, kind)?
        {
            on_spec(file)?;
        }
    }
    Ok(())
}

pub(super) fn first_heading_from_contents(contents: &str, path: &Path) -> String {
    contents
        .lines()
        .find_map(heading_title)
        .unwrap_or_else(|| fallback_title(path))
}

fn heading_title(line: &str) -> Option<String> {
    line.strip_prefix("# ")
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_string)
}

fn fallback_title(path: &Path) -> String {
    path.file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("Untitled")
        .to_string()
}
