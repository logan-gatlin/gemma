fn main() {
    if let Some(icon) = option_env!("GEMMA_ICON") {
        println!("cargo::rerun-if-changed={icon}");
        println!("cargo::rustc-link-arg-bins={icon}");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo::rustc-link-arg-bins=-no-pie");
    }
}
