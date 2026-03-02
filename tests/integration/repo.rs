use crate::common::TestEnv;
use predicates::prelude::*;

const TEST_KEY_URL: &str = "https://127.0.0.1:9/test-key.asc";

#[test]
fn test_cli_repo_help() {
    let env = TestEnv::new();
    env.cmd()
        .arg("repo")
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Repository management"));
}

#[test]
fn test_cli_repo_add_help() {
    let env = TestEnv::new();
    env.cmd()
        .arg("repo")
        .arg("add")
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Add a repository"));
}

#[test]
fn test_cli_repo_add_deb_with_no_key_persists_current_shape() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "deb",
            "test-deb",
            "https://example.com/debian",
            "--dist",
            "jammy",
            "--component",
            "main",
            "--no-key",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("SECURITY RISK"));

    let content = env.repo_contents("test-deb");
    assert!(content.contains("[deb]"));
    assert!(content.contains("dist = \"jammy\""));
    assert!(content.contains("component = \"main\""));
    assert!(content.contains("url = \"https://example.com/debian\""));
}

#[test]
fn test_cli_repo_add_rpm_with_no_key_persists_current_shape() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "rpm",
            "test-rpm",
            "https://example.com/rpm",
            "--no-key",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("SECURITY RISK"));

    let content = env.repo_contents("test-rpm");
    assert!(content.contains("[rpm]"));
    assert!(content.contains("url = \"https://example.com/rpm\""));
}

#[test]
fn test_cli_repo_add_deb_with_key_url_persists_current_shape() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "deb",
            "deb-keyed",
            "https://example.com/debian",
            "--dist",
            "jammy",
            "--component",
            "main",
            "--key-url",
            TEST_KEY_URL,
        ])
        .assert()
        .success();

    let content = env.repo_contents("deb-keyed");
    assert!(content.contains("[deb]"));
    assert!(content.contains("dist = \"jammy\""));
    assert!(content.contains("component = \"main\""));
    assert!(content.contains(&format!("key_url = \"{}\"", TEST_KEY_URL)));
}

#[test]
fn test_cli_repo_add_rpm_with_key_url_persists_current_shape() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "rpm",
            "rpm-keyed",
            "https://example.com/rpm",
            "--key-url",
            TEST_KEY_URL,
        ])
        .assert()
        .success();

    let content = env.repo_contents("rpm-keyed");
    assert!(content.contains("[rpm]"));
    assert!(content.contains(&format!("key_url = \"{}\"", TEST_KEY_URL)));
    assert!(content.contains("url = \"https://example.com/rpm\""));
}

#[test]
fn test_cli_repo_add_tarball_persists_archive_type_and_install_path() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "tarball",
            "tools",
            "https://example.com/tarballs",
            "--archive-type",
            "tar.xz",
            "--install-path",
            "/opt/ii/apps",
        ])
        .assert()
        .success();

    let content = env.repo_contents("tools");
    assert!(content.contains("[tarball]"));
    assert!(content.contains("archive_type = \"tar.xz\""));
    assert!(content.contains("install_path = \"/opt/ii/apps\""));
}

#[test]
fn test_cli_repo_add_tarball_without_flags_persists_defaults() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "tarball",
            "default-tools",
            "https://example.com/tarballs",
        ])
        .assert()
        .success();

    let content = env.repo_contents("default-tools");
    assert!(content.contains("[tarball]"));
    assert!(content.contains("archive_type = \"tar.gz\""));
    assert!(content.contains("install_path = \"/usr/local\""));
}

#[test]
fn test_cli_repo_list_shows_saved_repo() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "tarball",
            "tools",
            "https://example.com/tarballs",
        ])
        .assert()
        .success();

    env.cmd()
        .args(["repo", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("tools"));
}

#[test]
fn test_cli_repo_remove_deletes_repo_file() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "tarball",
            "to-remove",
            "https://example.com/tarballs",
        ])
        .assert()
        .success();

    assert!(env.repo_file("to-remove").exists());

    env.cmd()
        .args(["repo", "remove", "to-remove"])
        .assert()
        .success();

    assert!(!env.repo_file("to-remove").exists());
}

#[test]
fn test_cli_repo_add_requires_url() {
    let env = TestEnv::new();
    env.cmd()
        .args(["repo", "add", "deb", "test-repo"])
        .assert()
        .failure();
}

#[test]
fn test_cli_repo_add_deb_rejects_duplicate_dist_inputs() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "deb",
            "dup-dist",
            "https://example.com/debian",
            "jammy",
            "--dist",
            "noble",
        ])
        .assert()
        .failure();

    assert!(!env.repo_file("dup-dist").exists());
}

#[test]
fn test_cli_repo_add_rpm_rejects_extra_positional_args() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "rpm",
            "bad-rpm",
            "https://example.com/rpm",
            "extra",
        ])
        .assert()
        .failure();

    assert!(!env.repo_file("bad-rpm").exists());
}

#[test]
fn test_cli_repo_add_rejects_invalid_repo_name() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "tarball",
            "bad/name",
            "https://example.com/tarballs",
        ])
        .assert()
        .failure();

    assert!(!env.repo_file("bad/name").exists());
}

#[test]
fn test_cli_repo_add_rejects_insecure_url() {
    let env = TestEnv::new();

    env.cmd()
        .args([
            "repo",
            "add",
            "tarball",
            "bad-url",
            "http://example.com/tarballs",
        ])
        .assert()
        .failure();

    assert!(!env.repo_file("bad-url").exists());
}
