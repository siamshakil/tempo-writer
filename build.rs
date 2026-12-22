//! Embeds the icon in the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .set("ProductName", "Tempo Write")
            .set("FileDescription", "Tempo Write")
            .compile()
            .expect("could not embed the icon");
    }
}
