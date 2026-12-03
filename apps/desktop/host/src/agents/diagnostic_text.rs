pub(crate) fn redact_diagnostic_text(text: &str) -> String {
    let text = super::turn_protocol::project_structured_tool_text(text);
    let mut safe = String::new();
    let mut remaining = text.as_str();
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
                    .is_none_or(|ch| !ch.is_alphanumeric() && ch != '_' && ch != '-')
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
                .trim_start_matches([' ', '\t', '"', '\'', '\\'])
                .len();
        let separator = remaining[prefix..].chars().next();
        let assignment = matches!(separator, Some(':' | '='));
        let bearer = key == "bearer" && remaining.starts_with([' ', '\t']);
        if !assignment && !bearer {
            continue;
        }
        let prefix = if assignment { prefix + 1 } else { 0 };
        let value_start = prefix + remaining[prefix..].len()
            - remaining[prefix..].trim_start_matches([' ', '\t']).len();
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
