//! Normalize source selectors before command validation or workflow startup.

use crate::backends::native::detect::Distro;
use crate::cli::Commands;
use crate::core::errors::{IiError, Result};
use crate::core::source::{
    canonical_source_token, parse_source_selector, selector_native_manager, CanonicalSource,
    SourceSelector,
};

fn normalize_token(
    token: &str,
    native_package: bool,
    manager: &mut impl FnMut() -> Result<&'static str>,
) -> Result<String> {
    if let Some(expected) = selector_native_manager(token) {
        let actual = manager()?;
        if expected != actual {
            return Err(IiError::ValidationError(format!(
                "Selector '{expected}:' requires {expected}, but the native package manager is {actual}"
            )));
        }
    }
    match parse_source_selector(token) {
        Some(SourceSelector::SourceOnly(source)) => {
            Ok(format!("{}:", canonical_source_token(source)))
        }
        Some(SourceSelector::Package {
            source: CanonicalSource::Native,
            name,
        }) if native_package => Ok(name),
        Some(SourceSelector::Package { source, name }) => {
            Ok(format!("{}:{name}", canonical_source_token(source)))
        }
        None => Ok(token.to_string()),
    }
}

fn normalize_filter(
    filter: &mut Option<String>,
    manager: &mut impl FnMut() -> Result<&'static str>,
) -> Result<()> {
    if let Some(value) = filter {
        let candidate = if value.contains(':') {
            value.clone()
        } else {
            format!("{value}:")
        };
        if candidate == "all:" {
            *value = candidate;
            return Ok(());
        }
        *value = normalize_token(&candidate, false, manager)?;
    }
    Ok(())
}

fn release_url_for_selector(selector: &str, path: &str) -> Result<String> {
    let host = if selector == "github" {
        "github.com"
    } else {
        "gitlab.com"
    };
    if path.contains("://") {
        let parsed = url::Url::parse(path).map_err(|_| {
            IiError::ValidationError(format!("Invalid {selector} repository URL '{path}'"))
        })?;
        let actual = parsed.host_str().unwrap_or_default();
        let is_github = actual == "github.com" || actual.ends_with(".github.com");
        let matches_host = if selector == "github" {
            is_github
        } else {
            !is_github
                && (actual == host
                    || actual.ends_with(&format!(".{host}"))
                    || actual.starts_with("gitlab."))
        };
        if parsed.scheme() != "https" || !matches_host {
            return Err(IiError::ValidationError(format!(
                "Selector '{selector}:' requires a {selector} HTTPS repository URL"
            )));
        }
        return Ok(format!("git:{path}"));
    }
    let parts: Vec<_> = path.split('/').collect();
    if parts.len() < 2
        || (selector == "github" && parts.len() != 2)
        || !parts.iter().all(|part| {
            !part.is_empty()
                && *part != "."
                && *part != ".."
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
        })
    {
        return Err(IiError::ValidationError(format!(
            "Selector '{selector}:' requires a repository path or HTTPS URL"
        )));
    }
    Ok(format!("git:https://{host}/{path}"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PackageCommand {
    Install,
    Remove,
    Update,
}

fn normalize_packages(
    packages: &mut Vec<String>,
    command: PackageCommand,
    manager: &mut impl FnMut() -> Result<&'static str>,
) -> Result<()> {
    if command == PackageCommand::Install && packages.is_empty() {
        return Err(IiError::ValidationError(
            "Install requires at least one package".into(),
        ));
    }
    let mut normalized = Vec::new();
    let mut active: Option<String> = None;
    let mut awaiting_package = false;
    let mut implicit_whole = false;
    let mut has_whole = false;
    let mut has_package = false;
    let mut seen = std::collections::HashSet::new();

    // Flush an empty group as a whole-source selector only for update/check.
    let flush = |active: &Option<String>,
                 awaiting: bool,
                 normalized: &mut Vec<String>,
                 seen: &mut std::collections::HashSet<String>,
                 implicit_whole: &mut bool,
                 has_whole: &mut bool|
     -> Result<()> {
        if awaiting {
            let source = active.as_ref().expect("active selector");
            if command != PackageCommand::Update {
                let item = if command == PackageCommand::Install
                    && matches!(source.as_str(), "git:" | "github:" | "gitlab:" | "url:")
                {
                    "repository"
                } else {
                    "package"
                };
                return Err(IiError::ValidationError(format!(
                    "{source} requires at least one {item}."
                )));
            }
            *implicit_whole = true;
            *has_whole = true;
            if seen.insert(source.clone()) {
                normalized.push(source.clone());
            }
        }
        Ok(())
    };

    for raw in packages.iter() {
        let source_only = matches!(
            parse_source_selector(raw),
            Some(SourceSelector::SourceOnly(_))
        ) || raw == "url:";
        let wildcard = raw
            .strip_suffix('*')
            .filter(|prefix| prefix.ends_with(':'))
            .filter(|prefix| {
                matches!(
                    parse_source_selector(prefix),
                    Some(SourceSelector::SourceOnly(_))
                )
            });
        if source_only || wildcard.is_some() {
            flush(
                &active,
                awaiting_package,
                &mut normalized,
                &mut seen,
                &mut implicit_whole,
                &mut has_whole,
            )?;
            awaiting_package = false;
            if let Some(prefix) = wildcard {
                if command != PackageCommand::Update {
                    return Err(IiError::ValidationError(format!(
                        "{prefix} requires at least one package."
                    )));
                }
                let source = normalize_token(prefix, false, manager)?;
                has_whole = true;
                let wildcard = format!("{source}*");
                if seen.insert(wildcard.clone()) {
                    normalized.push(wildcard);
                }
                active = None;
            } else {
                active = Some(normalize_token(raw, false, manager)?);
                awaiting_package = true;
            }
            continue;
        }

        let explicit = parse_source_selector(raw).is_some() || raw.starts_with("url:");
        let is_url = raw.starts_with("https://") || raw.starts_with("http://");
        if !explicit && !is_url && raw.contains(':') {
            return Err(IiError::ValidationError(format!(
                "Unknown source selector in '{raw}'"
            )));
        }
        let token = if explicit {
            // A qualified package is independent of any preceding group.
            flush(
                &active,
                awaiting_package,
                &mut normalized,
                &mut seen,
                &mut implicit_whole,
                &mut has_whole,
            )?;
            active = None;
            awaiting_package = false;
            raw.clone()
        } else if let Some(source) = &active {
            awaiting_package = false;
            format!("{source}{raw}")
        } else {
            raw.clone()
        };
        let mut token = normalize_token(&token, command == PackageCommand::Install, manager)?;
        if command == PackageCommand::Install {
            if let Some((selector, path)) = token.split_once(':') {
                if matches!(selector, "github" | "gitlab") {
                    token = release_url_for_selector(selector, path)?;
                }
            }
            if let Some(path) = token.strip_prefix("git:") {
                let parts: Vec<_> = path.split('/').collect();
                if parts.len() == 2
                    && parts.iter().all(|part| {
                        !part.is_empty()
                            && *part != "."
                            && *part != ".."
                            && part
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
                    })
                {
                    token = format!("git:https://github.com/{path}");
                }
            }
        }
        has_package = true;
        if seen.insert(token.clone()) {
            normalized.push(token);
        }
    }
    flush(
        &active,
        awaiting_package,
        &mut normalized,
        &mut seen,
        &mut implicit_whole,
        &mut has_whole,
    )?;
    if implicit_whole && has_package {
        return Err(IiError::ValidationError(
            "Whole-source selectors mixed with packages require an explicit source:* selector"
                .into(),
        ));
    }
    if has_whole && command != PackageCommand::Update {
        return Err(IiError::ValidationError(
            "Whole-source operations are not supported for this command".into(),
        ));
    }
    *packages = normalized;
    Ok(())
}

/// Validate manager-specific selectors and normalize aliases before any work.
pub fn normalize_command(command: &mut Option<Commands>) -> Result<()> {
    normalize_with(command, || Ok(Distro::detect()?.package_manager().name()))
}

fn normalize_with(
    command: &mut Option<Commands>,
    mut manager: impl FnMut() -> Result<&'static str>,
) -> Result<()> {
    match command {
        Some(Commands::Install { packages, .. }) => {
            normalize_packages(packages, PackageCommand::Install, &mut manager)?
        }
        Some(Commands::Remove { packages, .. } | Commands::Purge { packages, .. }) => {
            normalize_packages(packages, PackageCommand::Remove, &mut manager)?;
            if let Some(selector) = packages.iter().find(|p| {
                matches!(
                    parse_source_selector(p),
                    Some(SourceSelector::SourceOnly(_))
                )
            }) {
                return Err(IiError::ValidationError(format!(
                    "Removal selector '{selector}' requires a package"
                )));
            }
        }
        Some(Commands::Update { packages, all, .. } | Commands::Outdated { packages, all, .. }) => {
            if *all && packages.iter().any(|package| package != "all:") {
                return Err(IiError::ValidationError(
                    "--all cannot be combined with other targets".into(),
                ));
            }
            if packages.iter().any(|package| package == "all:") {
                if packages.len() != 1 {
                    return Err(IiError::ValidationError(
                        "The all: selector cannot be combined with other targets".into(),
                    ));
                }
                packages.clear();
                *all = true;
            }
            normalize_packages(packages, PackageCommand::Update, &mut manager)?
        }
        Some(Commands::Refresh {
            type_filter,
            additional,
            all,
        }) => {
            if *all
                && (type_filter
                    .as_deref()
                    .is_some_and(|v| v != "all" && v != "all:")
                    || !additional.is_empty())
            {
                return Err(IiError::ValidationError(
                    "--all cannot be combined with another source selector".into(),
                ));
            }
            if *all {
                *type_filter = Some("all:".into());
            }
            normalize_filter(type_filter, &mut manager)?;
            let mut seen = std::collections::HashSet::new();
            if let Some(first) = type_filter.as_ref() {
                seen.insert(first.clone());
            }
            let mut normalized = Vec::new();
            for value in additional.iter() {
                let mut filter = Some(value.clone());
                normalize_filter(&mut filter, &mut manager)?;
                let filter = filter.expect("source filter");
                if filter == "all:" || type_filter.as_deref() == Some("all:") {
                    return Err(IiError::ValidationError(
                        "all: cannot be combined with other sources".into(),
                    ));
                }
                if seen.insert(filter.clone()) {
                    normalized.push(filter);
                }
            }
            *additional = normalized;
        }
        Some(Commands::List {
            type_filter, all, ..
        }) => {
            if *all {
                if type_filter
                    .as_deref()
                    .is_some_and(|value| value != "all" && value != "all:")
                {
                    return Err(IiError::ValidationError(
                        "--all cannot be combined with another source selector".into(),
                    ));
                }
                *type_filter = Some("all:".into());
            }
            normalize_filter(type_filter, &mut manager)?
        }
        Some(Commands::Info { package, .. } | Commands::Run { package, .. }) => {
            *package = normalize_token(package, true, &mut manager)?;
        }
        Some(Commands::Search { package, .. }) if !package.starts_with("all:") => {
            *package = normalize_token(package, false, &mut manager)?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::shortcuts::expand_args;
    use clap::Parser;

    fn parse(args: &[&str]) -> Option<Commands> {
        crate::cli::Cli::parse_from(expand_args(args.iter().copied())).command
    }

    #[test]
    fn native_selectors_are_checked_and_normalized() {
        for (selector, manager) in [
            ("apt", "apt"),
            ("dnf", "dnf"),
            ("pac", "pacman"),
            ("pacman", "pacman"),
            ("zypper", "zypper"),
            ("apk", "apk"),
        ] {
            for args in [
                vec!["ii".to_string(), format!("{selector}:curl")],
                vec!["ii".to_string(), format!("{selector}:"), "curl".into()],
                vec![
                    "ii".to_string(),
                    "install".into(),
                    format!("{selector}:curl"),
                ],
            ] {
                let mut command = crate::cli::Cli::parse_from(expand_args(args)).command;
                assert!(normalize_with(&mut command, || Ok(manager)).is_ok());
                match command.unwrap() {
                    Commands::Install { packages, .. } => assert_eq!(packages, ["curl"]),
                    other => panic!("unexpected {other:?}"),
                }
            }
            let mut command = parse(&["ii", &format!("{selector}:")]);
            assert!(normalize_with(&mut command, || Ok(manager)).is_ok());
            assert!(
                matches!(command, Some(Commands::Update { packages, refresh: true, .. }) if packages == ["sys:"])
            );
            let mut mismatch = parse(&["ii", "update", &format!("{selector}:")]);
            assert!(normalize_with(&mut mismatch, || Ok(if manager == "apt" {
                "dnf"
            } else {
                "apt"
            }))
            .is_err());
        }
    }

    #[test]
    fn shortcuts_and_aliases_use_the_same_commands() {
        let mut install = parse(&["ii", "ri", "flatpak:com.example.App"]);
        normalize_with(&mut install, || panic!("unexpected manager detection")).unwrap();
        assert!(
            matches!(install, Some(Commands::Install { packages, refresh: true, .. }) if packages == ["fpk:com.example.App"])
        );
        let mut update = parse(&["ii", "outdated", "git:", "--refresh"]);
        normalize_with(&mut update, || panic!("unexpected manager detection")).unwrap();
        assert!(
            matches!(update, Some(Commands::Outdated { packages, refresh: true, .. }) if packages == ["git:"])
        );
        let mut list = parse(&["ii", "ls", "pac"]);
        normalize_with(&mut list, || Ok("pacman")).unwrap();
        assert!(
            matches!(list, Some(Commands::List { type_filter: Some(filter), .. }) if filter == "sys:")
        );
        let mut url = parse(&["ii", "install", "url:", "https://example.com/file"]);
        normalize_with(&mut url, || panic!("unexpected manager detection")).unwrap();
        assert!(
            matches!(url, Some(Commands::Install { packages, .. }) if packages == ["url:https://example.com/file"])
        );
        let mut empty = parse(&["ii", "install", "git:"]);
        assert!(normalize_with(&mut empty, || Ok("apt")).is_err());
        let mut remove = parse(&["ii", "remove", "apt:curl"]);
        normalize_with(&mut remove, || Ok("apt")).unwrap();
        assert!(
            matches!(remove, Some(Commands::Remove { packages, .. }) if packages == ["sys:curl"])
        );
        let mut no_install = parse(&["ii", "ri"]);
        assert!(normalize_with(&mut no_install, || Ok("apt")).is_err());
        let mut git = parse(&["ii", "git:", "owner/repo"]);
        normalize_with(&mut git, || Ok("apt")).unwrap();
        assert!(
            matches!(git, Some(Commands::Install { packages, .. }) if packages == ["git:https://github.com/owner/repo"])
        );
    }

    #[test]
    fn all_selector_and_source_only_arguments_are_normalized() {
        for command in ["update", "outdated"] {
            let mut all = parse(&["ii", command, "all:"]);
            normalize_with(&mut all, || panic!("unexpected manager detection")).unwrap();
            assert!(matches!(all,
                Some(Commands::Update { packages, all: true, .. } |
                     Commands::Outdated { packages, all: true, .. }) if packages.is_empty()
            ));
            let mut mixed = parse(&["ii", command, "all:", "example"]);
            assert!(normalize_with(&mut mixed, || Ok("apt")).is_err());
            let mut bare = parse(&["ii", command, "git"]);
            normalize_with(&mut bare, || panic!("unexpected manager detection")).unwrap();
            assert!(matches!(bare,
                Some(Commands::Update { packages, all: false, .. } |
                     Commands::Outdated { packages, all: false, .. }) if packages == ["git"]
            ));
        }
        for command in ["list", "refresh"] {
            for selector in ["git", "git:", "all", "all:"] {
                let mut parsed = parse(&["ii", command, selector]);
                normalize_with(&mut parsed, || panic!("unexpected manager detection")).unwrap();
                let expected = format!("{}:", selector.trim_end_matches(':'));
                assert!(matches!(parsed,
                    Some(Commands::List { type_filter: Some(ref filter), .. } |
                         Commands::Refresh { type_filter: Some(ref filter), .. }) if filter == &expected
                ));
            }
        }
    }

    #[test]
    fn all_flags_resolve_to_the_same_scope_as_selectors() {
        for command in ["update", "outdated"] {
            let mut flag = parse(&["ii", command, "--all"]);
            normalize_with(&mut flag, || Ok("apt")).unwrap();
            assert!(matches!(flag,
                Some(Commands::Update { packages, all: true, .. } |
                     Commands::Outdated { packages, all: true, .. }) if packages.is_empty()
            ));
            let mut conflict = parse(&["ii", command, "--all", "example"]);
            assert!(normalize_with(&mut conflict, || Ok("apt")).is_err());
        }
        for command in ["list", "refresh"] {
            let mut flag = parse(&["ii", command, "--all"]);
            normalize_with(&mut flag, || Ok("apt")).unwrap();
            assert!(matches!(flag,
                Some(Commands::List { type_filter: Some(ref filter), .. } |
                     Commands::Refresh { type_filter: Some(ref filter), .. }) if filter == "all:"
            ));
            let mut conflict = parse(&["ii", command, "sys", "--all"]);
            assert!(normalize_with(&mut conflict, || Ok("apt")).is_err());
        }
    }

    #[test]
    fn grouped_and_qualified_targets_are_normalized() {
        for (args, expected) in [
            (
                vec![
                    "ii",
                    "update",
                    "git:",
                    "a",
                    "b",
                    "deb:",
                    "firefox",
                    "chromium",
                    "--refresh",
                ],
                vec!["git:a", "git:b", "deb:firefox", "deb:chromium"],
            ),
            (
                vec!["ii", "outdated", "git:", "a", "a", "git:b"],
                vec!["git:a", "git:b"],
            ),
            (
                vec!["ii", "remove", "tar:", "code@nightly", "code@stable"],
                vec!["tar:code@nightly", "tar:code@stable"],
            ),
            (
                vec!["ii", "update", "apt:", "curl", "jq"],
                vec!["sys:curl", "sys:jq"],
            ),
            (
                vec!["ii", "update", "git:*", "deb:", "firefox"],
                vec!["git:*", "deb:firefox"],
            ),
            (
                vec!["ii", "update", "git:", "deb:", "tar:"],
                vec!["git:", "deb:", "tar:"],
            ),
            (
                vec![
                    "ii",
                    "install",
                    "git:",
                    "sharkdp/bat",
                    "sharkdp/fd",
                    "sys:",
                    "curl",
                    "jq",
                ],
                vec![
                    "git:https://github.com/sharkdp/bat",
                    "git:https://github.com/sharkdp/fd",
                    "curl",
                    "jq",
                ],
            ),
            (
                vec!["ii", "install", "github:", "owner/app", "owner/tool"],
                vec![
                    "git:https://github.com/owner/app",
                    "git:https://github.com/owner/tool",
                ],
            ),
            (
                vec!["ii", "install", "url:", "https://example.com/a,b.tar.gz"],
                vec!["url:https://example.com/a,b.tar.gz"],
            ),
        ] {
            let mut command = parse(&args);
            normalize_with(&mut command, || Ok("apt")).unwrap();
            let packages = match command.unwrap() {
                Commands::Update { packages, .. }
                | Commands::Outdated { packages, .. }
                | Commands::Remove { packages, .. }
                | Commands::Install { packages, .. } => packages,
                other => panic!("unexpected {other:?}"),
            };
            assert_eq!(packages, expected, "{args:?}");
        }
    }

    #[test]
    fn grouped_selectors_reject_unsafe_or_invalid_inputs() {
        for args in [
            vec!["ii", "update", "all:", "git:", "app"],
            vec!["ii", "update", "git:", "deb:", "firefox"],
            vec!["ii", "update", "git:a", "deb:"],
            vec!["ii", "install", "git:"],
            vec!["ii", "remove", "git:"],
            vec!["ii", "purge", "git:*"],
            vec!["ii", "update", "unknown:foo"],
            vec!["ii", "update", "apt:", "curl"],
        ] {
            let mut command = parse(&args);
            assert!(
                normalize_with(&mut command, || Ok("dnf")).is_err(),
                "{args:?}"
            );
        }
    }

    #[test]
    fn refresh_accepts_multiple_sources() {
        let mut command = parse(&["ii", "refresh", "deb:", "rpm", "tar:", "deb:"]);
        normalize_with(&mut command, || Ok("apt")).unwrap();
        assert!(matches!(command, Some(Commands::Refresh {
            type_filter: Some(ref first), ref additional, ..
        }) if first == "deb:" && additional == &["rpm:", "tar:"]));
        let mut conflict = parse(&["ii", "refresh", "all:", "deb:"]);
        assert!(normalize_with(&mut conflict, || Ok("apt")).is_err());
    }

    #[test]
    fn hosted_git_selectors_resolve_and_reject_other_hosts() {
        for (input, expected) in [
            ("github:owner/repo", "git:https://github.com/owner/repo"),
            (
                "gitlab:group/sub/repo",
                "git:https://gitlab.com/group/sub/repo",
            ),
            ("git:owner/repo", "git:https://github.com/owner/repo"),
            (
                "gitlab:https://gitlab.example.com/group/repo",
                "git:https://gitlab.example.com/group/repo",
            ),
        ] {
            let mut command = parse(&["ii", input]);
            normalize_with(&mut command, || panic!("unexpected manager detection")).unwrap();
            assert!(
                matches!(command, Some(Commands::Install { packages, .. }) if packages == [expected])
            );
        }
        for input in [
            "github:https://gitlab.com/group/repo",
            "gitlab:https://github.com/owner/repo",
            "github:owner",
            "gitlab:../repo",
        ] {
            let mut command = parse(&["ii", input]);
            assert!(
                normalize_with(&mut command, || panic!("unexpected manager detection")).is_err()
            );
        }
    }
}
