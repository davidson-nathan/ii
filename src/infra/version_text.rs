//! Extract version components from package asset names without a regex engine.

use std::ops::Range;

/// Find a hyphen followed by an optional v and three numeric components.
fn version_range(value: &str) -> Option<Range<usize>> {
    let bytes = value.as_bytes();
    for (start, _) in value.match_indices('-') {
        let mut pos = start + 1;
        if bytes.get(pos) == Some(&b'v') {
            pos += 1;
        }
        let version_start = pos;
        let mut valid = true;
        for component in 0..3 {
            let digits = pos;
            while bytes.get(pos).is_some_and(u8::is_ascii_digit) {
                pos += 1;
            }
            if pos == digits {
                valid = false;
                break;
            }
            if component < 2 {
                if bytes.get(pos) != Some(&b'.') {
                    valid = false;
                    break;
                }
                pos += 1;
            }
        }
        if valid && pos > version_start {
            return Some(start..pos);
        }
    }
    None
}

pub fn extract_version(value: &str) -> Option<String> {
    let range = version_range(value)?;
    let mut end = range.end;
    let bytes = value.as_bytes();
    let start = range.start + 1 + usize::from(bytes.get(range.start + 1) == Some(&b'v'));
    if bytes.get(end) == Some(&b'-') {
        let mut next = end + 1;
        while bytes.get(next).is_some_and(u8::is_ascii_alphanumeric) {
            next += 1;
        }
        if next > end + 1 {
            end = next;
        }
    }
    Some(value[start..end].to_string())
}

/// Remove the first version and the rest of its hyphen-delimited segment.
pub fn strip_version(value: &str) -> String {
    let Some(range) = version_range(value) else {
        return value.to_string();
    };
    let end = value[range.end..]
        .find('-')
        .map_or(value.len(), |n| range.end + n);
    let mut result = String::with_capacity(value.len());
    result.push_str(&value[..range.start]);
    result.push_str(&value[end..]);
    result
}

pub fn build_number(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    for (start, _) in value.match_indices('-') {
        let mut end = start + 1;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
        if end - start > 10 && bytes.get(end) == Some(&b'.') {
            return Some(value[start + 1..end].to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_and_strips_versions() {
        assert_eq!(
            extract_version("pkg-1.2.3-beta.tar.gz").as_deref(),
            Some("1.2.3-beta")
        );
        assert_eq!(
            extract_version("pkg-v2.10.4.zip").as_deref(),
            Some("2.10.4")
        );
        assert_eq!(strip_version("pkg-v2.10.4-linux.zip"), "pkg-linux.zip");
        assert_eq!(strip_version("pkg-1.2.3.zip"), "pkg");
        assert_eq!(
            build_number("pkg-1707999370.tar.gz").as_deref(),
            Some("1707999370")
        );
        assert_eq!(build_number("pkg-123456789.tar"), None);
    }
}
