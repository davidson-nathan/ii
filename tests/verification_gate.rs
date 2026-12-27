use std::io::{Read, Write};
use std::net::TcpListener;

use ii::core::errors::IiError;
use ii::infra::download::Downloader;
use ii::infra::verification::{parse_checksum, verify_file, VerificationOptions};

#[cfg(feature = "cli")]
#[tokio::test]
async fn direct_tarball_requires_verification_before_creating_install_directory() {
    use ii::backends::cli::detect::PackageManager;
    use ii::backends::cli::PackageManagerExecutor;

    let temp = tempfile::tempdir().unwrap();
    let dest = temp.path().join("install");
    let executor = PackageManagerExecutor::with_pm(PackageManager::Apt, &ii::Config::default());
    let result = executor
        .install_tarball(
            "https://example.invalid/tool.tar.gz",
            dest.to_str().unwrap(),
        )
        .await;
    assert!(matches!(result, Err(IiError::MissingVerification { .. })));
    assert!(!dest.exists());
}

#[test]
fn verification_requires_a_digest_or_explicit_opt_out() {
    let options = VerificationOptions::default();
    let error = options
        .expected("url:https://example.invalid/tool", None)
        .unwrap_err();
    assert!(matches!(error, IiError::MissingVerification { .. }));
    assert_eq!(error.exit_code(), 26);
    assert!(VerificationOptions {
        insecure: true,
        checksum: None
    }
    .expected("test", None)
    .unwrap()
    .is_none());
    let digest = "A".repeat(64);
    assert_eq!(
        options.expected("test", Some(digest)).unwrap().unwrap(),
        "a".repeat(64)
    );
    assert!(parse_checksum("bad").is_err());
    assert!(VerificationOptions {
        insecure: true,
        checksum: Some("bad".into())
    }
    .expected("test", None)
    .is_err());
}

#[test]
fn cached_file_is_checked() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("artifact");
    std::fs::write(&file, b"tampered").unwrap();
    assert!(matches!(
        verify_file(&file, Some(&"0".repeat(64))),
        Err(IiError::IntegrityError(_))
    ));
}

#[tokio::test]
async fn download_rejects_oversized_content_length() {
    // This integration test process uses HTTP only for its loopback server.
    std::env::set_var("II_ALLOW_HTTP", "1");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/file", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0; 1024];
        let _ = stream.read(&mut request);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\n")
            .unwrap();
    });
    let temp = tempfile::tempdir().unwrap();
    let dest = temp.path().join("download");
    let result = Downloader::new()
        .with_max_download_bytes(10)
        .download(&url, &dest)
        .await;
    server.join().unwrap();
    assert!(matches!(result, Err(IiError::DownloadFailed(_))));
    assert!(!dest.exists());
}

#[test]
fn history_migration_preserves_existing_operations() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.db");
    let db = rusqlite::Connection::open(&path).unwrap();
    ii::core::schema::SchemaManager::initialize(&db).unwrap();
    let history = ii::core::history::History::new(&path).unwrap();
    let id = history.record_install("existing").unwrap();
    db.execute_batch("DROP TABLE operation_verifications; PRAGMA user_version = 1;")
        .unwrap();
    ii::core::schema::SchemaManager::initialize(&db).unwrap();
    assert_eq!(history.get(id).unwrap().package, "existing");
    assert!(history.verification(id).unwrap().is_none());
    let evidence = ii::infra::verification::Provenance {
        verified_key_fingerprint: Some("A".repeat(40)),
        expected_checksum: Some("b".repeat(64)),
        computed_checksum: "b".repeat(64),
    };
    history.record_verification(id, &evidence).unwrap();
    assert_eq!(
        history.verification(id).unwrap().unwrap().computed_checksum,
        evidence.computed_checksum
    );
}

#[tokio::test]
async fn url_install_fails_before_network_without_verification() {
    let temp = tempfile::tempdir().unwrap();
    let db = rusqlite::Connection::open(temp.path().join("history.db")).unwrap();
    ii::core::schema::SchemaManager::initialize(&db).unwrap();
    let mut history = ii::core::history::History::new(&temp.path().join("history.db")).unwrap();
    let config = ii::Config::default();
    let result = ii::app::url::install(
        &config,
        &mut history,
        "url:https://example.invalid/tool.tar.gz",
        None,
        ii::cli::prompts::PromptBehavior::default(),
        Some(false),
        None,
    )
    .await;
    assert!(matches!(result, Err(IiError::MissingVerification { .. })));
}

#[tokio::test]
async fn release_without_a_checksum_is_rejected() {
    let asset = ii::app::git::GitAsset::from_name_and_url(
        "tool.tar.gz".into(),
        "https://example.invalid/tool.tar.gz".into(),
        1,
    );
    let release = ii::app::git::GitRelease {
        version: "1".into(),
        name: None,
        prerelease: false,
        assets: vec![asset.clone()],
    };
    let result = ii::infra::verification::release_checksum(
        &VerificationOptions::default(),
        &release,
        &asset,
        &mut Downloader::new(),
    )
    .await;
    assert!(matches!(result, Err(IiError::MissingVerification { .. })));
}

#[tokio::test]
async fn listed_sidecar_with_invalid_transport_is_rejected() {
    let asset = ii::app::git::GitAsset::from_name_and_url(
        "tool.tar.gz".into(),
        "https://example.invalid/tool.tar.gz".into(),
        1,
    );
    let release = ii::app::git::GitRelease {
        version: "v1".into(),
        name: None,
        prerelease: false,
        assets: vec![
            asset.clone(),
            ii::app::git::GitAsset::from_name_and_url(
                "SHA256SUMS".into(),
                "file:///sums".into(),
                1,
            ),
        ],
    };
    let result = ii::infra::verification::release_checksum(
        &VerificationOptions::default(),
        &release,
        &asset,
        &mut Downloader::new(),
    )
    .await;
    assert!(result.is_err());
}

#[test]
fn explicit_bypass_and_trust_have_distinct_cli_paths() {
    use clap::Parser;
    use ii::{Cli, Commands};
    for target in [
        "git:https://github.com/owner/tool",
        "app:https://example.org/a.AppImage",
        "url:https://example.org/tool",
        "tar:tool",
    ] {
        let args = ii::cli::shortcuts::expand_args(["ii", target, "--skip-verification"]);
        assert!(matches!(
            Cli::try_parse_from(args).unwrap().command,
            Some(Commands::Install { insecure: true, .. })
        ));
    }
    assert!(Cli::try_parse_from([
        "ii",
        "install",
        "tar:tool",
        "--insecure",
        "--checksum",
        &"a".repeat(64)
    ])
    .is_err());
    let args = ii::cli::shortcuts::expand_args(["ii", "trust", "list"]);
    assert!(matches!(
        Cli::try_parse_from(args).unwrap().command,
        Some(Commands::Trust { .. })
    ));
}

#[tokio::test]
async fn release_sidecar_selects_exact_archive_and_insecure_skips_lookup() {
    std::env::set_var("II_ALLOW_HTTP", "1");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/sums", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0; 1024];
        let _ = stream.read(&mut buf);
        let body = format!("{}  other\n{}  tool\n", "a".repeat(64), "b".repeat(64));
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    let asset = ii::app::git::GitAsset::from_name_and_url(
        "tool".into(),
        "https://example.invalid/tool".into(),
        1,
    );
    let release = ii::app::git::GitRelease {
        version: "v1".into(),
        name: None,
        prerelease: false,
        assets: vec![
            asset.clone(),
            ii::app::git::GitAsset::from_name_and_url("SHA256SUMS.txt".into(), url, 1),
        ],
    };
    let mut downloader = Downloader::new();
    let check = ii::infra::verification::release_checksum(
        &VerificationOptions::default(),
        &release,
        &asset,
        &mut downloader,
    )
    .await
    .unwrap();
    assert_eq!(check, Some("b".repeat(64)));
    server.join().unwrap();
    let bypass = VerificationOptions {
        insecure: true,
        checksum: None,
    };
    assert_eq!(
        ii::infra::verification::release_checksum(&bypass, &release, &asset, &mut downloader)
            .await
            .unwrap(),
        None
    );
}
