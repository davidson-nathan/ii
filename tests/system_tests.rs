//! Lifecycle system tests (local, ignored by default).
//!
//! - **Native PM**: Distrobox multi-machine, `enter --root`, allowlist vim/htop
//! - **Git / URL**: current **host** only, user mode + mandatory slots (cross-platform)
//! - **Cross**: not implemented (see `dev/plans/09-distrobox-cross-system-tests.md`)
//!
//! Always uses the workspace-built `ii` via a project-relative path.

#[path = "system/common.rs"]
mod common;

use common::*;

fn ii_rel() -> std::path::PathBuf {
    built_ii_relative().expect("cargo-built or target/debug/ii relative path")
}

// ─── Distrobox: native only (one machine per distro) ─────────────────────────

fn native_lifecycle(target: DistroTarget) {
    eprintln!(
        "[ii-system-test] === native_lifecycle for container={} (pm={}) ===",
        target.distrobox_name, target.package_manager
    );
    eprintln!(
        "[ii-system-test] ONE distrobox session: enter --root --no-tty {} -- sudo sh -c 'install then remove'",
        target.distrobox_name
    );

    confirm_native_system_test_run().expect("native system test confirmation");
    eprintln!("[ii-system-test] step: validate container exists");
    validate_target(&target).expect("container must exist");

    let ii = ii_rel();
    eprintln!(
        "[ii-system-test] step: resolve built ii -> {}",
        ii.display()
    );

    eprintln!(
        "[ii-system-test] step: single-session install+remove {:?} (may take minutes on first dnf/apt)",
        NATIVE_PACKAGES
    );
    let out = native_install_remove_one_session(&target, &ii)
        .expect("distrobox one-session install+remove");

    eprintln!(
        "[ii-system-test] === native_lifecycle {} finished ok={} ===",
        target.distrobox_name,
        out.status.success()
    );

    assert!(
        out.status.success(),
        "native install+remove session failed on {} using {} (see live Distrobox/ii output above)",
        target.distrobox_name,
        ii.display()
    );
}

#[test]
#[ignore = "Distrobox native: interactive + enter --root"]
fn native_lifecycle_debian() {
    native_lifecycle(find_native_target("debian").unwrap());
}

#[test]
#[ignore = "Distrobox native: interactive + enter --root"]
fn native_lifecycle_ubuntu() {
    native_lifecycle(find_native_target("ubuntu").unwrap());
}

#[test]
#[ignore = "Distrobox native: interactive + enter --root"]
fn native_lifecycle_arch() {
    native_lifecycle(find_native_target("arch").unwrap());
}

#[test]
#[ignore = "Distrobox native: interactive + enter --root"]
fn native_lifecycle_fedora() {
    native_lifecycle(find_native_target("fedora").unwrap());
}

#[test]
#[ignore = "Distrobox native: dry-run registry + binary under --root"]
fn dry_run_native_registry_and_built_ii() {
    confirm_native_system_test_run().expect("native system test confirmation");
    let ii = ii_rel();
    eprintln!("ii_rel={}", ii.display());
    for target in native_targets() {
        match validate_target(&target) {
            Ok(()) => {
                let root_ok = ensure_ii_visible_root(&target, &ii);
                eprintln!(
                    "target={} container={} root_ii={:?}",
                    target.name,
                    target.distrobox_name,
                    root_ok.is_ok()
                );
            }
            Err(e) => eprintln!("skip {}: {e}", target.name),
        }
    }
}

// ─── Host: git / url with slots (no Distrobox matrix) ────────────────────────

/// Git release install on the **current host** into a dedicated slot, then remove.
///
/// Git installs are not distro-specific; running them in every Distrobox only
/// reuses the shared home and the same user DB. Host + slot is enough.
#[test]
#[ignore = "host network: git install with slot"]
fn host_git_install_with_slot() {
    let ii = ii_rel();
    let slot = test_slot("git");

    let install_out =
        host_ii(&ii, &["install", HOST_GIT_SPEC, "--slot", &slot, "-y"]).expect("host git install");

    let remove_spec = format!("bat@{slot}");
    let _ = host_ii(&ii, &["remove", &remove_spec, "-y"]);

    assert!(
        install_out.status.success(),
        "host git install with slot failed\nslot={slot}\n{}",
        format_output("install", &install_out)
    );
}

/// URL install on the **current host** into a dedicated slot, then remove.
#[test]
#[ignore = "host network: url install with slot"]
fn host_url_install_with_slot() {
    let ii = ii_rel();
    let slot = test_slot("url");

    let install_out = host_ii(
        &ii,
        &[
            "install",
            HOST_URL_SPEC,
            "--slot",
            &slot,
            "--name",
            HOST_URL_NAME,
            "-y",
        ],
    )
    .expect("host url install");

    let remove_spec = format!("{HOST_URL_NAME}@{slot}");
    let _ = host_ii(&ii, &["remove", &remove_spec, "-y"]);

    assert!(
        install_out.status.success(),
        "host url install with slot failed\nslot={slot}\n{}",
        format_output("install", &install_out)
    );
}
