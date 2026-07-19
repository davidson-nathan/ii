//! Contract: archive link extraction preserves scraper-equivalent discovery rules.

use ii::infra::html_links::{archive_hrefs, DEFAULT_ARCHIVE_SUFFIXES, MAX_DOCUMENT_BYTES};

#[test]
fn fixture_listing_preserves_suffix_priority_and_filters() {
    let html = include_str!("fixtures/html/archive-listing.html");
    let hrefs = archive_hrefs(html, DEFAULT_ARCHIVE_SUFFIXES).expect("parse listing");
    // Priority: .tar.gz, .tar.bz2, .tar.xz, .zip (document order within each).
    assert_eq!(
        hrefs,
        vec![
            "demo-4.5.6.tar.gz",
            "demo-2.0.0.tar.bz2",
            "demo-3.1.4.tar.xz",
            "demo-1.2.3.zip",
        ]
    );
}

#[test]
fn rejects_oversized_input() {
    let mut html = String::from(r#"<a href="x.tar.gz">x</a>"#);
    html.push_str(&"a".repeat(MAX_DOCUMENT_BYTES));
    assert!(archive_hrefs(&html, DEFAULT_ARCHIVE_SUFFIXES).is_err());
}

#[test]
fn partial_document_incomplete_tag_is_safe() {
    let html = r#"<a href="pkg-1.0.0.tar.gz">ok</a><a href="cut"#;
    let hrefs = archive_hrefs(html, DEFAULT_ARCHIVE_SUFFIXES).unwrap();
    assert_eq!(hrefs, vec!["pkg-1.0.0.tar.gz"]);
}
