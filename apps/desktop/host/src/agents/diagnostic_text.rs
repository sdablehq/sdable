use regex::Regex;
use std::sync::LazyLock;

// Some clients print credentials without a field name, or include a one-time
// sign-in link. Remove these before applying the output budget.
static CREDENTIAL: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?:sk-[a-z0-9][a-z0-9_-]{7,}|ghp_[a-z0-9]+|xox[a-z]-[a-z0-9-]+)\b",
        r#"|https?://(?:accounts\.google\.com|[^\s"']*/pair#)[^\s"']*"#,
    ))
});

pub(super) fn redact_error_strings(value: &mut serde_json::Value) {
    use serde_json::Value;
    match value {
        Value::Object(fields) => {
            for (name, field) in fields {
                let name = name.to_ascii_lowercase().replace('-', "_");
                if name == "auth_token" || name.ends_with("_auth_token") {
                    *field = Value::String("[redacted by Sdable]".into());
                } else {
                    redact_error_strings(field);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(redact_error_strings),
        Value::String(message) => *message = redact_diagnostic_text(message),
        _ => {}
    }
}

// Carry only an unfinished field name and separator across stderr reads.
// Do not retain the raw line or split a JSON assignment at a line break.
#[derive(Default)]
pub(crate) struct DiagnosticLines {
    pending: String,
}

impl DiagnosticLines {
    pub(crate) fn redact(&mut self, line: &str) -> String {
        // Keep the line break: an empty "token:" can precede an independent
        // environment assignment. Only a quoted JSON value continues it.
        let mut prefix = std::mem::take(&mut self.pending);
        if !prefix.is_empty() {
            prefix.push('\n');
        }
        let safe = redact_text(&format!("{prefix}{line}"), &mut self.pending);
        let line = safe.strip_prefix(&prefix).unwrap_or(&safe);
        super::turn_protocol::project_tool_text(line, 4096).0
    }
}

pub(crate) fn redact_diagnostic_text(text: &str) -> String {
    redact_text(text, &mut String::new())
}

fn redact_text(text: &str, pending: &mut String) -> String {
    let Ok(pattern) = &*CREDENTIAL else {
        return "[diagnostic withheld]".to_string();
    };
    let text = super::turn_protocol::project_structured_tool_text(&text.replace('\0', ""));
    let text = pattern.replace_all(&text, "[redacted]");
    let mut safe = String::new();
    let mut remaining = text.as_ref();
    while !remaining.is_empty() {
        let lower = remaining.to_ascii_lowercase();
        let secret = [
            "authorization",
            "api_key",
            "api-key",
            "apikey",
            "bearer",
            "token",
            "password",
            "auth_token",
            "access_token",
            "refresh_token",
            "client_secret",
            "cookie",
            "private_key",
        ]
        .iter()
        .flat_map(|key| {
            lower.match_indices(key).filter_map(|(offset, _)| {
                remaining[..offset]
                    .chars()
                    .next_back()
                    .is_none_or(|ch| {
                        if matches!(ch, '_' | '-') {
                            // Provider variables such as OPENAI_API_KEY and flags like --api-key.
                            return matches!(
                                *key,
                                "api_key"
                                    | "api-key"
                                    | "apikey"
                                    | "auth_token"
                                    | "access_token"
                                    | "refresh_token"
                                    | "client_secret"
                                    | "private_key"
                                    | "password"
                            );
                        }
                        !ch.is_alphanumeric()
                    })
                    .then_some((offset, *key))
            })
        })
        .min_by_key(|(offset, _)| *offset);
        let Some((offset, key)) = secret else {
            safe.push_str(remaining);
            break;
        };
        let after = offset + key.len();
        safe.push_str(&remaining[..after]);
        remaining = &remaining[after..];
        let prefix = remaining.len()
            - remaining
                .trim_start_matches([' ', '\t', '\n', '\r', '"', '\'', '\\'])
                .len();
        let separator = remaining[prefix..].chars().next();
        let assignment = matches!(separator, Some(':' | '='));
        let bearer = key == "bearer" && remaining.starts_with([' ', '\t']);
        if separator.is_none() {
            pending.push_str(key);
        }
        if !assignment && !bearer {
            continue;
        }
        let prefix = if assignment { prefix + 1 } else { 0 };
        let value = remaining[prefix..].trim_start_matches([' ', '\t']);
        // Only a quoted JSON value may continue on the next line. An empty
        // environment assignment must leave the next field for its own scan.
        let continued = value.trim_start_matches([' ', '\t', '\n', '\r']);
        let value = if separator == Some(':') && continued.trim_start_matches('\\').starts_with('"')
        {
            continued
        } else {
            value
        };
        if separator == Some(':') && continued.is_empty() {
            pending.push_str(key);
            pending.push(':');
        }
        let value_start = remaining.len() - value.len();
        safe.push_str(&remaining[..value_start]);
        remaining = &remaining[value_start..];
        let quote = remaining
            .chars()
            .next()
            .filter(|ch| matches!(ch, '\'' | '"'));
        let unescaped = remaining.trim_start_matches('\\');
        let escaped_quote = unescaped.len() < remaining.len() && unescaped.starts_with(['\'', '"']);
        let length = if escaped_quote {
            remaining.find(['\n', '\r']).unwrap_or(remaining.len())
        } else if let Some(quote) = quote {
            safe.push(quote);
            remaining = &remaining[quote.len_utf8()..];
            let mut escaped = false;
            remaining
                .char_indices()
                .find_map(|(offset, ch)| {
                    if escaped {
                        escaped = false;
                        None
                    } else if ch == '\\' {
                        escaped = true;
                        None
                    } else {
                        (ch == quote).then_some(offset)
                    }
                })
                .unwrap_or(remaining.len())
        } else if assignment && matches!(key, "authorization" | "cookie") {
            remaining.find(['\n', '\r']).unwrap_or(remaining.len())
        } else {
            remaining
                .find([' ', '\t', '\n', '\r', ',', ';', '"', '\''])
                .unwrap_or(remaining.len())
        };
        if length > 0 {
            safe.push_str("[redacted]");
        }
        remaining = &remaining[length..];
    }
    safe
}
