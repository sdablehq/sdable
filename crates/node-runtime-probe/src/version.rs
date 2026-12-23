pub fn parse_node_version(value: &str) -> Option<(u64, u64, u64)> {
    let value = value.trim().strip_prefix('v').unwrap_or(value.trim());
    let valid_identifiers = |suffix: &str, prerelease: bool| {
        suffix.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && !(prerelease
                    && part.len() > 1
                    && part.starts_with('0')
                    && part.bytes().all(|byte| byte.is_ascii_digit()))
        })
    };
    let (value, build) = value
        .split_once('+')
        .map_or((value, None), |(value, build)| (value, Some(build)));
    if build.is_some_and(|build| !valid_identifiers(build, false)) {
        return None;
    }
    let (value, prerelease) = value
        .split_once('-')
        .map_or((value, None), |(value, suffix)| (value, Some(suffix)));
    if prerelease.is_some_and(|suffix| !valid_identifiers(suffix, true)) {
        return None;
    }
    let mut parts = value.split('.');
    let mut number = || {
        let part = parts.next()?;
        if part.is_empty()
            || !part.bytes().all(|byte| byte.is_ascii_digit())
            || (part.len() > 1 && part.starts_with('0'))
        {
            return None;
        }
        part.parse::<u64>().ok()
    };
    let version = (number()?, number()?, number()?);
    if parts.next().is_some() {
        return None;
    }
    Some(version)
}

pub fn parse_stable_node_version(value: &str) -> Option<(u64, u64, u64)> {
    let value = value.trim().strip_prefix('v').unwrap_or(value.trim());
    if value.contains('-') {
        return None;
    }
    let core = value.split('+').next().unwrap_or(value);
    parse_node_version(core)
}
