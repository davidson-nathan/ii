fn main() {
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
    println!("cargo:rerun-if-changed=src/ii_version_generated.rs");
}
