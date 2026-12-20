use std::path::{Path, PathBuf};

fn main() {
    // Find target directory, either from CARGO_TARGET_DIR or in-tree if unset.
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .map(|p| if p.is_absolute() { p } else { Path::new("../../..").join(p) })
        .unwrap_or_else(|| PathBuf::from("../../../target"));
    let src_dir = target_dir.join("cxxbridge/demo/src");

    cxx_build::bridge("src/main.rs")
        .file("src/blobstore.cc")
        .flag_if_supported("-std=c++14")
        .include(".")
        .include(src_dir)
        .compile("cxxbridge-demo");

    println!("cargo:rerun-if-changed=src/main.rs");
    println!("cargo:rerun-if-changed=src/blobstore.cc");
    println!("cargo:rerun-if-changed=include/blobstore.h");
}
