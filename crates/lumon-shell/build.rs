fn main() {
    println!("cargo:rerun-if-changed=../../resources/windows/lumon-shell.rc");
    println!("cargo:rerun-if-changed=../../assets/icons/icon.ico");
    #[cfg(target_os = "windows")]
    embed_resource::compile(
        "../../resources/windows/lumon-shell.rc",
        embed_resource::ParamsMacrosAndIncludeDirs(
            [
                concat!("MAJOR_VERSION=", env!("CARGO_PKG_VERSION_MAJOR")),
                concat!("MINOR_VERSION=", env!("CARGO_PKG_VERSION_MINOR")),
                concat!("PATCH_VERSION=", env!("CARGO_PKG_VERSION_PATCH")),
                concat!("DISPLAY_VERSION=\"", env!("CARGO_PKG_VERSION"), "\""),
            ],
            [std::path::Path::new("../../assets/icons")],
        ),
    )
    .manifest_required()
    .expect("failed to embed the Lumon shell icon resource");
}
