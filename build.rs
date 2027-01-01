fn main() {
    println!("cargo:rerun-if-changed=src/cpu.manifest");
    if std::env::var("PROFILE").unwrap() == "release" {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
        println!(
            "cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}\\src\\cpu.manifest",
            std::env::var("CARGO_MANIFEST_DIR").unwrap()
        );
    }
}
