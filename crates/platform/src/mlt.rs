//! Platform adapter for MLT Framework (`melt.exe`) and Shotcut handoff.
//! Auto-discovers Shotcut/MLT installations and injects its DLL directory into `PATH` on launch.
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use wind_cast_core::config::RecordFormat;
use wind_cast_core::editor::Timeline;
use wind_cast_core::mlt::generate_mlt_xml;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

fn candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        dirs.push(local.join(r"Programs\Shotcut"));
    }
    dirs.push(PathBuf::from(r"C:\Program Files\Shotcut"));
    dirs.push(PathBuf::from(r"C:\Program Files\kdenlive\bin"));
    dirs.push(PathBuf::from(r"C:\Program Files\MLT"));
    dirs
}

pub fn find_melt() -> Option<PathBuf> {
    if Command::new("melt")
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .status()
        .is_ok_and(|s| s.success())
    {
        return Some(PathBuf::from("melt"));
    }
    for d in candidate_dirs() {
        let p = d.join("melt.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn find_shotcut() -> Option<PathBuf> {
    for d in candidate_dirs() {
        let p = d.join("shotcut.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn with_mlt_env(cmd: &mut Command, exe: &Path) {
    if let Some(dir) = exe.parent().filter(|p| !p.as_os_str().is_empty()) {
        let cur = std::env::var_os("PATH").unwrap_or_default();
        let mut combined = std::ffi::OsString::from(dir.as_os_str());
        combined.push(";");
        combined.push(cur);
        cmd.env("PATH", combined);
    }
}

/// Write a real `.mlt` project file to `path` (Shotcut & Kdenlive compatible).
pub fn save_mlt_file(tl: &Timeline, path: &Path) -> Result<(), String> {
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    std::fs::write(path, generate_mlt_xml(tl)).map_err(|e| format!("Cannot save .mlt project: {e}"))
}

/// Launch MLT's native SDL2 real-time A/V preview player directly on a `.mlt` file.
pub fn preview_mlt(mlt_path: &Path) -> Result<(), String> {
    let melt = find_melt().ok_or_else(|| "MLT (melt.exe) not found — install Shotcut or check PATH".to_string())?;
    let mut cmd = Command::new(&melt);
    with_mlt_env(&mut cmd, &melt);
    cmd.arg(mlt_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to start melt: {e}"))?;
    Ok(())
}

/// Open a `.mlt` project directly inside Shotcut for advanced finishing if installed.
pub fn open_in_shotcut(mlt_path: &Path) -> Result<(), String> {
    let sc = find_shotcut().ok_or_else(|| "Shotcut not found".to_string())?;
    let mut cmd = Command::new(&sc);
    with_mlt_env(&mut cmd, &sc);
    cmd.arg(mlt_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to start Shotcut: {e}"))?;
    Ok(())
}

/// Export `tl` via `melt.exe` (real MLT engine!) with automatic fallback to `ffmpeg` if missing.
pub fn export_mlt(custom_ffmpeg: &str, tl: &Timeline, mlt_path: &Path, output: &str) -> Result<PathBuf, String> {
    save_mlt_file(tl, mlt_path)?;
    if let Some(melt) = find_melt() {
        let out_path = PathBuf::from(output);
        if let Some(p) = out_path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let mut cmd = Command::new(&melt);
        with_mlt_env(&mut cmd, &melt);
        cmd.arg(mlt_path).arg("-consumer").arg(format!("avformat:{output}"));
        match tl.format {
            RecordFormat::Mp4 => {
                cmd.args(["vcodec=libx264", "preset=veryfast", "crf=18", "acodec=aac", "ab=192k", "movflags=+faststart", "pix_fmt=yuv420p"]);
            }
            RecordFormat::Mkv => {
                cmd.args(["vcodec=libx264", "preset=veryfast", "crf=18", "acodec=aac", "ab=192k", "pix_fmt=yuv420p"]);
            }
            RecordFormat::Webm => {
                cmd.args(["vcodec=libvpx", "crf=18", "b=0", "acodec=libopus", "ab=128k", "pix_fmt=yuv420p"]);
            }
        }
        let out = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW.0)
            .output()
            .map_err(|e| format!("Failed to start melt: {e}"))?;
        if out.status.success() && out_path.is_file() {
            return Ok(out_path);
        }
        let err = String::from_utf8_lossy(&out.stderr);
        let tail = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("melt export failed");
        return Err(tail.trim().to_string());
    }
    crate::editor::export(custom_ffmpeg, tl, output)
}
