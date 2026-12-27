use crate::core::source::{canonical_source_token, parse_source_selector, SourceSelector};
use std::ffi::{OsStr, OsString};

/// User-facing shortcut command selected by the argument normalizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShortcutCommand {
    Install,
    UpdateRefresh,
}

/// Expands shortcut invocations into canonical clap subcommands.
///
/// Bare packages become `install`. Known source prefixes with a package become
/// `install <type>:<package>`. Bare source prefixes become `update --refresh`.
/// No-argument input is left untouched for the help path.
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

    // Bare type prefix followed by a package name:
    // `ii git: opencode` becomes `ii install git:opencode`.
    if is_empty_type_selector(token) {
        if let Some((pkg_index, _)) = next_package_run(&args, index) {
            let first_pkg = args[pkg_index].to_string_lossy().into_owned();
            let joined = join_type_selector(token, &first_pkg);
            args[pkg_index] = OsString::from(joined);
            args.remove(index);
            args.insert(index, OsString::from("install"));
            return args;
        }
    }

    match classify_shortcut(token) {
        ShortcutCommand::Install => {
            let normalized = normalize_typed_package(token).unwrap_or_else(|| token.to_string());
            args[index] = OsString::from(normalized);
            args.insert(index, OsString::from("install"));
        }
        ShortcutCommand::UpdateRefresh => {
            let selector = normalize_empty_selector(token).unwrap_or_else(|| token.to_string());
            args[index] = OsString::from(selector);
            args.splice(
                index..index,
                [OsString::from("update"), OsString::from("--refresh")],
            );
        }
    }
    args
}

fn classify_shortcut(token: &str) -> ShortcutCommand {
    if is_empty_type_selector(token) {
        ShortcutCommand::UpdateRefresh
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
        Some("--database")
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
            | "history"
            | "log"
            | "cleanup"
            | "clean"
            | "undo"
            | "redo"
            | "repo"
            | "key"
            | "trust"
            | "build"
            | "search"
            | "s"
            | "list"
            | "ls"
            | "info"
            | "status"
            | "fix"
            | "lang"
            | "customize"
            | "config"
            | "demo"
            | "internal-worker"
            | "completions"
            | "db"
            | "self-info"
            | "self-register"
            | "self-rollback"
            | "self-uninstall"
            | "help"
    )
}

/// Canonical empty type selectors and additive long-form synonyms.
fn is_empty_type_selector(token: &str) -> bool {
    normalize_empty_selector(token).is_some()
}

fn normalize_empty_selector(token: &str) -> Option<String> {
    let (prefix, bare) = split_selector(token)?;
    if !bare {
        return None;
    }
    Some(format!("{prefix}:"))
}

fn normalize_typed_package(token: &str) -> Option<String> {
    let (prefix, bare) = split_selector(token)?;
    if bare {
        return None;
    }
    let rest = token
        .strip_prefix(&format!("{prefix}:"))
        .or_else(|| {
            // Long-form synonym: system:pkg, native:pkg, appimage:pkg, flatpak:pkg
            for synonym in synonym_forms(prefix) {
                if let Some(rest) = token.strip_prefix(&format!("{synonym}:")) {
                    return Some(rest);
                }
            }
            None
        })
        .unwrap_or("");
    if rest.is_empty() {
        return None;
    }
    Some(format!("{prefix}:{rest}"))
}

fn join_type_selector(token: &str, package: &str) -> String {
    if let Some((prefix, true)) = split_selector(token) {
        return format!("{prefix}:{package}");
    }
    // Preserve legacy right-colon form `:tar` + pkg as `:tarpkg` only when
    // the token is already a known empty selector with leading colon.
    if let Some(rest) = token.strip_prefix(':') {
        if canonical_prefix(rest).is_some() {
            return format!(":{rest}{package}");
        }
    }
    format!("{token}{package}")
}

/// Split a token into a canonical prefix and whether it is an empty selector.
fn split_selector(token: &str) -> Option<(&'static str, bool)> {
    if let Some(rest) = token.strip_suffix(':') {
        if let Some(prefix) = canonical_prefix(rest) {
            return Some((prefix, true));
        }
    }
    if let Some(rest) = token.strip_prefix(':') {
        if let Some(prefix) = canonical_prefix(rest) {
            // Leading-colon empty form (`:tar`) is an empty selector.
            return Some((prefix, true));
        }
    }
    if let Some((head, tail)) = token.split_once(':') {
        if let Some(prefix) = canonical_prefix(head) {
            return Some((prefix, tail.is_empty()));
        }
    }
    None
}

fn canonical_prefix(value: &str) -> Option<&'static str> {
    match parse_source_selector(&format!("{value}:"))? {
        SourceSelector::SourceOnly(source) => Some(canonical_source_token(source)),
        SourceSelector::Package { .. } => None,
    }
}

fn synonym_forms(prefix: &str) -> &'static [&'static str] {
    match prefix {
        "sys" => &["system", "native"],
        "app" => &["appimage"],
        "fpk" => &["flatpak"],
        "tar" => &["tarball"],
        _ => &[],
    }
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
    fn empty_type_selector_expands_to_update_refresh() {
        assert_eq!(
            expand(&["ii", "deb:"]),
            vec!["ii", "update", "--refresh", "deb:"]
        );
        assert_eq!(
            expand(&["ii", ":tar"]),
            vec!["ii", "update", "--refresh", "tar:"]
        );
    }

    #[test]
    fn known_commands_are_left_unchanged() {
        assert_eq!(
            expand(&["ii", "--database", "standard", "db", "list"]),
            vec!["ii", "--database", "standard", "db", "list"]
        );
        assert_eq!(
            expand(&["ii", "update", "git:"]),
            vec!["ii", "update", "git:"]
        );
        assert_eq!(expand(&["ii", "key", "list"]), vec!["ii", "key", "list"]);
        assert_eq!(
            expand(&["ii", "key", "remove", "example"]),
            vec!["ii", "key", "remove", "example"]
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
    fn fix_command_is_left_unchanged() {
        assert_eq!(expand(&["ii", "fix", "locks"]), vec!["ii", "fix", "locks"]);
        assert_eq!(
            expand(&["ii", "--dry-run", "fix", "locks"]),
            vec!["ii", "--dry-run", "fix", "locks"]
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
        assert_eq!(
            expand(&["ii", "--output-style", "compact", "install", "foo"]),
            vec!["ii", "--output-style", "compact", "install", "foo"]
        );
        assert_eq!(
            expand(&["ii", "--output-style", "compact", "foo"]),
            vec!["ii", "--output-style", "compact", "install", "foo"]
        );
    }

    #[test]
    fn app_prefix_expands_to_update_refresh() {
        assert_eq!(
            expand(&["ii", "app:"]),
            vec!["ii", "update", "--refresh", "app:"]
        );
    }

    #[test]
    fn fpk_prefix_expands_to_update_refresh() {
        assert_eq!(
            expand(&["ii", "fpk:"]),
            vec!["ii", "update", "--refresh", "fpk:"]
        );
    }

    #[test]
    fn sys_prefix_expands_to_update_refresh() {
        assert_eq!(
            expand(&["ii", "sys:"]),
            vec!["ii", "update", "--refresh", "sys:"]
        );
    }

    #[test]
    fn long_form_synonyms_normalize_to_canonical_prefix() {
        assert_eq!(
            expand(&["ii", "system:htop"]),
            vec!["ii", "install", "sys:htop"]
        );
        assert_eq!(
            expand(&["ii", "native:htop"]),
            vec!["ii", "install", "sys:htop"]
        );
        assert_eq!(
            expand(&["ii", "appimage:https://example.com/App.AppImage"]),
            vec!["ii", "install", "app:https://example.com/App.AppImage"]
        );
        assert_eq!(
            expand(&["ii", "flatpak:com.spotify.Client"]),
            vec!["ii", "install", "fpk:com.spotify.Client"]
        );
    }

    #[test]
    fn ordinary_package_names_are_not_reinterpreted() {
        // Tokens that merely resemble old selectors without a trailing colon
        // remain package names. PM-specific aliases (apt:) are not selectors.
        assert_eq!(expand(&["ii", "system"]), vec!["ii", "install", "system"]);
        assert_eq!(expand(&["ii", "flatpak"]), vec!["ii", "install", "flatpak"]);
        assert_eq!(expand(&["ii", "apt:"]), vec!["ii", "install", "apt:"]);
        // Documented synonym empty selectors normalize to the canonical form.
        assert_eq!(
            expand(&["ii", "tarball:"]),
            vec!["ii", "update", "--refresh", "tar:"]
        );
    }

    #[test]
    fn only_canonical_prefixes_are_type_selectors() {
        assert_eq!(
            expand(&["ii", "sys:"]),
            vec!["ii", "update", "--refresh", "sys:"]
        );
        assert_eq!(
            expand(&["ii", "git:"]),
            vec!["ii", "update", "--refresh", "git:"]
        );
        assert_eq!(
            expand(&["ii", "deb:"]),
            vec!["ii", "update", "--refresh", "deb:"]
        );
        assert_eq!(
            expand(&["ii", "rpm:"]),
            vec!["ii", "update", "--refresh", "rpm:"]
        );
        assert_eq!(
            expand(&["ii", "zst:"]),
            vec!["ii", "update", "--refresh", "zst:"]
        );
        assert_eq!(
            expand(&["ii", "tar:"]),
            vec!["ii", "update", "--refresh", "tar:"]
        );
        assert_eq!(
            expand(&["ii", "app:"]),
            vec!["ii", "update", "--refresh", "app:"]
        );
        assert_eq!(
            expand(&["ii", "fpk:"]),
            vec!["ii", "update", "--refresh", "fpk:"]
        );
    }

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
    fn spaced_multi_package_joins_only_first_token() {
        assert_eq!(
            expand(&["ii", "git:", "opencode", "fd"]),
            vec!["ii", "install", "git:opencode", "fd"]
        );
    }

    #[test]
    fn spaced_prefix_with_trailing_global_flag() {
        assert_eq!(
            expand(&["ii", "git:", "opencode", "--slot", "nightly"]),
            vec!["ii", "install", "git:opencode", "--slot", "nightly"]
        );
    }

    #[test]
    fn spaced_prefix_with_leading_global_flag() {
        assert_eq!(
            expand(&["ii", "--theme", "dark", "git:", "opencode"]),
            vec!["ii", "--theme", "dark", "install", "git:opencode"]
        );
    }

    #[test]
    fn spaced_prefix_followed_by_subcommand_falls_back_to_update_refresh() {
        assert_eq!(
            expand(&["ii", "git:", "list"]),
            vec!["ii", "update", "--refresh", "git:", "list"]
        );
    }

    #[test]
    fn spaced_prefix_followed_only_by_flag_falls_back_to_update_refresh() {
        assert_eq!(
            expand(&["ii", "git:", "--slot", "nightly"]),
            vec!["ii", "update", "--refresh", "git:", "--slot", "nightly"]
        );
    }

    #[test]
    fn no_argument_input_is_untouched() {
        assert_eq!(expand(&["ii"]), vec!["ii"]);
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
}
