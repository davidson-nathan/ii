use serde::{Deserialize, Serialize};

pub type Scope = crate::core::models::InstallMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OfficialProvider {
    Go,
    Rustup,
    Node,
    Cpython,
    Pyenv,
    Miniconda,
    Temurin,
    Oracle,
    Corretto,
    Zulu,
    Microsoft,
    Dotnet,
    Ruby,
    RubyDistro,
    Php,
    Kotlin,
    Scala,
    Perl,
    Native,
    Tulipscript,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LanguageComponent {
    Runtime,
    Toolchain,
    PackageManager,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackageManagerId {
    Npm,
    Pnpm,
    Pip,
    Venv,
    Conda,
    Composer,
    Maven,
    Gradle,
    Coursier,
    Sbt,
    Cpan,
    Rubygems,
    Bundler,
    Cargo,
    Nuget,
    Garden,
    GoModules,
}

impl PackageManagerId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Npm => "npm",
            Self::Pnpm => "pnpm",
            Self::Pip => "pip",
            Self::Venv => "venv",
            Self::Conda => "conda",
            Self::Composer => "composer",
            Self::Maven => "maven",
            Self::Gradle => "gradle",
            Self::Coursier => "coursier",
            Self::Sbt => "sbt",
            Self::Cpan => "cpan",
            Self::Rubygems => "rubygems",
            Self::Bundler => "bundler",
            Self::Cargo => "cargo",
            Self::Nuget => "nuget",
            Self::Garden => "garden",
            Self::GoModules => "go-modules",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InstallStrategy {
    Archive,
    Rustup,
    Installer,
    Native,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IntegrityPolicy {
    Sha256,
    Signature,
    ChecksumOrSignature,
    ProviderManaged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DependencyKind {
    Bundled,
    Required,
    Explicit,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct DependencySpec {
    pub name: &'static str,
    pub kind: DependencyKind,
    pub description: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct LanguageSpec {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub description: &'static str,
    pub providers: &'static [OfficialProvider],
    pub strategy: InstallStrategy,
    pub integrity: IntegrityPolicy,
    pub hosts: &'static [&'static str],
    pub dependencies: &'static [DependencySpec],
    pub default_manager: Option<PackageManagerId>,
    pub managers: &'static [PackageManagerId],
    pub system_only: bool,
}
