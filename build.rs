fn main() {
    println!("cargo:rerun-if-changed=resources/windows/lumon.rc");
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");

    #[cfg(target_os = "windows")]
    embed_resource::compile(
        "resources/windows/lumon.rc",
        embed_resource::ParamsIncludeDirs([std::path::Path::new("assets/icons")]),
    )
    .manifest_required()
    .expect("failed to embed the Lumon icon resource");
}
