//! Builds `kernels/` (AdaptiveCpp SYCL + host CPU) via CMake and links libchrorust_gpu.so.
//!
//! `CHRORUST_ACPP_TARGETS` selects the device targets (default `cuda:sm_61`;
//! use `generic` for the portable SSCP JIT path, e.g. Intel Level Zero).

use std::path::PathBuf;

fn main() {
    let kernels = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../kernels")
        .canonicalize()
        .unwrap();
    let targets = std::env::var("CHRORUST_ACPP_TARGETS").unwrap_or_else(|_| "cuda:sm_61".into());

    println!("cargo:rerun-if-env-changed=CHRORUST_ACPP_TARGETS");
    for sub in ["CMakeLists.txt", "include", "src"] {
        let p = kernels.join(sub);
        println!("cargo:rerun-if-changed={}", p.display());
        if p.is_dir() {
            for e in std::fs::read_dir(&p).unwrap() {
                println!("cargo:rerun-if-changed={}", e.unwrap().path().display());
            }
        }
    }

    let dst = cmake::Config::new(&kernels)
        .define("ACPP_TARGETS", &targets)
        .define("CMAKE_CXX_COMPILER", "clang++")
        // Prevent cc-rs from injecting flags that make nixpkgs' clang wrapper add
        // -mtls-dialect=gnu2 into nvptx device compiles.
        .no_default_flags(true)
        .profile("Release")
        .generator("Ninja")
        .build();
    let lib = dst.join("lib");
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=dylib=chrorust_gpu");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib.display());
    println!("cargo:lib_dir={}", lib.display());
}
