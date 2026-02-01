//! Unit tests for distribution detection

use ii::distro::{Distro, PackageManager};

#[test]
fn test_distro_ubuntu_mapping() {
    let distro = Distro::Ubuntu;
    assert_eq!(distro.package_manager(), PackageManager::Apt);
}

#[test]
fn test_distro_debian_mapping() {
    let distro = Distro::Debian;
    assert_eq!(distro.package_manager(), PackageManager::Apt);
}

#[test]
fn test_distro_fedora_mapping() {
    let distro = Distro::Fedora;
    assert_eq!(distro.package_manager(), PackageManager::Dnf);
}

#[test]
fn test_distro_arch_mapping() {
    let distro = Distro::Arch;
    assert_eq!(distro.package_manager(), PackageManager::Pacman);
}

#[test]
fn test_distro_opensuse_mapping() {
    let distro = Distro::OpenSUSE;
    assert_eq!(distro.package_manager(), PackageManager::Zypper);
}

#[test]
fn test_distro_alpine_mapping() {
    let distro = Distro::Alpine;
    assert_eq!(distro.package_manager(), PackageManager::Apk);
}

#[test]
fn test_package_manager_install_command_apt() {
    let pm = PackageManager::Apt;
    let cmd = pm.install_command(&["package1", "package2"]);
    assert!(cmd.iter().any(|c| c.contains("apt")));
    assert!(cmd.iter().any(|c| c.contains("install")));
}

#[test]
fn test_package_manager_install_command_pacman() {
    let pm = PackageManager::Pacman;
    let cmd = pm.install_command(&["package1"]);
    assert!(cmd.iter().any(|c| c.contains("pacman")));
    assert!(cmd.iter().any(|c| c.contains("S")));
}

#[test]
fn test_package_manager_remove_command_apt() {
    let pm = PackageManager::Apt;
    let cmd = pm.remove_command(&["package1"]);
    assert!(cmd.iter().any(|c| c.contains("apt")));
    assert!(cmd.iter().any(|c| c.contains("remove")));
}

#[test]
fn test_package_manager_update_command_dnf() {
    let pm = PackageManager::Dnf;
    let cmd = pm.update_command();
    assert!(cmd.iter().any(|c| c.contains("dnf")));
    assert!(cmd.iter().any(|c| c.contains("check-update")));
}
