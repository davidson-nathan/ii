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

fn normalize_packages(
    packages: &mut Vec<String>,
    install: bool,
    native_package: bool,
    manager: &mut impl FnMut() -> Result<&'static str>,
) -> Result<()> {
    if install && packages.is_empty() {
        return Err(IiError::ValidationError(
            "Install requires at least one package".into(),
        ));
    }
    let mut normalized = Vec::with_capacity(packages.len());
    let mut iter = packages.iter().peekable();
    while let Some(token) = iter.next() {
        // Also accept `install git: owner/repo` and its native equivalents.
        let mut token = token.clone();
        if install {
            if token == "url:"
                || matches!(
                    parse_source_selector(&token),
                    Some(SourceSelector::SourceOnly(_))
                )
            {
                if iter.peek().is_some_and(|next| {
                    parse_source_selector(next).is_none() && !next.starts_with('-')
                }) {
                    token.push_str(iter.next().expect("peeked package"));
                }
            }
        }
        let mut token = normalize_token(&token, native_package, manager)?;
        if install {
            if let Some((selector, path)) = token.split_once(':') {
                if matches!(selector, "github" | "gitlab") && !path.is_empty() {
                    token = release_url_for_selector(selector, path)?;
                }
            }
        }
        // An owner/repository shorthand selects GitHub for installs.
        if install {
            if let Some(path) = token.strip_prefix("git:") {
                let parts: Vec<_> = path.split('/').collect();
                if parts.len() == 2
                    && parts.iter().all(|part| {
                        !part.is_empty()
                            && part
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
                            && *part != "."
                            && *part != ".."
                    })
                {
                    token = format!("git:https://github.com/{path}");
                }
            }
        }
        if install && (token.ends_with(':') || token == "url:") {
            return Err(IiError::ValidationError(format!(
                "Install selector '{token}' requires a package"
            )));
        }
        normalized.push(token);
    }
    *packages = normalized;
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
        let mut update = parse(&["ii", "ru", "git:", "--check"]);
        normalize_with(&mut update, || panic!("unexpected manager detection")).unwrap();
        assert!(
            matches!(update, Some(Commands::Update { packages, refresh: true, check: true, .. }) if packages == ["git:"])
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
            normalize_packages(packages, true, true, &mut manager)?
        }
        Some(Commands::Remove { packages, .. } | Commands::Purge { packages, .. }) => {
            normalize_packages(packages, false, false, &mut manager)?;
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
        Some(Commands::Update { packages, .. }) => {
            normalize_packages(packages, false, false, &mut manager)?
        }
        Some(Commands::Refresh { type_filter } | Commands::List { type_filter, .. }) => {
            normalize_filter(type_filter, &mut manager)?
        }
        Some(Commands::Info { package, .. } | Commands::Run { package, .. }) => {
            *package = normalize_token(package, true, &mut manager)?;
        }
        _ => {}
    }
    Ok(())
}
