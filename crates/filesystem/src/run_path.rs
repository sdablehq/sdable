use std::fmt::Write;

pub fn run_component(id: &str) -> String {
    identity_component("run-v1-", id)
}

/// Preserve existing Unix layouts. Windows cannot use the colon in a ProjectId.
pub fn project_component(id: &str) -> String {
    identity_component("project-v1-", id)
}

fn identity_component(prefix: &str, id: &str) -> String {
    if !cfg!(windows) {
        return id.to_owned();
    }
    let mut name = String::from(prefix);
    for byte in id.bytes() {
        if byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_') {
            name.push(byte as char);
        } else {
            write!(&mut name, "~{byte:02x}").unwrap();
        }
    }
    name
}

pub fn run_identity(name: &str) -> Option<String> {
    let id = if cfg!(windows) {
        let mut bytes = name.strip_prefix("run-v1-")?.bytes();
        let mut decoded = Vec::new();
        while let Some(byte) = bytes.next() {
            decoded.push(if byte == b'~' {
                let pair = [bytes.next()?, bytes.next()?];
                u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?
            } else {
                byte
            });
        }
        String::from_utf8(decoded).ok()?
    } else {
        name.to_owned()
    };
    let (attempt, service) = id.rsplit_once("::")?;
    if attempt.is_empty()
        || service.is_empty()
        || id.contains(['/', '\\', '\0'])
        || run_component(&id) != name
    {
        return None;
    }
    Some(id)
}
