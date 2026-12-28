//! Read-only installation scope and build feature information.
use crate::core::errors::{IiError, Result};
use serde::Serialize;
use std::io::Write;

fn write_output(text: &str) -> Result<()> {
    match std::io::stdout().lock().write_all(text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(IiError::IoError(error)),
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Support {
    Supported,
    RootRequired,
    Unavailable,
}

impl Support {
    fn available(self) -> bool {
        !matches!(self, Self::Unavailable)
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Scope {
    User,
    System,
}

impl Scope {
    fn allows(self, feature: &ScopeFeature) -> bool {
        match self {
            Self::User => feature.user.available(),
            Self::System => feature.system.available(),
        }
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Availability {
    Available,
    NeedsSudo,
    NeedsSystemScope,
    Unavailable,
}

impl Availability {
    fn label(self) -> &'static str {
        match self {
            Self::Available => "Available",
            Self::NeedsSudo => "Unavailable (sudo)",
            Self::NeedsSystemScope => "Unavailable (system)",
            Self::Unavailable => "Unavailable",
        }
    }
}

#[derive(Serialize)]
struct SessionFeature {
    #[serde(flatten)]
    feature: ScopeFeature,
    availability: Availability,
}

fn availability(feature: &ScopeFeature, scope: Scope, root: bool) -> Availability {
    if scope.allows(feature) && (matches!(scope, Scope::User) || root) {
        Availability::Available
    } else if feature.system.available() && !root {
        Availability::NeedsSudo
    } else if feature.system.available() {
        Availability::NeedsSystemScope
    } else {
        Availability::Unavailable
    }
}

#[derive(Serialize)]
struct ScopeFeature {
    name: &'static str,
    user: Support,
    system: Support,
}

fn scopes() -> Vec<ScopeFeature> {
    use Support::{RootRequired as Root, Supported as Yes, Unavailable as No};
    [
        ("Native packages", No, Root),
        ("DEB / RPM / ZST", No, Root),
        ("Flatpak", Yes, Root),
        ("Git releases", Yes, Root),
        ("Direct URLs", Yes, Root),
        ("AppImage", Yes, Root),
        ("Tarballs", Yes, Root),
        ("Language runtimes", Yes, Root),
        ("C / C++ toolchains", No, Root),
    ]
    .into_iter()
    .map(|(name, user, system)| ScopeFeature { name, user, system })
    .collect()
}

#[derive(Serialize)]
struct BuildFeature {
    name: &'static str,
    enabled: bool,
}

fn build_features() -> Vec<BuildFeature> {
    [
        ("cli", cfg!(feature = "cli")),
        ("alpm", cfg!(feature = "alpm")),
        ("dpkg", cfg!(feature = "dpkg")),
        ("rpm", cfg!(feature = "rpm")),
        ("flatpak", cfg!(feature = "flatpak")),
        ("output-capture", cfg!(feature = "output-capture")),
    ]
    .into_iter()
    .filter(|(_, enabled)| *enabled)
    .map(|(name, enabled)| BuildFeature { name, enabled })
    .collect()
}

/// Show supported scopes and the features compiled into this executable.
pub fn show(json: bool, user: bool, system: bool) -> Result<()> {
    let root = crate::security::Security::is_root();
    let via_sudo = root
        && std::env::var("SUDO_UID")
            .ok()
            .and_then(|uid| uid.parse::<u32>().ok())
            .is_some_and(|uid| uid != 0);
    let scope = if user || (!root && !system) {
        Scope::User
    } else {
        Scope::System
    };
    let authorized = !matches!(scope, Scope::System) || root;
    let scopes: Vec<_> = scopes()
        .into_iter()
        .map(|feature| SessionFeature {
            availability: availability(&feature, scope, root),
            feature,
        })
        .collect();
    let build_features = build_features();
    if json {
        let value = serde_json::json!({
            "running_as_root": root,
            "via_sudo": via_sudo,
            "scope": scope,
            "scope_authorized": authorized,
            "scopes": scopes,
            "build_features": build_features,
        });
        let json =
            serde_json::to_string_pretty(&value).map_err(|e| IiError::Unknown(e.to_string()))?;
        write_output(&format!("{json}\n"))?;
    } else {
        let output = crate::cli::output::Output::default();
        let theme = output.theme();
        let style = |text: &str, color: &str, bold: bool| {
            theme.style_text(text, color, bold, false, output.uses_ansi())
        };
        let scope_label = match (scope, root, via_sudo) {
            (Scope::User, false, _) => "User local",
            (Scope::User, true, true) => "User local · sudo",
            (Scope::User, true, false) => "User local · root",
            (Scope::System, true, true) => "System-wide · sudo",
            (Scope::System, true, false) => "System-wide · root",
            (Scope::System, false, _) => "System-wide · no sudo",
        };
        let border = |left: &str, right: &str| {
            style(
                &format!("{left}{}{right}", "─".repeat(49)),
                theme.dimmed,
                false,
            )
        };
        let edge = style("│", theme.dimmed, false);
        let mut lines = Vec::new();
        lines.push(style("ii  /  Feature availability", theme.primary, true));
        lines.push(border("┌", "┐"));
        lines.push(format!(
            "{edge}  {}{edge}",
            style(&format!("{scope_label:<47}"), theme.table_header, true)
        ));
        lines.push(border("├", "┤"));
        lines.push(format!(
            "{edge}  {} {}  {edge}",
            style(&format!("{:<24}", "Feature"), theme.table_header, true),
            style(&format!("{:<20}", "Status"), theme.table_header, true)
        ));
        lines.push(border("├", "┤"));
        for row in scopes {
            let color = match row.availability {
                Availability::Available => theme.success,
                _ => theme.warning,
            };
            lines.push(format!(
                "{edge}  {:<24} {}  {edge}",
                row.feature.name,
                style(&format!("{:<20}", row.availability.label()), color, false)
            ));
        }
        lines.push(border("└", "┘"));
        write_output(&format!("{}\n", lines.join("\n")))?;
    }
    Ok(())
}
