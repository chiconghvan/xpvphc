fn main() {
    println!("cargo:rerun-if-changed=assets/legal-case.rc");
    println!("cargo:rerun-if-changed=assets/legal-case.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile_for("assets/legal-case.rc", ["so-xu-phat"], embed_resource::NONE)
            .manifest_required()
            .expect("failed to embed the application icon");
    }
}
