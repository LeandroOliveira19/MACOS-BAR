// Incorpora o manifesto (DPI PerMonitorV2) nos binários, só para executáveis (não nos testes).
fn main() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("macshell.manifest");
    println!("cargo:rerun-if-changed=macshell.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
}
