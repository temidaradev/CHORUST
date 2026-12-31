fn main() {
    if let Ok(lib) = std::env::var("DEP_CHRORUST_GPU_LIB_DIR") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,{lib}");
    }
}
