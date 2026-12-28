use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=resources/windows/lumon.rc");
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");
    println!("cargo:rerun-if-env-changed=LUMON_FLEET_NODE_BIN");

    if std::env::var_os("CARGO_FEATURE_BUNDLED_SIDECAR").is_some() {
        let source = std::env::var("LUMON_FLEET_NODE_BIN").expect(
            "LUMON_FLEET_NODE_BIN must point to the built fleet-node executable \
             when the bundled-sidecar feature is enabled",
        );
        let resolved = std::fs::canonicalize(&source)
            .unwrap_or_else(|error| panic!("could not resolve LUMON_FLEET_NODE_BIN={source}: {error}"));
        assert!(
            resolved.is_file(),
            "LUMON_FLEET_NODE_BIN does not point to a file: {}",
            resolved.display()
        );
        println!("cargo:rerun-if-changed={}", resolved.display());
        let mut rendered = resolved.to_string_lossy().replace('\\', "/");
        if let Some(stripped) = rendered.strip_prefix("//?/") {
            rendered = stripped.to_string();
        }
        let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR is set"));
        let source = format!(
            "pub const FLEET_NODE: &[u8] = include_bytes!({rendered:?});\n"
        );
        std::fs::write(out_dir.join("bundled_sidecar.rs"), source)
            .expect("failed to write bundled sidecar source");
    }

    #[cfg(target_os = "windows")]
    embed_resource::compile(
        "resources/windows/lumon.rc",
        embed_resource::ParamsMacrosAndIncludeDirs(
            [
                concat!("MAJOR_VERSION=", env!("CARGO_PKG_VERSION_MAJOR")),
                concat!("MINOR_VERSION=", env!("CARGO_PKG_VERSION_MINOR")),
                concat!("PATCH_VERSION=", env!("CARGO_PKG_VERSION_PATCH")),
                concat!("DISPLAY_VERSION=\"", env!("CARGO_PKG_VERSION"), "\""),
            ],
            [std::path::Path::new("assets/icons")],
        ),
    )
    .manifest_required()
    .expect("failed to embed the Lumon icon resource");
}
