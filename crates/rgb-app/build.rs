use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=minimal-rgb.manifest");
    println!("cargo:rerun-if-changed=assets/minimal-rgb.ico");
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
FILEVERSION 0,9,43,0
PRODUCTVERSION 0,9,43,0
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
            VALUE "FileVersion", "0.9.43.0"
            VALUE "InternalName", "MinimalRGB"
            VALUE "OriginalFilename", "minimal-rgb.exe"
            VALUE "ProductName", "Minimal RGB"
            VALUE "ProductVersion", "0.9.43.0"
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
        for tool in msvc_resource_compilers() {
            if let Ok(status) = Command::new(&tool)
                .args(["/nologo", "/fo", res_file.to_str().unwrap(), rc_path.to_str().unwrap()])
                .status()
            {
                if status.success() {
                    println!("cargo:rustc-link-arg={}", res_file.display());
                    return;
                }
            }
        }
        // Without a resource compiler only the manifest can be embedded: the app still runs
        // DPI-aware, but has no icon and no version details. Say so instead of shipping that
        // quietly; the `app_icon_resource_is_embedded` test fails on such a build.
        println!(
            "cargo:warning=rc.exe was not found on PATH or in the Windows SDK; \
             building without the app icon and version resource"
        );
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    }
}

/// `rc.exe` candidates for an MSVC build, most likely first. Cargo only has it on PATH inside
/// a Visual Studio developer prompt; elsewhere (CI included) it sits in the Windows SDK, one
/// folder per SDK version.
fn msvc_resource_compilers() -> Vec<PathBuf> {
    let mut found = vec![PathBuf::from("rc.exe")];
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => "x64",
    };
    let mut kits: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = env::var("WindowsSdkDir") {
        kits.push(PathBuf::from(dir));
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(dir) = env::var(var) {
            kits.push(PathBuf::from(dir).join("Windows Kits").join("10"));
        }
    }
    for kit in kits {
        let Ok(entries) = fs::read_dir(kit.join("bin")) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        // Newest SDK first; the folder names are version numbers.
        versions.sort();
        versions.reverse();
        for version in versions {
            // Either build of the tool does the job, so try the target's own folder first and
            // the x64 one second.
            for folder in [arch, "x64"] {
                let rc = version.join(folder).join("rc.exe");
                if rc.is_file() && !found.contains(&rc) {
                    found.push(rc);
                }
            }
        }
    }
    found.push(PathBuf::from("llvm-rc"));
    found
}
