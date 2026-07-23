// ii - Version Information
//
// Two mutually-exclusive sources, selected by the `generated` feature:
//
//   make build / make test / release   (feature `generated` on)
//     -> include!() pulls in src/ii_version_generated.rs, which is produced
//        by scripts/generate_version.sh from git state and is gitignored.
//
//   cargo build / cargo test           (no `generated` feature)
//     -> the static fallback constants below are used.
//
// The tracked file only ever changes when edited by hand. The git-derived
// values live in the gitignored generated file, so they never dirty the tree.

#[cfg(feature = "generated")]
include!("ii_version_generated.rs");

#[cfg(not(feature = "generated"))]
pub const VERSION: &str = "v0.0.0-dev";

#[cfg(not(feature = "generated"))]
pub const COMMIT: &str = "unknown";

#[cfg(not(feature = "generated"))]
pub const BUILDDATE: &str = "unknown";
