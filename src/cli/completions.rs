use crate::cli::CompletionShell;
use crate::core::errors::{IiError, Result};
use std::ffi::{CString, OsStr};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

const COMPLETIONS_DIR: &str = "completions";
const TLSH_COMPLETION_FILE: &str = "ii.tlps";
const TLSH_MANIFEST_FILE: &str = "workspace.tlsh.tlps";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TlshCompletionInstall {
    pub path: PathBuf,
    pub changed: bool,
}

pub fn validate_workspace_shell(shell: CompletionShell) -> Result<()> {
    if shell == CompletionShell::Tlsh {
        Ok(())
    } else {
        Err(IiError::InvalidOperation(
            "--workspace is valid only with `ii completions tlsh`".to_string(),
        ))
    }
}

pub fn install_tlsh_completion(
    workspace: &Path,
    completion: &[u8],
    force: bool,
) -> Result<TlshCompletionInstall> {
    let workspace_dir = open_directory_path_no_follow(workspace)?;
    require_regular_file(
        &workspace_dir,
        OsStr::new(TLSH_MANIFEST_FILE),
        &workspace.join(TLSH_MANIFEST_FILE),
    )?;

    let completions_path = workspace.join(COMPLETIONS_DIR);
    let completions_dir = open_or_create_directory(
        &workspace_dir,
        OsStr::new(COMPLETIONS_DIR),
        &completions_path,
    )?;
    let destination = completions_path.join(TLSH_COMPLETION_FILE);

    if let Some(mut existing) = open_regular_file_optional(
        &completions_dir,
        OsStr::new(TLSH_COMPLETION_FILE),
        &destination,
    )? {
        let mut bytes = Vec::new();
        existing.read_to_end(&mut bytes).map_err(IiError::IoError)?;
        if bytes == completion {
            return Ok(TlshCompletionInstall {
                path: destination,
                changed: false,
            });
        }
        if !force {
            return Err(IiError::InvalidOperation(format!(
                "{} already exists with different content; retry with --force to replace it",
                destination.display()
            )));
        }
    }

    write_completion_atomically(&completions_dir, completion, force, &destination)?;
    Ok(TlshCompletionInstall {
        path: destination,
        changed: true,
    })
}

fn open_directory_path_no_follow(path: &Path) -> Result<File> {
    if path.as_os_str().is_empty() {
        return Err(IiError::InvalidOperation(
            "The tlsh workspace path cannot be empty".to_string(),
        ));
    }

    let absolute = path.is_absolute();
    let start = if absolute {
        Path::new("/")
    } else {
        Path::new(".")
    };
    let mut current = open_directory(start)?;
    let mut traversed = start.to_path_buf();

    for component in path.components() {
        let name = match component {
            Component::RootDir | Component::CurDir => continue,
            Component::ParentDir => OsStr::new(".."),
            Component::Normal(name) => name,
            Component::Prefix(_) => {
                return Err(IiError::InvalidPath(path.to_path_buf()));
            }
        };
        traversed.push(name);
        current = open_directory_at(&current, name, &traversed)?;
    }

    Ok(current)
}

fn open_directory(path: &Path) -> Result<File> {
    let name = path_to_cstring(path.as_os_str(), path)?;
    let fd = unsafe {
        libc::open(
            name.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    file_from_fd(fd).map_err(|error| contextual_io("open directory", path, error))
}

fn open_directory_at(parent: &File, name: &OsStr, path: &Path) -> Result<File> {
    let name = path_to_cstring(name, path)?;
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    match file_from_fd(fd) {
        Ok(file) => Ok(file),
        Err(_error) if entry_is_symlink(parent.as_raw_fd(), &name) => Err(IiError::security(
            "Symlinked workspace paths are not allowed",
            path.display().to_string(),
        )),
        Err(error) => Err(contextual_io("open directory", path, error)),
    }
}

fn open_or_create_directory(parent: &File, name: &OsStr, path: &Path) -> Result<File> {
    match open_directory_at(parent, name, path) {
        Ok(directory) => return Ok(directory),
        Err(IiError::IoError(error)) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    let c_name = path_to_cstring(name, path)?;
    let result = unsafe { libc::mkdirat(parent.as_raw_fd(), c_name.as_ptr(), 0o755) };
    if result != 0 {
        let error = std::io::Error::last_os_error();
        if error.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(contextual_io("create directory", path, error));
        }
    }
    open_directory_at(parent, name, path)
}

fn require_regular_file(parent: &File, name: &OsStr, path: &Path) -> Result<()> {
    match open_regular_file_optional(parent, name, path)? {
        Some(_) => Ok(()),
        None => Err(IiError::InvalidOperation(format!(
            "{} is not a tlsh workspace because {} is missing",
            path.parent().unwrap_or_else(|| Path::new(".")).display(),
            TLSH_MANIFEST_FILE
        ))),
    }
}

fn open_regular_file_optional(parent: &File, name: &OsStr, path: &Path) -> Result<Option<File>> {
    let name = path_to_cstring(name, path)?;
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        let error = std::io::Error::last_os_error();
        if error.kind() == std::io::ErrorKind::NotFound {
            return Ok(None);
        }
        if entry_is_symlink(parent.as_raw_fd(), &name) {
            return Err(IiError::security(
                "Symlinked completion paths are not allowed",
                path.display().to_string(),
            ));
        }
        return Err(contextual_io("open file", path, error));
    }

    let file = unsafe { File::from_raw_fd(fd) };
    let metadata = file.metadata().map_err(IiError::IoError)?;
    if !metadata.is_file() {
        return Err(IiError::InvalidOperation(format!(
            "{} must be a regular file",
            path.display()
        )));
    }
    Ok(Some(file))
}

fn write_completion_atomically(
    directory: &File,
    completion: &[u8],
    force: bool,
    destination: &Path,
) -> Result<()> {
    let temp_name = format!(".ii.tlps.tmp.{}", crate::infra::random::random_uuid_v4()?);
    let temp_os = OsStr::new(&temp_name);
    let temp = path_to_cstring(temp_os, destination)?;
    let target = path_to_cstring(OsStr::new(TLSH_COMPLETION_FILE), destination)?;

    let fd = unsafe {
        libc::openat(
            directory.as_raw_fd(),
            temp.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o644,
        )
    };
    let mut file = file_from_fd(fd)
        .map_err(|error| contextual_io("create temporary completion", destination, error))?;

    let write_result = (|| -> Result<()> {
        file.write_all(completion).map_err(IiError::IoError)?;
        file.flush().map_err(IiError::IoError)?;
        file.sync_all().map_err(IiError::IoError)?;
        drop(file);

        if force {
            let result = unsafe {
                libc::renameat(
                    directory.as_raw_fd(),
                    temp.as_ptr(),
                    directory.as_raw_fd(),
                    target.as_ptr(),
                )
            };
            if result != 0 {
                return Err(contextual_io(
                    "replace completion",
                    destination,
                    std::io::Error::last_os_error(),
                ));
            }
        } else {
            let result = unsafe {
                libc::linkat(
                    directory.as_raw_fd(),
                    temp.as_ptr(),
                    directory.as_raw_fd(),
                    target.as_ptr(),
                    0,
                )
            };
            if result != 0 {
                let error = std::io::Error::last_os_error();
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    return Err(IiError::InvalidOperation(format!(
                        "{} was created concurrently; retry after inspecting it",
                        destination.display()
                    )));
                }
                return Err(contextual_io("install completion", destination, error));
            }
            unlink_at(directory, &temp, destination)?;
        }

        directory.sync_all().map_err(IiError::IoError)
    })();

    if write_result.is_err() {
        let _ = unlink_at(directory, &temp, destination);
    }
    write_result
}

fn unlink_at(directory: &File, name: &CString, path: &Path) -> Result<()> {
    let result = unsafe { libc::unlinkat(directory.as_raw_fd(), name.as_ptr(), 0) };
    if result == 0 {
        return Ok(());
    }
    let error = std::io::Error::last_os_error();
    if error.kind() == std::io::ErrorKind::NotFound {
        return Ok(());
    }
    Err(contextual_io("remove temporary completion", path, error))
}

fn entry_is_symlink(parent: RawFd, name: &CString) -> bool {
    let mut stat = unsafe { std::mem::zeroed::<libc::stat>() };
    let result =
        unsafe { libc::fstatat(parent, name.as_ptr(), &mut stat, libc::AT_SYMLINK_NOFOLLOW) };
    result == 0 && stat.st_mode & libc::S_IFMT == libc::S_IFLNK
}

fn path_to_cstring(value: &OsStr, path: &Path) -> Result<CString> {
    CString::new(value.as_bytes()).map_err(|_| IiError::InvalidPath(path.to_path_buf()))
}

fn file_from_fd(fd: RawFd) -> std::io::Result<File> {
    if fd < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(unsafe { File::from_raw_fd(fd) })
    }
}

fn contextual_io(action: &str, path: &Path, error: std::io::Error) -> IiError {
    IiError::IoError(std::io::Error::new(
        error.kind(),
        format!("cannot {action} {}: {error}", path.display()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, MetadataExt};
    use tempfile::tempdir;

    const COMPLETION: &[u8] = b"const completion = {};\ndefault completion;\n";

    fn workspace() -> (tempfile::TempDir, PathBuf) {
        let temp = tempdir().expect("create temp directory");
        let workspace = temp.path().join("workspace");
        std::fs::create_dir(&workspace).expect("create workspace");
        std::fs::write(
            workspace.join(TLSH_MANIFEST_FILE),
            "const workspace = {};\ndefault workspace;\n",
        )
        .expect("write workspace manifest");
        (temp, workspace)
    }

    #[test]
    fn installs_completion_in_workspace() {
        let (_temp, workspace) = workspace();

        let installed = install_tlsh_completion(&workspace, COMPLETION, false).unwrap();

        assert!(installed.changed);
        assert_eq!(std::fs::read(installed.path).unwrap(), COMPLETION.to_vec());
    }

    #[test]
    fn identical_completion_succeeds_without_rewriting() {
        let (_temp, workspace) = workspace();
        let first = install_tlsh_completion(&workspace, COMPLETION, false).unwrap();
        let inode = std::fs::metadata(&first.path).unwrap().ino();

        let second = install_tlsh_completion(&workspace, COMPLETION, false).unwrap();

        assert!(!second.changed);
        assert_eq!(std::fs::metadata(second.path).unwrap().ino(), inode);
    }

    #[test]
    fn different_completion_requires_force() {
        let (_temp, workspace) = workspace();
        let first = install_tlsh_completion(&workspace, b"old\n", false).unwrap();
        let original_inode = std::fs::metadata(&first.path).unwrap().ino();

        let error = install_tlsh_completion(&workspace, COMPLETION, false).unwrap_err();
        assert!(matches!(error, IiError::InvalidOperation(_)));
        assert_eq!(std::fs::read(&first.path).unwrap(), b"old\n");

        let replaced = install_tlsh_completion(&workspace, COMPLETION, true).unwrap();
        assert!(replaced.changed);
        assert_eq!(std::fs::read(&replaced.path).unwrap(), COMPLETION);
        assert_ne!(
            std::fs::metadata(replaced.path).unwrap().ino(),
            original_inode
        );
    }

    #[test]
    fn rejects_missing_workspace_manifest() {
        let temp = tempdir().unwrap();

        let error = install_tlsh_completion(temp.path(), COMPLETION, false).unwrap_err();

        assert!(matches!(error, IiError::InvalidOperation(_)));
        assert!(!temp.path().join(COMPLETIONS_DIR).exists());
    }

    #[test]
    fn rejects_symlinked_workspace_component() {
        let (temp, workspace) = workspace();
        let link = temp.path().join("workspace-link");
        symlink(&workspace, &link).unwrap();

        let error = install_tlsh_completion(&link, COMPLETION, false).unwrap_err();

        assert!(matches!(error, IiError::SecurityError { .. }));
    }

    #[test]
    fn rejects_symlinked_intermediate_workspace_component() {
        let temp = tempdir().unwrap();
        let real_parent = temp.path().join("real-parent");
        let workspace = real_parent.join("workspace");
        std::fs::create_dir_all(&workspace).unwrap();
        std::fs::write(
            workspace.join(TLSH_MANIFEST_FILE),
            "const workspace = {};\n",
        )
        .unwrap();
        let link = temp.path().join("parent-link");
        symlink(&real_parent, &link).unwrap();

        let error =
            install_tlsh_completion(&link.join("workspace"), COMPLETION, false).unwrap_err();

        assert!(matches!(error, IiError::SecurityError { .. }));
    }

    #[test]
    fn rejects_symlinked_completions_directory() {
        let (temp, workspace) = workspace();
        let outside = temp.path().join("outside");
        std::fs::create_dir(&outside).unwrap();
        symlink(&outside, workspace.join(COMPLETIONS_DIR)).unwrap();

        let error = install_tlsh_completion(&workspace, COMPLETION, false).unwrap_err();

        assert!(matches!(error, IiError::SecurityError { .. }));
        assert!(!outside.join(TLSH_COMPLETION_FILE).exists());
    }

    #[test]
    fn rejects_non_directory_completions_entry() {
        let (_temp, workspace) = workspace();
        std::fs::write(workspace.join(COMPLETIONS_DIR), "not a directory\n").unwrap();

        assert!(install_tlsh_completion(&workspace, COMPLETION, false).is_err());
    }

    #[test]
    fn rejects_symlinked_completion_file() {
        let (temp, workspace) = workspace();
        let completions = workspace.join(COMPLETIONS_DIR);
        std::fs::create_dir(&completions).unwrap();
        let outside = temp.path().join("outside.tlps");
        std::fs::write(&outside, "outside\n").unwrap();
        symlink(&outside, completions.join(TLSH_COMPLETION_FILE)).unwrap();

        let error = install_tlsh_completion(&workspace, COMPLETION, true).unwrap_err();

        assert!(matches!(error, IiError::SecurityError { .. }));
        assert_eq!(std::fs::read_to_string(outside).unwrap(), "outside\n");
    }

    #[test]
    fn workspace_mode_rejects_other_shells() {
        assert!(validate_workspace_shell(CompletionShell::Tlsh).is_ok());
        assert!(validate_workspace_shell(CompletionShell::Bash).is_err());
        assert!(validate_workspace_shell(CompletionShell::Zsh).is_err());
        assert!(validate_workspace_shell(CompletionShell::Fish).is_err());
    }
}
