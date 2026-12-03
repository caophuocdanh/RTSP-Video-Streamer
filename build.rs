use embed_manifest::embed_manifest;
use embed_manifest::manifest::{DpiAwareness, ExecutionLevel, Setting};
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=src/main.rs");
    println!("cargo:rerun-if-changed=src/ui.rs");
    println!("cargo:rerun-if-changed=src/streamer.rs");
    println!("cargo:rerun-if-changed=src/probe.rs");
    println!("cargo:rerun-if-env-changed=RTSP_BUILD_VERSION");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let manifest = embed_manifest::new_manifest("RtspVideoStreamer")
            .dpi_awareness(DpiAwareness::PerMonitorV2)
            .requested_execution_level(ExecutionLevel::AsInvoker)
            .long_path_aware(Setting::Enabled);
        if let Err(e) = embed_manifest(manifest) {
            panic!("Failed to embed Windows manifest: {e}");
        }

        embed_icon_and_version_info();
    }
}

fn current_version_string() -> String {
    if let Ok(v) = std::env::var("RTSP_BUILD_VERSION") {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    if let Ok(out) = Command::new("powershell")
        .args(["-NoProfile", "-Command", "(Get-Date).ToString('yy.MMdd.HHmm')"])
        .output()
        && out.status.success()
    {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            return s;
        }
    }

    "26.1203.1158".to_string()
}

fn parse_version_parts(ver: &str) -> (u16, u16, u16, u16) {
    let mut nums = ver
        .split('.')
        .filter_map(|p| p.trim().parse::<u16>().ok());
    let a = nums.next().unwrap_or(26);
    let b = nums.next().unwrap_or(1203);
    let c = nums.next().unwrap_or(1158);
    let d = nums.next().unwrap_or(0);
    (a, b, c, d)
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits_bin) {
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for dir in versions {
            let candidate = dir.join("x64").join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn embed_icon_and_version_info() {
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR not set"));
    let manifest_dir =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set"));
    let ico_path = manifest_dir.join("assets").join("app.ico");
    let ico_rc = ico_path.to_string_lossy().replace('\\', "/");

    let ver_str = current_version_string();
    let (v1, v2, v3, v4) = parse_version_parts(&ver_str);
    let ver_full = format!("{v1}.{v2:04}.{v3:04}.{v4}");
    let ver_short = format!("{v1}.{v2:04}.{v3:04}");

    let rc_content = format!(
        "#pragma code_page(65001)\r\n\
         1 ICON \"{ico_rc}\"\r\n\
         1 VERSIONINFO\r\n\
         FILEVERSION {v1},{v2},{v3},{v4}\r\n\
         PRODUCTVERSION {v1},{v2},{v3},{v4}\r\n\
         FILEFLAGSMASK 0x3fL\r\n\
         FILEFLAGS 0x0L\r\n\
         FILEOS 0x40004L\r\n\
         FILETYPE 0x1L\r\n\
         FILESUBTYPE 0x0L\r\n\
         BEGIN\r\n\
             BLOCK \"StringFileInfo\"\r\n\
             BEGIN\r\n\
                 BLOCK \"040904B0\"\r\n\
                 BEGIN\r\n\
                     VALUE \"CompanyName\", \"RTSP Video Streamer\"\r\n\
                     VALUE \"FileDescription\", \"RTSP Video Streamer - Phat luong RTSP tu video\"\r\n\
                     VALUE \"FileVersion\", \"{ver_full}\"\r\n\
                     VALUE \"InternalName\", \"rtsp-streamer\"\r\n\
                     VALUE \"LegalCopyright\", \"Copyright (C) 2026\"\r\n\
                     VALUE \"OriginalFilename\", \"rtsp-streamer.exe\"\r\n\
                     VALUE \"ProductName\", \"RTSP Video Streamer\"\r\n\
                     VALUE \"ProductVersion\", \"{ver_short}\"\r\n\
                 END\r\n\
             END\r\n\
             BLOCK \"VarFileInfo\"\r\n\
             BEGIN\r\n\
                 VALUE \"Translation\", 0x0409, 1200\r\n\
             END\r\n\
         END\r\n"
    );

    let rc_path = out_dir.join("app.rc");
    let res_path = out_dir.join("app.res");
    std::fs::write(&rc_path, rc_content).expect("Failed to write app.rc");

    let rc_exe = find_rc_exe().expect("rc.exe not found in PATH or Windows Kits 10");
    let status = Command::new(rc_exe)
        .args(["/nologo", "/c65001", "/fo"])
        .arg(&res_path)
        .arg(&rc_path)
        .status()
        .expect("Failed to run rc.exe");
    assert!(status.success(), "rc.exe failed with {status}");

    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}
