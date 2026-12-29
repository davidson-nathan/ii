// ii - Version Information
//
// Two mutually-exclusive sources, selected by the `generated` feature:
//
//   make build / make test / release   (feature `generated` on)
//     -> include!() pulls in build/ii_version_generated.rs, which is produced
//        by scripts/generate_version.sh from git state and is gitignored.
//
//   cargo build / cargo test           (no `generated` feature)
//     -> the static fallback constants below are used.
//
// The tracked file only ever changes when edited by hand. The git-derived
// values live in the gitignored generated file, so they never dirty the tree.

#[cfg(feature = "generated")]
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/build/ii_version_generated.rs"
));

#[cfg(not(feature = "generated"))]
pub const VERSION: &str = env!("II_BUILD_VERSION");

#[cfg(not(feature = "generated"))]
pub const COMMIT: &str = env!("II_BUILD_COMMIT");

#[cfg(not(feature = "generated"))]
pub const BUILDDATE: &str = env!("II_BUILD_DATE");
