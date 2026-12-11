//! Embeds the app icon (resources/app-icon.ico, resource ID 1) into the Windows exe.

fn main() {
    println!("cargo:rerun-if-changed=resources/app-icon.rc");
    println!("cargo:rerun-if-changed=resources/app-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("resources/app-icon.rc", embed_resource::NONE).manifest_optional().expect("compile app-icon.rc");
    }
}
