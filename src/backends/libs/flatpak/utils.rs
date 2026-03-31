//! Utility functions for Flatpak operations

use super::RefKind;

/// Format a Flatpak reference from components
pub fn format_ref(kind: RefKind, name: &str, arch: &str, branch: &str) -> String {
    let kind_str = match kind {
        RefKind::App => "app",
        RefKind::Runtime => "runtime",
    };
    format!("{}/{}/{}/{}", kind_str, name, arch, branch)
}

/// Parse a Flatpak reference string into components
///
/// Returns (kind, name, arch, branch) or None if invalid
pub fn parse_ref(ref_str: &str) -> Option<(RefKind, String, String, String)> {
    let parts: Vec<&str> = ref_str.split('/').collect();
    if parts.len() != 4 {
        return None;
    }

    let kind = match parts[0] {
        "app" => RefKind::App,
        "runtime" => RefKind::Runtime,
        _ => return None,
    };

    Some((
        kind,
        parts[1].to_string(),
        parts[2].to_string(),
        parts[3].to_string(),
    ))
}

/// Check if a reference string is valid
pub fn is_valid_ref(ref_str: &str) -> bool {
    parse_ref(ref_str).is_some()
}

/// Get the default architecture for the system
pub fn get_default_arch() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    return "x86_64";

    #[cfg(target_arch = "aarch64")]
    return "aarch64";

    #[cfg(target_arch = "arm")]
    return "arm";

    #[cfg(target_arch = "x86")]
    return "i386";

    #[cfg(not(any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "x86"
    )))]
    "x86_64" // Default fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_ref() {
        let ref_str = format_ref(RefKind::App, "com.example.App", "x86_64", "stable");
        assert_eq!(ref_str, "app/com.example.App/x86_64/stable");

        let ref_str = format_ref(RefKind::Runtime, "org.gnome.Platform", "x86_64", "42");
        assert_eq!(ref_str, "runtime/org.gnome.Platform/x86_64/42");
    }

    #[test]
    fn test_parse_ref() {
        let result = parse_ref("app/com.example.App/x86_64/stable");
        assert!(result.is_some());
        let (kind, name, arch, branch) = result.unwrap();
        assert_eq!(kind, RefKind::App);
        assert_eq!(name, "com.example.App");
        assert_eq!(arch, "x86_64");
        assert_eq!(branch, "stable");

        let result = parse_ref("runtime/org.gnome.Platform/x86_64/42");
        assert!(result.is_some());
        let (kind, name, arch, branch) = result.unwrap();
        assert_eq!(kind, RefKind::Runtime);
        assert_eq!(name, "org.gnome.Platform");
        assert_eq!(arch, "x86_64");
        assert_eq!(branch, "42");
    }

    #[test]
    fn test_parse_ref_invalid() {
        assert!(parse_ref("invalid").is_none());
        assert!(parse_ref("app/com.example.App").is_none());
        assert!(parse_ref("app/com.example.App/x86_64").is_none());
        assert!(parse_ref("invalid/com.example.App/x86_64/stable").is_none());
    }

    #[test]
    fn test_is_valid_ref() {
        assert!(is_valid_ref("app/com.example.App/x86_64/stable"));
        assert!(is_valid_ref("runtime/org.gnome.Platform/x86_64/42"));
        assert!(!is_valid_ref("invalid"));
        assert!(!is_valid_ref("app/com.example.App"));
    }

    #[test]
    fn test_get_default_arch() {
        let arch = get_default_arch();
        assert!(!arch.is_empty());
        assert!(arch == "x86_64" || arch == "aarch64" || arch == "armv7l" || arch == "i386");
    }
}
