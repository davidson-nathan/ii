//! Source prefix and package-source lifecycle classification.

use ii::core::models::package::PackageType;
use ii::core::source::{detect_package_source, parse_cross_package_prefix, PackageSource};

#[test]
fn source_prefix_and_type_matrix() {
    let cases: &[(&str, Option<&str>, &str, PackageType, PackageSource)] = &[
        (
            "vim",
            None,
            "vim",
            PackageType::Native,
            PackageSource::Native,
        ),
        (
            "deb:curl",
            Some("deb"),
            "curl",
            PackageType::CrossDistro,
            PackageSource::CrossDeb,
        ),
        (
            "rpm:nginx",
            Some("rpm"),
            "nginx",
            PackageType::CrossDistro,
            PackageSource::CrossRpm,
        ),
        (
            "zst:pkg",
            Some("zst"),
            "pkg",
            PackageType::CrossDistro,
            PackageSource::CrossZst,
        ),
        (
            "tar:app",
            Some("tar"),
            "app",
            PackageType::Tarball,
            PackageSource::Tar,
        ),
        (
            "tarball:app",
            Some("tar"),
            "app",
            PackageType::Tarball,
            PackageSource::Tar,
        ),
        (
            "git:https://github.com/a/b",
            Some("git"),
            "https://github.com/a/b",
            PackageType::Native,
            PackageSource::GitHub,
        ),
        (
            "url:https://ex.com/a.tgz",
            Some("url"),
            "https://ex.com/a.tgz",
            PackageType::Native,
            PackageSource::Url,
        ),
    ];

    for (spec, exp_prefix, exp_name, pkg_type, exp_source) in cases {
        let (prefix, name) = parse_cross_package_prefix(spec);
        assert_eq!(prefix, *exp_prefix, "prefix for {}", spec);
        assert_eq!(name, *exp_name, "name for {}", spec);
        let source = detect_package_source(prefix, pkg_type);
        assert_eq!(source, *exp_source, "source for {}", spec);
    }
}
