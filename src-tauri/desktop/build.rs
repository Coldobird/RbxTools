//! Embeds the fonts theme.rs names (deflated) and, on Windows, the icon and version
//! information. GPUI embeds the manifest (asInvoker, per-monitor DPI v2 and
//! Common Controls v6, as `../app.manifest` for the Tauri build).

use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let fonts = PathBuf::from("../../assets/fonts/ttf");
    println!("cargo:rerun-if-changed={}", fonts.display());
    let mut list = String::from("&[\n");
    // The faces `Type` uses; the rest of assets/fonts/ttf would only cost startup and memory.
    let used = [
        "rbx-cartridge.ttf",
        "rbx-cartridge-tracked.ttf",
        "rbx-cartridge-10-tracked.ttf",
        "rbx-cartridge-10-semibold-tracked.ttf",
        "rbx-cartridge-18-semibold.ttf",
        "rbx-cartridge-26-semibold.ttf",
    ];
    for path in used.map(|name| fonts.join(name)) {
        let packed = out.join(path.file_name().unwrap()).with_extension("ttf.z");
        fs::write(&packed, miniz_oxide::deflate::compress_to_vec(&fs::read(&path).unwrap(), 10)).unwrap();
        list += &format!("    include_bytes!({:?}),\n", packed.display().to_string());
    }
    fs::write(out.join("fonts.rs"), list + "]\n").unwrap();

    #[cfg(windows)]
    windows_resources(&out);
}

#[cfg(windows)]
fn windows_resources(out: &std::path::Path) {
    println!("cargo:rerun-if-changed=../../assets/app-icon.ico");
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numeric = version.replace('.', ",") + ",0";
    let icon = fs::canonicalize("../../assets/app-icon.ico").unwrap();
    let icon = icon.display().to_string().trim_start_matches(r"\\?\").replace('\\', "\\\\");
    let rc = format!(
        r#"#include <winver.h>
1 ICON "{icon}"
VS_VERSION_INFO VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "RBX Tools"
      VALUE "ProductName", "RBX Tools"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let rc_path = out.join("app.rc");
    fs::write(&rc_path, rc).unwrap();
    embed_resource::compile(&rc_path, embed_resource::NONE).manifest_optional().unwrap();
}
