// `asli` = versi Windows dengan Direct2D. Selain itu (Mac, Linux, atau fitur `lintas` untuk mencobanya di Windows) memakai OpenGL.
fn main() {
    println!("cargo::rustc-check-cfg=cfg(asli)");
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() && std::env::var("CARGO_FEATURE_LINTAS").is_err() {
        println!("cargo::rustc-cfg=asli")
    }
}
