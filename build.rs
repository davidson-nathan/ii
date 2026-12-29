fn main() {
    let git = |args: &[&str]| -> Option<String> {
        let output = std::process::Command::new("git").args(args).output().ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    let commit = git(&["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let tag = std::env::var("GITHUB_REF_NAME")
        .ok()
        .filter(|t| std::env::var("GITHUB_REF_TYPE").as_deref() == Ok("tag") && t.starts_with('v'))
        .or_else(|| {
            git(&[
                "describe",
                "--tags",
                "--exact-match",
                "--match",
                "v[0-9]*",
                "HEAD",
            ])
        });
    let version = tag.unwrap_or_else(|| format!("v{}-dev+{}", env!("CARGO_PKG_VERSION"), commit));
    let date = git(&["show", "-s", "--format=%cI", "HEAD"]).unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=II_BUILD_VERSION={version}");
    println!("cargo:rustc-env=II_BUILD_COMMIT={commit}");
    println!("cargo:rustc-env=II_BUILD_DATE={date}");
    println!("cargo:rerun-if-env-changed=GITHUB_REF_NAME");
    println!("cargo:rerun-if-env-changed=GITHUB_REF_TYPE");
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/refs");
    println!("cargo:rerun-if-changed=.git/packed-refs");

    // Link system libraries when FFI backends are enabled.
    // Rely on the linker default search paths (or pkg-config when set by the distro).
    if cfg!(feature = "alpm") {
        println!("cargo:rustc-link-lib=alpm");
    }

    if cfg!(feature = "rpm") {
        println!("cargo:rustc-link-lib=rpm");
        println!("cargo:rustc-link-lib=rpmio");
    }

    if cfg!(feature = "dpkg") {
        println!("cargo:rustc-link-lib=dpkg");
        // libdpkg's static archive uses the BSD libmd MD5 interface.
        println!("cargo:rustc-link-lib=md");
    }

    if cfg!(feature = "flatpak") {
        println!("cargo:rustc-link-lib=flatpak");
        println!("cargo:rustc-link-lib=ostree-1");
        println!("cargo:rustc-link-lib=glib-2.0");
        println!("cargo:rustc-link-lib=gobject-2.0");
    }

    // Tell Cargo to rerun this script if any of these change
    println!("cargo:rerun-if-changed=build.rs");
    // Recompile when the generated version source changes (feature `generated`).
    println!("cargo:rerun-if-changed=build/ii_version_generated.rs");
}
