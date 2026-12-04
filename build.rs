fn main() {
    println!("cargo:rerun-if-changed=zygisk.map");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-cdylib-link-arg=-Wl,--version-script={manifest_dir}/zygisk.map");
        println!("cargo:rustc-cdylib-link-arg=-Wl,--gc-sections");
    }
}
