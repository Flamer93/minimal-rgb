use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=minimal-rgb.manifest");
    println!("cargo:rerun-if-changed=assets/minimal-rgb.ico");
    println!("cargo:rerun-if-changed=assets/bg-wave.jpg");
    println!("cargo:rerun-if-changed=build.rs");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let manifest = manifest_dir.join("minimal-rgb.manifest");
    let icon = manifest_dir.join("assets").join("minimal-rgb.ico");
    let rc_path = out_dir.join("minimal-rgb.rc");

    let manifest_escaped = manifest.to_string_lossy().replace('\\', "\\\\");
    let icon_escaped = icon.to_string_lossy().replace('\\', "\\\\");

    let rc_content = format!(
        r#"1 ICON "{icon_escaped}"
1 24 "{manifest_escaped}"

1 VERSIONINFO
FILEVERSION 0,6,0,0
PRODUCTVERSION 0,6,0,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "Minimal RGB"
            VALUE "FileDescription", "Minimal RGB - Motherboard & GPU RGB Controller"
            VALUE "FileVersion", "0.6.0.0"
            VALUE "InternalName", "MinimalRGB"
            VALUE "OriginalFilename", "minimal-rgb.exe"
            VALUE "ProductName", "Minimal RGB"
            VALUE "ProductVersion", "0.6.0.0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );

    fs::write(&rc_path, rc_content).unwrap();

    let target = env::var("TARGET").unwrap_or_default();
    if target.contains("gnu") {
        let res_obj = out_dir.join("minimal-rgb.res.o");
        let windres_candidates = ["x86_64-w64-mingw32-windres", "llvm-windres", "windres"];
        for tool in windres_candidates {
            if let Ok(status) = Command::new(tool)
                .args([
                    "-i",
                    rc_path.to_str().unwrap(),
                    "-o",
                    res_obj.to_str().unwrap(),
                    "-O",
                    "coff",
                ])
                .status()
            {
                if status.success() {
                    println!("cargo:rustc-link-arg={}", res_obj.display());
                    return;
                }
            }
        }
        panic!("windres failed to compile Windows icon/manifest/version resource");
    } else if target.contains("msvc") {
        let res_file = out_dir.join("minimal-rgb.res");
        if let Ok(status) = Command::new("rc.exe")
            .args(["/fo", res_file.to_str().unwrap(), rc_path.to_str().unwrap()])
            .status()
        {
            if status.success() {
                println!("cargo:rustc-link-arg={}", res_file.display());
                return;
            }
        }
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    }
}
