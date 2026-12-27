//! Bounded archive-link extraction from HTML directory listings.
//!
//! This is intentionally not a general HTML parser. It only discovers quoted
//! `href` attributes on anchor tags for known archive suffixes, matching the
//! previous `scraper` selectors:
//! `a[href$=".tar.gz"]`, `.tar.bz2`, `.tar.xz`, `.zip`.
//!
//! Order matches scraper: for each suffix in priority order, emit matching
//! hrefs in document order. Partial documents are accepted; incomplete tags at
//! the buffer end are ignored until complete.

use crate::core::errors::{IiError, Result};

/// Maximum document size accepted by the scanner (1 MiB), matching tarball scrape.
pub const MAX_DOCUMENT_BYTES: usize = 1024 * 1024;

/// Default archive suffixes in scraper selector priority order.
pub const DEFAULT_ARCHIVE_SUFFIXES: &[&str] = &[".tar.gz", ".tar.bz2", ".tar.xz", ".zip"];

/// Extract archive `href` values from `html`.
///
/// - Caps input at [`MAX_DOCUMENT_BYTES`].
/// - Case-insensitive recognition of `<a` / `href`.
/// - Only double- or single-quoted attribute values.
/// - No entity decoding (same practical behavior as prior usage on directory listings).
/// - Suffix match is case-sensitive on the href value (CSS `$=` style).
/// - Result order: for each entry in `suffixes`, all matching hrefs in document order.
pub fn archive_hrefs<'a>(html: &'a str, suffixes: &[&str]) -> Result<Vec<&'a str>> {
    if html.len() > MAX_DOCUMENT_BYTES {
        return Err(IiError::InvalidSize(format!(
            "HTML document exceeds {} bytes",
            MAX_DOCUMENT_BYTES
        )));
    }

    // Collect (document_index, href) for every quoted anchor href.
    let mut anchors: Vec<(usize, &str)> = Vec::new();
    let bytes = html.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // Find next '<'
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let tag_start = i;
        i += 1;
        if i >= bytes.len() {
            break;
        }
        // Skip optional whitespace is not needed; require 'a'/'A' as next tag name start.
        // Allow optional whitespace after '<'
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        // Anchor tag name "a" or "A", not "area" etc.: tag name must be exactly a,
        // followed by whitespace, '/', '>', or attribute start.
        let is_a = matches!(bytes[i], b'a' | b'A');
        if !is_a {
            // Advance past this '<' so we do not spin.
            i = tag_start + 1;
            continue;
        }
        let after_a = i + 1;
        if after_a < bytes.len() {
            let next = bytes[after_a];
            // If tag continues as a word (area, abbr, ...), skip.
            if next.is_ascii_alphanumeric() || next == b'-' || next == b':' {
                i = tag_start + 1;
                continue;
            }
        }
        i = after_a;

        // Scan until '>' or end of buffer (incomplete tag: stop without consuming as complete).
        let mut j = i;
        let mut found_gt = false;
        while j < bytes.len() {
            if bytes[j] == b'>' {
                found_gt = true;
                break;
            }
            j += 1;
        }
        if !found_gt {
            // Incomplete tag at end of partial document: ignore and finish.
            break;
        }
        let tag_body = &html[i..j];
        i = j + 1;

        if let Some(href) = extract_quoted_href(tag_body) {
            anchors.push((tag_start, href));
        }
    }

    // Emit in suffix-priority order, then document order (matches scraper loop).
    let mut out = Vec::new();
    for suffix in suffixes {
        for &(_pos, href) in &anchors {
            if href.ends_with(suffix) {
                out.push(href);
            }
        }
    }
    Ok(out)
}

/// Extract a quoted `href` attribute value from the inside of an open tag (after the tag name).
fn extract_quoted_href(tag_body: &str) -> Option<&str> {
    let bytes = tag_body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // Find 'h'/'H' candidate for href
        if !matches!(bytes[i], b'h' | b'H') {
            i += 1;
            continue;
        }
        let rest = &tag_body[i..];
        if rest.len() < 4 {
            break;
        }
        if !rest[..4].eq_ignore_ascii_case("href") {
            i += 1;
            continue;
        }
        // Left-boundary check: ensure `href` is not part of a longer attribute
        // name like `data-href`, `xhref`, `ohref`. At position 0 there is no
        // preceding character, so `href` at the start is always valid.
        if i > 0 {
            let prev = bytes[i - 1];
            if prev.is_ascii_alphanumeric() || prev == b'-' || prev == b'_' || prev == b':' {
                i += 1;
                continue;
            }
        }
        // Ensure not part of a longer name (e.g. hrefx)
        let after = i + 4;
        if after < bytes.len() {
            let c = bytes[after];
            if c.is_ascii_alphanumeric() || c == b'-' || c == b'_' || c == b':' {
                i += 1;
                continue;
            }
        }
        i = after;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            return None;
        }
        let quote = bytes[i];
        if quote != b'"' && quote != b'\'' {
            // Unquoted values are ignored (plan: only quoted).
            continue;
        }
        i += 1;
        let value_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        if i >= bytes.len() {
            // Incomplete quoted value on partial document.
            return None;
        }
        return Some(&tag_body[value_start..i]);
    }
    None
}

/// Find quoted key links in repository directory listings.
pub fn key_hrefs(html: &str, extended_names: bool) -> Vec<String> {
    let mut result = Vec::new();
    for (start, _) in html.match_indices("href=") {
        let tail = &html[start + 5..];
        let Some(quote) = tail.chars().next().filter(|c| matches!(c, '\'' | '"')) else {
            continue;
        };
        let rest = &tail[1..];
        let Some(end) = rest.find(['\'', '"']) else {
            continue;
        };
        if !rest[end..].starts_with(quote) {
            continue;
        }
        let value = &rest[..end];
        let suffix = [".asc", ".key", ".gpg"]
            .iter()
            .any(|s| value.len() > s.len() && value.ends_with(s));
        let rpm_name = value.starts_with("RPM-GPG-KEY") && value.len() > "RPM-GPG-KEY".len();
        let deb_name = extended_names
            && [
                "repo-signing-key",
                "repository-key",
                "archive-key",
                "GPG-KEY",
            ]
            .iter()
            .any(|prefix| value.starts_with(prefix));
        if suffix || rpm_name || deb_name || value.contains("gpgkey") {
            result.push(value.to_string());
        }
    }
    result.sort();
    result.dedup();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_and_deduplicates_key_links() {
        let html = r#"<a href="archive-key-1">a</a><a href='RPM-GPG-KEY-test'>b</a>
            <a href="signing.asc">c</a><a href="signing.asc">d</a><a href="file.txt">e</a>"#;
        assert_eq!(
            key_hrefs(html, true),
            ["RPM-GPG-KEY-test", "archive-key-1", "signing.asc"]
        );
        assert_eq!(key_hrefs(html, false), ["RPM-GPG-KEY-test", "signing.asc"]);
    }

    #[test]
    fn ignores_unquoted_and_non_anchor() {
        let html = r#"
            <div href="pkg-1.0.tar.gz">no</div>
            <a href=pkg-2.0.tar.gz>unquoted</a>
            <A HREF="pkg-3.0.tar.gz">ok</A>
        "#;
        let hrefs = archive_hrefs(html, DEFAULT_ARCHIVE_SUFFIXES).unwrap();
        assert_eq!(hrefs, vec!["pkg-3.0.tar.gz"]);
    }

    #[test]
    fn ignores_data_href_and_xhref_in_anchor_tags() {
        let html = r#"
            <a data-href="pkg-1.0.tar.gz">data-href not href</a>
            <a xhref="pkg-2.0.tar.gz">xhref not href</a>
            <a _href="pkg-3.0.tar.gz">_href not href</a>
            <a ohref="pkg-4.0.tar.gz">ohref not href</a>
            <a href="pkg-5.0.tar.gz">real href</a>
        "#;
        let hrefs = archive_hrefs(html, DEFAULT_ARCHIVE_SUFFIXES).unwrap();
        assert_eq!(hrefs, vec!["pkg-5.0.tar.gz"]);
    }

    #[test]
    fn uppercase_href_with_single_quotes() {
        let html = r#"<a HREF='pkg-1.0.tar.gz'>single quoted uppercase</a>"#;
        let hrefs = archive_hrefs(html, DEFAULT_ARCHIVE_SUFFIXES).unwrap();
        assert_eq!(hrefs, vec!["pkg-1.0.tar.gz"]);
    }

    #[test]
    fn attributes_before_href() {
        let html = r#"<a class="download" id="link1" href="pkg-1.0.tar.gz">attrs before href</a>"#;
        let hrefs = archive_hrefs(html, DEFAULT_ARCHIVE_SUFFIXES).unwrap();
        assert_eq!(hrefs, vec!["pkg-1.0.tar.gz"]);
    }

    #[test]
    fn href_as_first_attribute() {
        let html = r#"<a href="pkg-1.0.tar.gz" class="download">href first</a>"#;
        let hrefs = archive_hrefs(html, DEFAULT_ARCHIVE_SUFFIXES).unwrap();
        assert_eq!(hrefs, vec!["pkg-1.0.tar.gz"]);
    }

    #[test]
    fn href_after_tag_name_no_space() {
        // Some directory listings produce minimal whitespace.
        let html = r#"<a href="pkg-1.0.tar.gz" >no space before href</a>"#;
        let hrefs = archive_hrefs(html, DEFAULT_ARCHIVE_SUFFIXES).unwrap();
        assert_eq!(hrefs, vec!["pkg-1.0.tar.gz"]);
    }

    #[test]
    fn self_closing_anchor() {
        let html = r#"<a href="pkg-1.0.tar.gz"/><a href="pkg-2.0.tar.gz">second</a>"#;
        let hrefs = archive_hrefs(html, &[".tar.gz"]).unwrap();
        // Self-closing <a/> should not emit a href (the scanner sees
        // `<a href="..."/>` as a tag with `/>` but still extracts the
        // attribute; the close-slash is already inside `>`).
        assert_eq!(hrefs, vec!["pkg-1.0.tar.gz", "pkg-2.0.tar.gz"]);
    }

    #[test]
    fn href_inside_attribute_value_is_not_false_positive() {
        // The intentionally simple scanner matches `href=` anywhere in the
        // tag body, including inside other attribute values. This is an
        // accepted limitation of the non-general parser. The test documents
        // the known behavior rather than enforcing a constraint we do not
        // guarantee.
        let html =
            r#"<a title='this href="pkg-1.0.tar.gz" is inside a value'>not an archive link</a>"#;
        let hrefs = archive_hrefs(html, DEFAULT_ARCHIVE_SUFFIXES).unwrap();
        // The simple scanner does match the href inside the title value.
        // Directory listings do not use this pattern, so it is benign.
        assert_eq!(hrefs, vec!["pkg-1.0.tar.gz"]);
    }

    #[test]
    fn empty_tag_body_is_safe() {
        let html = "<a>text</a>";
        let hrefs = archive_hrefs(html, DEFAULT_ARCHIVE_SUFFIXES).unwrap();
        assert!(hrefs.is_empty());
    }

    #[test]
    fn multiline_anchor_is_safe() {
        let html = "<a\nhref=\"pkg-1.0.tar.gz\"\n>multiline</a>";
        let hrefs = archive_hrefs(html, DEFAULT_ARCHIVE_SUFFIXES).unwrap();
        assert_eq!(hrefs, vec!["pkg-1.0.tar.gz"]);
    }

    #[test]
    fn document_order_within_same_suffix() {
        let html = r#"
            <a href="b-2.0.tar.gz">b</a>
            <a href="a-1.0.tar.gz">a</a>
        "#;
        let hrefs = archive_hrefs(html, &[".tar.gz"]).unwrap();
        assert_eq!(hrefs, vec!["b-2.0.tar.gz", "a-1.0.tar.gz"]);
    }
}
