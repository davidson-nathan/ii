use super::prompts::{Prompt, PromptBehavior};
use super::{output, CompletionShell};
use crate::app::language::environment;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

const START: &str = "# >>> ii lang >>>";
const END: &str = "# <<< ii lang <<<";

fn invalid(message: &str) -> IiError {
    IiError::InvalidOperation(message.into())
}

fn detect() -> Result<CompletionShell> {
    let shell = std::env::var_os("SHELL").unwrap_or_default();
    match Path::new(&shell).file_name().and_then(|s| s.to_str()) {
        Some("bash") => Ok(CompletionShell::Bash),
        Some("zsh") => Ok(CompletionShell::Zsh),
        Some("fish") => Ok(CompletionShell::Fish),
        Some("tlsh") => Ok(CompletionShell::Tlsh),
        _ => Err(invalid(
            "Specify your shell with ii lang shell-setup bash, zsh or fish",
        )),
    }
}

fn startup(shell: CompletionShell) -> Result<(PathBuf, &'static str)> {
    let home = dirs::home_dir().ok_or_else(|| invalid("Cannot locate home directory"))?;
    let (path, line) = match shell {
        CompletionShell::Bash => (home.join(".bashrc"), r#"eval "$(PATH="$HOME/.local/bin:/usr/local/bin:$PATH" ii lang shell-init bash)""#),
        CompletionShell::Zsh => (std::env::var_os("ZDOTDIR").map(PathBuf::from).unwrap_or(home).join(".zshrc"), r#"eval "$(PATH="$HOME/.local/bin:/usr/local/bin:$PATH" ii lang shell-init zsh)""#),
        CompletionShell::Fish => (dirs::config_dir().ok_or_else(|| invalid("Cannot locate Fish configuration"))?.join("fish/config.fish"), "fish_add_path --path --prepend $HOME/.local/bin /usr/local/bin; ii lang shell-init fish | source"),
        CompletionShell::Tlsh => return Err(invalid("Tlsh uses workspace configuration. Run ii lang shell-init tlsh and review the output for your workspace.")),
    };
    if !path.is_absolute() {
        return Err(invalid("Shell configuration path must be absolute"));
    }
    Ok((path, line))
}

fn legacy_line(line: &str) -> Option<&'static str> {
    match line {
        r#"eval "$(PATH="$HOME/.local/bin:/usr/local/bin:$PATH" ii lang shell-init bash)""# =>
            Some(r#"eval "$(ii lang shell-init bash)""#),
        r#"eval "$(PATH="$HOME/.local/bin:/usr/local/bin:$PATH" ii lang shell-init zsh)""# =>
            Some(r#"eval "$(ii lang shell-init zsh)""#),
        "fish_add_path --path --prepend $HOME/.local/bin /usr/local/bin; ii lang shell-init fish | source" =>
            Some("ii lang shell-init fish | source"),
        _ => None,
    }
}

pub fn offer(config: &Config, prompt: PromptBehavior) {
    if config.dry_run() || environment::system_root(config) || crate::security::Security::is_root()
    {
        return;
    }
    if prompt.assumes_yes() || prompt.non_interactive || !Prompt::is_tty() {
        let paths = std::env::var_os("PATH").unwrap_or_default();
        if let Some(home) = dirs::home_dir() {
            let bin = home.join(".local/bin");
            if !std::env::split_paths(&paths).any(|path| path == bin) {
                output::info("For ii launchers in PATH, run ii lang shell-setup as your user.");
            }
        }
        return;
    }
    if let Err(err) = setup(None, false, false, false, prompt, true) {
        output::warning(format!("Runtime installed. Shell setup skipped. {err}"));
    }
}

pub fn run(
    config: &Config,
    shell: Option<CompletionShell>,
    check: bool,
    remove: bool,
    prompt: PromptBehavior,
) -> Result<()> {
    if environment::system_root(config) || crate::security::Security::is_root() {
        return Err(invalid("Run shell-setup as your normal user without sudo"));
    }
    setup(shell, check, remove, config.dry_run(), prompt, false)
}

fn setup(
    shell: Option<CompletionShell>,
    check: bool,
    remove: bool,
    dry_run: bool,
    prompt: PromptBehavior,
    automatic: bool,
) -> Result<()> {
    let shell = match shell {
        Some(s) => s,
        None => detect()?,
    };
    let (path, line) = startup(shell)?;
    configure(&path, line, check, remove, dry_run, prompt, automatic)
}

fn configure(
    path: &Path,
    line: &str,
    check: bool,
    remove: bool,
    dry_run: bool,
    prompt: PromptBehavior,
    automatic: bool,
) -> Result<()> {
    let original = read(path)?;
    let old = original.as_ref().map_or("", |file| file.content.as_str());
    let block = format!("{START}\n{line}\n{END}\n");
    let is_block = |block: &str| old.starts_with(block) || old.contains(&format!("\n{block}"));
    let legacy = legacy_line(line);
    let legacy_block = legacy.map(|line| format!("{START}\n{line}\n{END}\n"));
    let current_managed = is_block(&block);
    let old_managed = legacy_block.as_deref().is_some_and(is_block);
    let managed = current_managed || old_managed;
    let present = old
        .lines()
        .any(|l| l.trim() == line || legacy == Some(l.trim()));
    if check {
        output::info(format!(
            "{}: {}",
            path.display(),
            if present { "configured" } else { "missing" }
        ));
        return if present {
            Ok(())
        } else {
            Err(invalid("Shell integration missing"))
        };
    }
    if (old.contains(START) || old.contains(END))
        && (!managed || old.matches(START).count() != 1 || old.matches(END).count() != 1)
    {
        return Err(invalid(
            "Review the modified or duplicate ii shell block manually",
        ));
    }
    if (remove && !managed) || (!remove && present && !old_managed) {
        if !automatic {
            output::info(if remove {
                "No ii-managed block to remove"
            } else {
                "Shell integration already configured"
            });
        }
        return Ok(());
    }
    let upgrading = old_managed && !remove;
    let action = if remove {
        "Remove ii initialization from"
    } else if upgrading {
        "Upgrade ii initialization in"
    } else {
        "Add ii initialization to"
    };
    let message = format!("{action} {}", path.display());
    if dry_run {
        output::info(format!("Would {message}"));
        return Ok(());
    }
    if !Prompt::new(format!("{message}?"))
        .default_no()
        .ask_behavior(prompt)?
    {
        output::info("Shell unchanged. Run ii lang shell-setup to configure it later.");
        return Ok(());
    }
    let existing_block = if old_managed {
        legacy_block.as_deref().unwrap()
    } else {
        &block
    };
    let updated = if remove {
        old.replacen(existing_block, "", 1)
    } else if upgrading {
        old.replacen(existing_block, &block, 1)
    } else {
        let separator = if old.is_empty() || old.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        format!("{old}{separator}{block}")
    };
    save(path, original.as_ref(), &updated)?;
    output::info("Shell configuration updated. Open a new terminal to apply it.");
    Ok(())
}

struct StartupFile {
    content: String,
    file: fs::File,
    metadata: fs::Metadata,
}

fn read(path: &Path) -> Result<Option<StartupFile>> {
    let mut file = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.nlink() != 1
        || metadata.uid() != crate::infra::unix::effective_uid()
    {
        return Err(invalid(
            "Shell setup requires a regular, user-owned file without links",
        ));
    }
    let mut content = String::new();
    file.read_to_string(&mut content)?;
    Ok(Some(StartupFile {
        content,
        file,
        metadata,
    }))
}

#[cfg(target_os = "linux")]
fn copy_attributes(source: &fs::File, destination: &fs::File) -> Result<()> {
    use std::ffi::CStr;
    let src = source.as_raw_fd();
    let dst = destination.as_raw_fd();
    let size = unsafe { libc::flistxattr(src, std::ptr::null_mut(), 0) };
    if size < 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ENOTSUP) {
            return Ok(());
        }
        return Err(error.into());
    }
    if size == 0 {
        return Ok(());
    }
    let mut names = vec![0u8; size as usize];
    let count = unsafe { libc::flistxattr(src, names.as_mut_ptr().cast(), names.len()) };
    if count < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    names.truncate(count as usize);
    for name in names.split_inclusive(|byte| *byte == 0) {
        let name =
            CStr::from_bytes_with_nul(name).map_err(|_| invalid("Invalid shell file attribute"))?;
        let size = unsafe { libc::fgetxattr(src, name.as_ptr(), std::ptr::null_mut(), 0) };
        if size < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let mut value = vec![0u8; size as usize];
        let count =
            unsafe { libc::fgetxattr(src, name.as_ptr(), value.as_mut_ptr().cast(), value.len()) };
        if count < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        value.truncate(count as usize);
        let mut existing = vec![0u8; value.len()];
        let count = unsafe {
            libc::fgetxattr(
                dst,
                name.as_ptr(),
                existing.as_mut_ptr().cast(),
                existing.len(),
            )
        };
        if count >= 0 && count as usize == value.len() && existing == value {
            continue;
        }
        let result =
            unsafe { libc::fsetxattr(dst, name.as_ptr(), value.as_ptr().cast(), value.len(), 0) };
        if result != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn copy_attributes(_: &fs::File, _: &fs::File) -> Result<()> {
    Ok(())
}

fn save(path: &Path, original: Option<&StartupFile>, updated: &str) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| invalid("Missing startup directory"))?;
    fs::create_dir_all(dir)?;
    let mut staged = tempfile::NamedTempFile::new_in(dir)?;
    staged.write_all(updated.as_bytes())?;
    if let Some(old) = original {
        let staged_meta = staged.as_file().metadata()?;
        if staged_meta.gid() != old.metadata.gid() {
            // Preserve the original group or fail before replacing the file.
            let result =
                unsafe { libc::fchown(staged.as_raw_fd(), libc::uid_t::MAX, old.metadata.gid()) };
            if result != 0 {
                return Err(std::io::Error::last_os_error().into());
            }
        }
        copy_attributes(&old.file, staged.as_file())?;
        staged
            .as_file()
            .set_permissions(old.metadata.permissions())?;
        staged.as_file().sync_all()?;
        let current =
            read(path)?.ok_or_else(|| invalid("Shell file changed during setup. Retry."))?;
        if current.content != old.content
            || current.metadata.dev() != old.metadata.dev()
            || current.metadata.ino() != old.metadata.ino()
            || current.metadata.ctime() != old.metadata.ctime()
            || current.metadata.ctime_nsec() != old.metadata.ctime_nsec()
        {
            return Err(invalid("Shell file changed during setup. Retry."));
        }
        staged.persist(path).map_err(|e| e.error)?;
    } else {
        staged.as_file().sync_all()?;
        staged.persist_noclobber(path).map_err(|e| e.error)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const LINE: &str = r#"eval "$(ii lang shell-init zsh)""#;

    fn edit(path: &Path, remove: bool) -> Result<()> {
        configure(
            path,
            LINE,
            false,
            remove,
            false,
            PromptBehavior::from_cli(true, true),
            false,
        )
    }

    #[test]
    fn preserves_user_lines_and_permissions_without_backups() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(".zshrc");
        let old = "# user config\n";
        fs::write(&path, old).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        edit(&path, false).unwrap();
        edit(&path, false).unwrap();
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
        let content = fs::read_to_string(&path).unwrap();
        assert_eq!(content.matches(LINE).count(), 1);
        fs::write(&path, format!("{content}# after\n")).unwrap();
        edit(&path, true).unwrap();
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "# user config\n# after\n"
        );
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    }

    #[test]
    fn refuses_to_replace_a_changed_file() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(".zshrc");
        fs::write(&path, "# original\n").unwrap();
        let original = read(&path).unwrap().unwrap();
        fs::write(&path, "# changed\n").unwrap();
        assert!(save(&path, Some(&original), "# replacement\n").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "# changed\n");
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn preserves_extended_attributes() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(".zshrc");
        fs::write(&path, "# user config\n").unwrap();
        let file = fs::File::open(&path).unwrap();
        let name = c"user.ii-test";
        let value = b"preserve";
        let result = unsafe {
            libc::fsetxattr(
                file.as_raw_fd(),
                name.as_ptr(),
                value.as_ptr().cast(),
                value.len(),
                0,
            )
        };
        if result != 0 {
            let error = std::io::Error::last_os_error();
            assert_eq!(error.raw_os_error(), Some(libc::ENOTSUP));
            return;
        }
        edit(&path, false).unwrap();
        let updated = fs::File::open(path).unwrap();
        let mut actual = vec![0u8; value.len()];
        let count = unsafe {
            libc::fgetxattr(
                updated.as_raw_fd(),
                name.as_ptr(),
                actual.as_mut_ptr().cast(),
                actual.len(),
            )
        };
        assert_eq!(count, value.len() as isize);
        assert_eq!(actual, value);
    }

    #[test]
    fn protects_manual_and_modified_hooks_and_links() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(".zshrc");
        fs::write(&path, LINE).unwrap();
        edit(&path, false).unwrap();
        edit(&path, true).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), LINE);
        fs::write(&path, format!("{START}\ncustom\n{END}\n")).unwrap();
        assert!(edit(&path, true).is_err());
        let link = temp.path().join("link");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(read(&link).is_err());
    }

    #[test]
    fn check_dry_run_and_noninteractive_without_consent_do_not_write() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("nested/config.fish");
        let prompt = PromptBehavior::from_cli(false, true);
        assert!(configure(&path, LINE, true, false, false, prompt, false).is_err());
        configure(&path, LINE, false, false, true, prompt, false).unwrap();
        assert!(configure(&path, LINE, false, false, false, prompt, false).is_err());
        assert!(!path.parent().unwrap().exists());
        edit(&path, false).unwrap();
        configure(&path, LINE, true, false, false, prompt, false).unwrap();
    }

    #[test]
    fn upgrades_and_removes_legacy_managed_blocks() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(".zshrc");
        let new_line =
            r#"eval "$(PATH="$HOME/.local/bin:/usr/local/bin:$PATH" ii lang shell-init zsh)""#;
        let original = format!("# user\n{START}\n{LINE}\n{END}\n");
        fs::write(&path, &original).unwrap();
        let prompt = PromptBehavior::from_cli(true, false);
        configure(&path, new_line, false, false, false, prompt, false).unwrap();
        let updated = fs::read_to_string(&path).unwrap();
        assert!(updated.contains(new_line));
        assert!(updated.starts_with("# user\n"));
        configure(&path, new_line, false, true, false, prompt, false).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "# user\n");
    }
}
