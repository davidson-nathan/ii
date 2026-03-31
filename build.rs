fn main() {
    // Link to libalpm if the feature is enabled
    if cfg!(feature = "alpm") {
        println!("cargo:rustc-link-lib=alpm");
        println!("cargo:rustc-link-search=native");
        println!("cargo:rustc-link-search=lib");
    }

    // Link to librpm if the feature is enabled
    if cfg!(feature = "rpm") {
        println!("cargo:rustc-link-lib=rpm");
        println!("cargo:rustc-link-lib=rpmio");
        println!("cargo:rustc-link-search=native");
        println!("cargo:rustc-link-search=lib");
    }

    // Link to libdpkg if the feature is enabled
    if cfg!(feature = "dpkg") {
        println!("cargo:rustc-link-lib=dpkg");
        println!("cargo:rustc-link-search=native");
        println!("cargo:rustc-link-search=lib");
    }

    // Link to libflatpak if the feature is enabled
    if cfg!(feature = "flatpak") {
        println!("cargo:rustc-link-lib=flatpak");
        println!("cargo:rustc-link-lib=ostree-1");
        println!("cargo:rustc-link-lib=glib-2.0");
        println!("cargo:rustc-link-lib=gobject-2.0");
        println!("cargo:rustc-link-search=native");
        println!("cargo:rustc-link-search=lib");
    }

    // Tell Cargo to rerun this script if any of these change
    println!("cargo:rerun-if-changed=build.rs");
}
