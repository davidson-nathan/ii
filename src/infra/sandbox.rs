//! Optional network isolation for AppImage extraction.
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

fn bwrap_args(image: &Path, work: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "--unshare-all",
        "--die-with-parent",
        "--new-session",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    for dir in ["/usr", "/lib", "/lib64", "/bin"] {
        if Path::new(dir).exists() {
            args.extend(["--ro-bind".into(), dir.into(), dir.into()]);
        }
    }
    args.extend([
        "--ro-bind".into(),
        image.as_os_str().to_owned(),
        "/appimage".into(),
        "--bind".into(),
        work.as_os_str().to_owned(),
        "/work".into(),
        "--chdir".into(),
        "/work".into(),
        "--setenv".into(),
        "HOME".into(),
        "/tmp".into(),
        "/appimage".into(),
        "--appimage-extract".into(),
    ]);
    args
}

pub fn extract_appimage(image: &Path, work: &Path) -> std::io::Result<std::process::ExitStatus> {
    if let Ok(bwrap) = which::which("bwrap") {
        let image = image.canonicalize()?;
        let work = work.canonicalize()?;
        Command::new(bwrap)
            .args(bwrap_args(&image, &work))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
    } else {
        tracing::warn!("bwrap unavailable; AppImage extraction will run without network isolation");
        Command::new(image)
            .arg("--appimage-extract")
            .current_dir(work)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arguments_isolate_network_and_bind_only_required_paths() {
        let args = bwrap_args(Path::new("/test/image"), Path::new("/test/work"));
        assert!(args.contains(&OsString::from("--unshare-all")));
        assert!(args.contains(&OsString::from("--ro-bind")));
        assert!(args.contains(&OsString::from("--tmpfs")));
        assert!(args.windows(2).any(|pair| pair == ["--chdir", "/work"]));
        assert_eq!(args.last().unwrap(), "--appimage-extract");
    }
}
