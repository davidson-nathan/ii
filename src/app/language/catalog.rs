use super::types::*;
use DependencyKind::{Bundled, Explicit, Required};
use OfficialProvider as P;
use PackageManagerId as M;

macro_rules! deps {
    ($($name:literal : $kind:ident),* $(,)?) => {
        &[$(DependencySpec { name: $name, kind: $kind, description: stringify!($kind) }),*]
    };
}
macro_rules! spec {
    ($name:literal, [$($alias:literal),*], $desc:literal, [$($provider:ident),+],
     $strategy:ident, $integrity:ident, [$($host:literal),*], $deps:expr,
     $default:expr, [$($manager:ident),*], $system:literal) => {
        LanguageSpec {
            name: $name, aliases: &[$($alias),*], description: $desc,
            providers: &[$(P::$provider),+], strategy: InstallStrategy::$strategy,
            integrity: IntegrityPolicy::$integrity, hosts: &[$($host),*],
            dependencies: $deps, default_manager: $default, managers: &[$(M::$manager),*],
            system_only: $system,
        }
    };
}

pub const LANGUAGE_CATALOG: &[LanguageSpec] = &[
    spec!(
        "c",
        [],
        "C compiler and build tools (system packages)",
        [Native],
        Native,
        ProviderManaged,
        [],
        &[],
        None,
        [],
        true
    ),
    spec!(
        "c++",
        ["cpp", "cxx"],
        "C++ compiler and build tools (system packages)",
        [Native],
        Native,
        ProviderManaged,
        [],
        &[],
        None,
        [],
        true
    ),
    spec!(
        "go",
        ["golang"],
        "Go compiler, modules and tools",
        [Go],
        Archive,
        Sha256,
        ["go.dev", "dl.google.com"],
        deps!("go-modules": Explicit),
        Some(M::GoModules),
        [GoModules],
        false
    ),
    spec!(
        "rust",
        ["rustlang"],
        "Rust toolchains managed by rustup",
        [Rustup],
        Rustup,
        Sha256,
        ["static.rust-lang.org"],
        deps!("cargo": Bundled),
        Some(M::Cargo),
        [Cargo],
        false
    ),
    spec!(
        "node",
        ["nodejs", "node.js"],
        "Node.js with bundled npm",
        [Node],
        Archive,
        Sha256,
        ["nodejs.org"],
        deps!("npm": Bundled, "pnpm": Explicit),
        Some(M::Npm),
        [Npm, Pnpm],
        false
    ),
    spec!(
        "python",
        ["python3", "cpython"],
        "CPython, pyenv or Miniconda",
        [Cpython, Pyenv, Miniconda],
        Archive,
        ChecksumOrSignature,
        [
            "python.org",
            "www.python.org",
            "api.github.com",
            "raw.githubusercontent.com",
            "github.com",
            "api.github.com",
            "repo.anaconda.com"
        ],
        deps!("pip": Explicit, "venv": Explicit, "conda": Explicit),
        Some(M::Pip),
        [Pip, Venv, Conda],
        false
    ),
    spec!(
        "java",
        ["jdk"],
        "JDK vendor distributions",
        [Temurin, Oracle, Corretto, Zulu, Microsoft],
        Archive,
        Sha256,
        [
            "api.adoptium.net",
            "api.github.com",
            "release-assets.githubusercontent.com",
            "learn.microsoft.com",
            "download.visualstudio.microsoft.com",
            "github.com",
            "objects.githubusercontent.com",
            "download.oracle.com",
            "corretto.aws",
            "cdn.azul.com",
            "api.azul.com",
            "aka.ms",
            "download.microsoft.com"
        ],
        deps!("maven": Explicit, "gradle": Explicit),
        None,
        [Maven, Gradle],
        false
    ),
    spec!(
        "dotnet",
        [".net"],
        ".NET SDK and runtime",
        [Dotnet],
        Archive,
        Sha256,
        [
            "builds.dotnet.microsoft.com",
            "dotnetcli.blob.core.windows.net",
            "dotnetcli.azureedge.net",
            "dotnetcli.blob.core.windows.net",
            "dotnet.microsoft.com"
        ],
        deps!("nuget": Explicit),
        Some(M::Nuget),
        [Nuget],
        false
    ),
    spec!(
        "csharp",
        ["c#", "cs"],
        "C# capability of the .NET SDK",
        [Dotnet],
        Archive,
        Sha256,
        [
            "builds.dotnet.microsoft.com",
            "dotnetcli.blob.core.windows.net",
            "dotnet.microsoft.com",
            "dotnetcli.azureedge.net"
        ],
        deps!("nuget": Explicit),
        Some(M::Nuget),
        [Nuget],
        false
    ),
    spec!(
        "ruby",
        [],
        "Ruby runtime with RubyGems or Bundler",
        [Ruby, RubyDistro],
        Archive,
        ChecksumOrSignature,
        ["cache.ruby-lang.org", "www.ruby-lang.org"],
        deps!("rubygems": Bundled, "bundler": Explicit),
        Some(M::Rubygems),
        [Rubygems, Bundler],
        false
    ),
    spec!(
        "php",
        [],
        "PHP and optional Composer",
        [Php],
        Archive,
        Sha256,
        ["www.php.net", "php.net", "getcomposer.org"],
        deps!("composer": Explicit),
        Some(M::Composer),
        [Composer],
        false
    ),
    spec!(
        "kotlin",
        [],
        "Kotlin compiler and project tooling",
        [Kotlin],
        Archive,
        Sha256,
        [
            "github.com",
            "api.github.com",
            "objects.githubusercontent.com",
            "release-assets.githubusercontent.com",
            "services.gradle.org",
            "repo.maven.apache.org"
        ],
        deps!("gradle": Explicit, "maven": Explicit),
        None,
        [Gradle, Maven],
        false
    ),
    spec!(
        "scala",
        [],
        "Scala CLI and project tooling",
        [Scala],
        Archive,
        Sha256,
        [
            "github.com",
            "api.github.com",
            "objects.githubusercontent.com",
            "release-assets.githubusercontent.com"
        ],
        deps!("sbt": Explicit, "coursier": Explicit),
        None,
        [Sbt, Coursier],
        false
    ),
    spec!(
        "perl",
        [],
        "Perl with CPAN",
        [Perl],
        Archive,
        ChecksumOrSignature,
        [
            "www.cpan.org",
            "cpan.org",
            "api.metacpan.org",
            "cpan.metacpan.org"
        ],
        deps!("cpan": Bundled),
        Some(M::Cpan),
        [Cpan],
        false
    ),
    spec!(
        "tulipscript",
        ["tlps"],
        "TulipScript with its required Garden",
        [Tulipscript],
        Installer,
        ChecksumOrSignature,
        [
            "github.com",
            "api.github.com",
            "objects.githubusercontent.com",
            "release-assets.githubusercontent.com"
        ],
        deps!("garden": Required),
        Some(M::Garden),
        [Garden],
        false
    ),
];

pub fn find(name: &str) -> Option<&'static LanguageSpec> {
    LANGUAGE_CATALOG.iter().find(|spec| {
        spec.name.eq_ignore_ascii_case(name)
            || spec
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(name))
    })
}

pub fn provider_name(provider: OfficialProvider) -> &'static str {
    match provider {
        P::Go => "go",
        P::Rustup => "rustup",
        P::Node => "node",
        P::Cpython => "cpython",
        P::Pyenv => "pyenv",
        P::Miniconda => "miniconda",
        P::Temurin => "temurin",
        P::Oracle => "oracle",
        P::Corretto => "corretto",
        P::Zulu => "zulu",
        P::Microsoft => "microsoft",
        P::Dotnet => "dotnet",
        P::Ruby => "ruby",
        P::RubyDistro => "ruby-distro",
        P::Php => "php",
        P::Kotlin => "kotlin",
        P::Scala => "scala",
        P::Perl => "perl",
        P::Native => "native",
        P::Tulipscript => "tulipscript",
    }
}

pub fn manager_name(manager: PackageManagerId) -> &'static str {
    manager.as_str()
}
