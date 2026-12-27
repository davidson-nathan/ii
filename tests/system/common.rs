use std::process::{Command, Stdio};

pub fn verify_container() -> String {
    let target = std::env::var("II_DOCKER_TARGET").expect("use scripts/docker-test.sh");
    assert!(matches!(
        target.as_str(),
        "debian" | "ubuntu" | "arch" | "fedora"
    ));
    assert!(std::path::Path::new("/.dockerenv").is_file());
    assert_eq!(std::fs::read_to_string("/opt/ii/distro").unwrap(), target);
    assert!(std::fs::read_to_string("/etc/os-release")
        .unwrap()
        .lines()
        .any(|line| line
            .strip_prefix("ID=")
            .is_some_and(|id| id.trim_matches('"') == target)));
    assert_eq!(
        Command::new("id").arg("-u").output().unwrap().stdout,
        b"0\n"
    );
    target
}

pub fn installed(target: &str) -> bool {
    let mut query = match target {
        "debian" | "ubuntu" => {
            let mut cmd = Command::new("dpkg-query");
            cmd.args(["-W", "-f=${db:Status-Status}", "htop"]);
            cmd
        }
        "arch" => {
            let mut cmd = Command::new("pacman");
            cmd.args(["-Q", "htop"]);
            cmd
        }
        "fedora" => {
            let mut cmd = Command::new("rpm");
            cmd.args(["-q", "htop"]);
            cmd
        }
        _ => unreachable!(),
    };
    let out = query.output().unwrap();
    assert!(matches!(out.status.code(), Some(0 | 1)), "{out:?}");
    out.status.success() && (!matches!(target, "debian" | "ubuntu") || out.stdout == b"installed")
}

pub fn ii(args: &[&str]) {
    let status = Command::new(env!("CARGO_BIN_EXE_ii"))
        .args(["--system", "--yes", "--non-interactive"])
        .args(args)
        .stdin(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "ii {args:?} failed with {status}");
}
