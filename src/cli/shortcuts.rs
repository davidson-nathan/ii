use std::ffi::{OsStr, OsString};

/// User-facing shortcut command selected by the argument expander.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShortcutCommand {
    Install,
    Ru, // refresh + update
}

impl ShortcutCommand {
    fn as_str(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Ru => "ru",
        }
    }
}

/// Expands shortcut invocations into regular clap subcommands.
///
/// This keeps shorthand syntax as a thin compatibility layer over the normal
/// command model. Command handlers receive explicit `install` or `update`
/// invocations and do not need to know how the user spelled them.
pub fn expand_args<I, T>(args: I) -> Vec<OsString>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let mut args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    let Some(index) = first_command_like_arg(&args) else {
        return args;
    };

    let Some(token) = args[index].to_str() else {
        return args;
    };

    if token.starts_with('-') || is_known_command(token) {
        return args;
    }

    let shortcut = classify_shortcut(token);
    args.insert(index, OsString::from(shortcut.as_str()));
    args
}

fn classify_shortcut(token: &str) -> ShortcutCommand {
    if is_empty_type_selector(token) {
        ShortcutCommand::Ru
    } else {
        ShortcutCommand::Install
    }
}

fn first_command_like_arg(args: &[OsString]) -> Option<usize> {
    let mut index = 1;
    while index < args.len() {
        let arg = args[index].to_string_lossy();
        if arg == "--" {
            return args.get(index + 1).map(|_| index + 1);
        }
        if arg.starts_with('-') {
            index += if global_option_takes_value(args[index].as_os_str()) {
                2
            } else {
                1
            };
            continue;
        }
        return Some(index);
    }
    None
}

fn global_option_takes_value(arg: &OsStr) -> bool {
    matches!(
        arg.to_str(),
        Some("-a")
            | Some("--animation")
            | Some("-p")
            | Some("--process")
            | Some("-n")
            | Some("--name")
            | Some("--debug-log")
            | Some("--cache-dir")
            | Some("--cache-threshold")
            | Some("--theme")
            | Some("--concurrent")
            | Some("--slot")
    )
}

fn is_known_command(token: &str) -> bool {
    matches!(
        token,
        "install"
            | "add"
            | "i"
            | "remove"
            | "rm"
            | "purge"
            | "run"
            | "update"
            | "up"
            | "refresh"
            | "sync"
            | "ri"
            | "ru"
            | "history"
            | "log"
            | "cleanup"
            | "clean"
            | "undo"
            | "redo"
            | "repo"
            | "cross"
            | "version"
            | "build"
            | "search"
            | "s"
            | "list"
            | "ls"
            | "tar"
            | "internal-worker"
            | "app-config"
            | "help"
    )
}

fn is_empty_type_selector(token: &str) -> bool {
    let value = token
        .strip_prefix(':')
        .or_else(|| token.strip_suffix(':'))
        .unwrap_or(token);

    if value == token {
        return false;
    }

    matches!(
        value,
        "sys" | "git" | "deb" | "rpm" | "tar" | "zst" | "app" | "fpk"
    )
}

#[cfg(test)]
mod tests {
    use super::expand_args;
    use std::ffi::OsString;

    fn expand(args: &[&str]) -> Vec<String> {
        expand_args(args.iter().map(OsString::from))
            .into_iter()
            .map(|arg| arg.to_string_lossy().to_string())
            .collect()
    }

    #[test]
    fn plain_package_expands_to_install() {
        assert_eq!(expand(&["ii", "ripgrep"]), vec!["ii", "install", "ripgrep"]);
    }

    #[test]
    fn typed_package_expands_to_install() {
        assert_eq!(
            expand(&["ii", "git:https://github.com/sharkdp/bat"]),
            vec!["ii", "install", "git:https://github.com/sharkdp/bat"]
        );
    }

    #[test]
    fn empty_type_selector_expands_to_ru() {
        assert_eq!(expand(&["ii", "deb:"]), vec!["ii", "ru", "deb:"]);
        assert_eq!(expand(&["ii", ":tar"]), vec!["ii", "ru", ":tar"]);
    }

    #[test]
    fn known_commands_are_left_unchanged() {
        assert_eq!(
            expand(&["ii", "update", "git:"]),
            vec!["ii", "update", "git:"]
        );
    }

    #[test]
    fn list_command_is_left_unchanged() {
        assert_eq!(expand(&["ii", "list"]), vec!["ii", "list"]);
        assert_eq!(expand(&["ii", "list", "git:"]), vec!["ii", "list", "git:"]);
        assert_eq!(
            expand(&["ii", "list", "--updates"]),
            vec!["ii", "list", "--updates"]
        );
    }

    #[test]
    fn leading_global_options_are_preserved() {
        assert_eq!(
            expand(&["ii", "--theme", "dark", "fd"]),
            vec!["ii", "--theme", "dark", "install", "fd"]
        );
    }

    #[test]
    fn app_prefix_expands_to_ru() {
        assert_eq!(expand(&["ii", "app:"]), vec!["ii", "ru", "app:"]);
    }

    #[test]
    fn fpk_prefix_expands_to_ru() {
        assert_eq!(expand(&["ii", "fpk:"]), vec!["ii", "ru", "fpk:"]);
    }

    #[test]
    fn sys_prefix_expands_to_ru() {
        assert_eq!(expand(&["ii", "sys:"]), vec!["ii", "ru", "sys:"]);
    }

    #[test]
    fn app_typed_package_expands_to_install() {
        assert_eq!(
            expand(&["ii", "app:https://example.com/App.AppImage"]),
            vec!["ii", "install", "app:https://example.com/App.AppImage"]
        );
    }

    #[test]
    fn fpk_typed_package_expands_to_install() {
        assert_eq!(
            expand(&["ii", "fpk:com.spotify.Client"]),
            vec!["ii", "install", "fpk:com.spotify.Client"]
        );
    }

    #[test]
    fn sys_typed_package_expands_to_install() {
        assert_eq!(
            expand(&["ii", "sys:htop"]),
            vec!["ii", "install", "sys:htop"]
        );
    }

    #[test]
    fn old_aliases_are_not_type_selectors() {
        // Old aliases should NOT be recognized as type selectors
        // They should be treated as package names and expand to "install"
        assert_eq!(expand(&["ii", "native:"]), vec!["ii", "install", "native:"]);
        assert_eq!(expand(&["ii", "appi:"]), vec!["ii", "install", "appi:"]);
        assert_eq!(
            expand(&["ii", "appimage:"]),
            vec!["ii", "install", "appimage:"]
        );
        assert_eq!(
            expand(&["ii", "flatpak:"]),
            vec!["ii", "install", "flatpak:"]
        );
        assert_eq!(expand(&["ii", "fp:"]), vec!["ii", "install", "fp:"]);
        assert_eq!(expand(&["ii", "system:"]), vec!["ii", "install", "system:"]);
        assert_eq!(expand(&["ii", "apt:"]), vec!["ii", "install", "apt:"]);
        assert_eq!(expand(&["ii", "dnf:"]), vec!["ii", "install", "dnf:"]);
        assert_eq!(expand(&["ii", "pacman:"]), vec!["ii", "install", "pacman:"]);
        assert_eq!(
            expand(&["ii", "tarball:"]),
            vec!["ii", "install", "tarball:"]
        );
    }

    #[test]
    fn only_canonical_prefixes_are_type_selectors() {
        // Only the canonical 3-letter prefixes should be type selectors
        // and expand to "ru" when used without a package name
        assert_eq!(expand(&["ii", "sys:"]), vec!["ii", "ru", "sys:"]);
        assert_eq!(expand(&["ii", "git:"]), vec!["ii", "ru", "git:"]);
        assert_eq!(expand(&["ii", "deb:"]), vec!["ii", "ru", "deb:"]);
        assert_eq!(expand(&["ii", "rpm:"]), vec!["ii", "ru", "rpm:"]);
        assert_eq!(expand(&["ii", "zst:"]), vec!["ii", "ru", "zst:"]);
        assert_eq!(expand(&["ii", "tar:"]), vec!["ii", "ru", "tar:"]);
        assert_eq!(expand(&["ii", "app:"]), vec!["ii", "ru", "app:"]);
        assert_eq!(expand(&["ii", "fpk:"]), vec!["ii", "ru", "fpk:"]);
    }
}
