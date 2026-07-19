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

    // Special case: bare type prefix followed by a package name.
    //
    // `ii git: opencode` is shorthand for `ii install git:opencode`. The
    // expander must peek at the following positional (skipping global
    // options) to distinguish this from `ii git:` (which routes to `ru`).
    // If the following positional is a known subcommand, a global flag, or
    // `--`, fall through to the original `ru <type>:` expansion.
    if is_empty_type_selector(token) {
        if let Some((pkg_index, _)) = next_package_run(&args, index) {
            let first_pkg = args[pkg_index].to_string_lossy().into_owned();
            args[pkg_index] = OsString::from(format!("{token}{first_pkg}"));
            args.remove(index);
            args.insert(index, OsString::from(ShortcutCommand::Install.as_str()));
            return args;
        }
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

/// Scans positional arguments after `prefix_index` to find the run of
/// package-name tokens. Stops at the first known subcommand, global flag,
/// `--` separator, or end of input.
///
/// Returns `Some((start, end_inclusive))` if at least one package token
/// follows `prefix_index`. Returns `None` if no positional follows, or the
/// first following positional is a subcommand, flag, or `--`.
fn next_package_run(args: &[OsString], prefix_index: usize) -> Option<(usize, usize)> {
    let mut index = prefix_index + 1;
    let start = index;
    let mut found_any = false;
    while index < args.len() {
        let arg = args[index].to_string_lossy();
        if arg == "--" {
            return if found_any {
                Some((start, index - 1))
            } else {
                None
            };
        }
        if arg.starts_with('-') {
            if found_any {
                return Some((start, index - 1));
            }
            // Leading flag before any package: skip the flag and its value
            // if it takes one, then keep scanning.
            index += if global_option_takes_value(args[index].as_os_str()) {
                2
            } else {
                1
            };
            continue;
        }
        if is_known_command(&arg) {
            return if found_any {
                Some((start, index - 1))
            } else {
                None
            };
        }
        found_any = true;
        index += 1;
    }
    if found_any {
        Some((start, index - 1))
    } else {
        None
    }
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
            | Some("--output-style")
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
            | "config"
            | "completions"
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
    fn output_style_option_skips_value_like_theme() {
        // `--output-style compact` is a global option that takes a value.
        // The expander must skip both tokens so `install foo` is recognized
        // as the explicit subcommand (rather than treating `compact` as a
        // shortcut package name and injecting a second `install`).
        assert_eq!(
            expand(&["ii", "--output-style", "compact", "install", "foo"]),
            vec!["ii", "--output-style", "compact", "install", "foo"]
        );
        // The shorthand path must also still work when only a package name
        // follows the global option.
        assert_eq!(
            expand(&["ii", "--output-style", "compact", "foo"]),
            vec!["ii", "--output-style", "compact", "install", "foo"]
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

    // ---- Spaced form: bare type prefix followed by a package name ----

    #[test]
    fn spaced_git_prefix_joins_to_install() {
        assert_eq!(
            expand(&["ii", "git:", "opencode"]),
            vec!["ii", "install", "git:opencode"]
        );
    }

    #[test]
    fn spaced_deb_prefix_joins_to_install() {
        assert_eq!(
            expand(&["ii", "deb:", "curl"]),
            vec!["ii", "install", "deb:curl"]
        );
    }

    #[test]
    fn spaced_rpm_prefix_joins_to_install() {
        assert_eq!(
            expand(&["ii", "rpm:", "nginx"]),
            vec!["ii", "install", "rpm:nginx"]
        );
    }

    #[test]
    fn spaced_tar_prefix_joins_to_install() {
        assert_eq!(
            expand(&["ii", "tar:", "tool"]),
            vec!["ii", "install", "tar:tool"]
        );
    }

    #[test]
    fn spaced_zst_prefix_joins_to_install() {
        assert_eq!(
            expand(&["ii", "zst:", "tool"]),
            vec!["ii", "install", "zst:tool"]
        );
    }

    #[test]
    fn spaced_app_prefix_joins_to_install() {
        assert_eq!(
            expand(&["ii", "app:", "https://example.com/App.AppImage"]),
            vec!["ii", "install", "app:https://example.com/App.AppImage"]
        );
    }

    #[test]
    fn spaced_fpk_prefix_joins_to_install() {
        assert_eq!(
            expand(&["ii", "fpk:", "com.spotify.Client"]),
            vec!["ii", "install", "fpk:com.spotify.Client"]
        );
    }

    #[test]
    fn spaced_sys_prefix_joins_to_install() {
        assert_eq!(
            expand(&["ii", "sys:", "htop"]),
            vec!["ii", "install", "sys:htop"]
        );
    }

    #[test]
    fn spaced_right_prefix_tar_joins_to_install() {
        // ":tar pkg" must be treated as the "tar:" prefix followed by a name.
        assert_eq!(
            expand(&["ii", ":tar", "pkg"]),
            vec!["ii", "install", ":tarpkg"]
        );
    }

    #[test]
    fn spaced_multi_package_joins_only_first_token() {
        // The first following positional is joined with the prefix; the
        // remaining positionals stay as separate install arguments.
        assert_eq!(
            expand(&["ii", "git:", "opencode", "fd"]),
            vec!["ii", "install", "git:opencode", "fd"]
        );
    }

    #[test]
    fn spaced_deb_multi_package_joins_only_first_token() {
        assert_eq!(
            expand(&["ii", "deb:", "pkg1", "pkg2"]),
            vec!["ii", "install", "deb:pkg1", "pkg2"]
        );
    }

    #[test]
    fn spaced_prefix_with_trailing_global_flag() {
        // Global option after the package must be preserved.
        assert_eq!(
            expand(&["ii", "git:", "opencode", "--slot", "nightly"]),
            vec!["ii", "install", "git:opencode", "--slot", "nightly"]
        );
    }

    #[test]
    fn spaced_prefix_with_leading_global_flag() {
        // Global option before the bare prefix must be preserved.
        assert_eq!(
            expand(&["ii", "--theme", "dark", "git:", "opencode"]),
            vec!["ii", "--theme", "dark", "install", "git:opencode"]
        );
    }

    #[test]
    fn spaced_prefix_followed_by_subcommand_falls_back_to_ru() {
        // `ii git: list` is unusual but should not be coerced into install.
        // Falls back to `ru git: list` (clap will reject the extra positional).
        assert_eq!(
            expand(&["ii", "git:", "list"]),
            vec!["ii", "ru", "git:", "list"]
        );
    }

    #[test]
    fn spaced_prefix_followed_only_by_flag_falls_back_to_ru() {
        // `ii git: --slot nightly` should not be interpreted as
        // `install git:--slot nightly`.
        assert_eq!(
            expand(&["ii", "git:", "--slot", "nightly"]),
            vec!["ii", "ru", "git:", "--slot", "nightly"]
        );
    }

    #[test]
    fn spaced_prefix_followed_by_double_dash_falls_back_to_ru() {
        // `ii git: -- opencode` should fall back to `ru git:`.
        assert_eq!(
            expand(&["ii", "git:", "--", "opencode"]),
            vec!["ii", "ru", "git:", "--", "opencode"]
        );
    }
}
