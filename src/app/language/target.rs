use super::{catalog, LanguageComponent, OfficialProvider, PackageManagerId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageTarget {
    pub ecosystem: String,
    pub version: Option<String>,
    pub channel: Option<String>,
    pub component: LanguageComponent,
    pub provider: OfficialProvider,
    pub package_manager: Option<PackageManagerId>,
    pub slot: Option<String>,
    pub system: bool,
    pub toolchain: Option<String>,
}

impl LanguageTarget {
    /// Parse a language selector without performing I/O.
    pub fn parse(input: &str) -> Result<Self, String> {
        let input = input.strip_prefix("lang:").unwrap_or(input);
        let (base, version) = match input.split_once('@') {
            Some((base, version)) => (base, Some(version)),
            None => (input, None),
        };
        let (name, component) = match base.split_once(':') {
            Some((name, component)) => (name, Some(component)),
            None => (base, None),
        };
        let mut spec = catalog::find(name).ok_or_else(|| format!("unknown language '{name}'"))?;
        let csharp = spec.name == "csharp";
        if csharp {
            spec = catalog::find("dotnet").expect("dotnet catalog entry");
        }
        if let Some(v) = version {
            validate_version(v)?;
        }
        let manager = match component {
            None | Some("toolchain") => None,
            Some(name) => Some(
                spec.managers
                    .iter()
                    .copied()
                    .find(|m| m.as_str().eq_ignore_ascii_case(name))
                    .ok_or_else(|| format!("unknown component '{name}' for {}", spec.name))?,
            ),
        };
        Ok(Self {
            ecosystem: spec.name.to_string(),
            version: version.map(str::to_string),
            channel: None,
            component: match component {
                Some("toolchain") => LanguageComponent::Toolchain,
                Some(_) => LanguageComponent::PackageManager,
                None => LanguageComponent::Runtime,
            },
            provider: spec.providers[0],
            package_manager: manager.or(spec.default_manager),
            slot: None,
            system: false,
            toolchain: if csharp { Some("csharp".into()) } else { None },
        })
    }

    pub fn select_provider(&mut self, value: &str) -> Result<(), String> {
        let spec = catalog::find(&self.ecosystem).ok_or("unknown language")?;
        self.provider = spec
            .providers
            .iter()
            .copied()
            .find(|p| catalog::provider_name(*p).eq_ignore_ascii_case(value))
            .ok_or_else(|| format!("unsupported provider '{value}' for {}", self.ecosystem))?;
        Ok(())
    }

    pub fn select_manager(&mut self, value: &str) -> Result<(), String> {
        let spec = catalog::find(&self.ecosystem).ok_or("unknown language")?;
        let manager = spec
            .managers
            .iter()
            .copied()
            .find(|m| m.as_str().eq_ignore_ascii_case(value))
            .ok_or_else(|| {
                format!(
                    "unsupported package manager '{value}' for {}",
                    self.ecosystem
                )
            })?;
        self.package_manager = Some(manager);
        self.component = LanguageComponent::PackageManager;
        Ok(())
    }

    pub fn set_version(&mut self, value: &str) -> Result<(), String> {
        validate_version(value)?;
        self.version = Some(value.to_string());
        Ok(())
    }
}

pub fn validate_version(value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 100
        || value.starts_with(['-', '.'])
        || value.ends_with('.')
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_+".contains(&c))
    {
        return Err(format!("invalid language version '{value}'"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selectors_preserve_components_and_reject_invalid_values() {
        assert_eq!(
            LanguageTarget::parse("lang:Go@1.24.5").unwrap().ecosystem,
            "go"
        );
        assert_eq!(
            LanguageTarget::parse("go:toolchain").unwrap().component,
            LanguageComponent::Toolchain
        );
        assert_eq!(
            LanguageTarget::parse("node:pnpm").unwrap().package_manager,
            Some(PackageManagerId::Pnpm)
        );
        for value in [
            "",
            "unknown",
            "go@",
            "go@../x",
            "go:pnpm",
            "go::",
            "node@22@1",
        ] {
            assert!(LanguageTarget::parse(value).is_err(), "{value}");
        }
    }
}
