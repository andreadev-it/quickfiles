fn main() {
    // Build scripts run on the host, so the target is read from Cargo, not from cfg!
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=../packaging/windows/quickfiles.rc");
        println!("cargo:rerun-if-changed=../packaging/windows/quickfiles.ico");
        embed_resource::compile("../packaging/windows/quickfiles.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
