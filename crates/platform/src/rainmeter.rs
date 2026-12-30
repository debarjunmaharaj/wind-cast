//! Import Rainmeter `.ini` skins and `.rmskin` packages (ZIP archives).
use crate::util::data_dir;
use wind_cast_core::rainmeter::{parse_ini, ImportedSkin};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// Import a Rainmeter `.ini` file or extract a `.rmskin` archive and import discovered `.ini` skins.
pub fn import_path(path: &Path) -> Result<Vec<ImportedSkin>, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if ext == "rmskin" {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("skin");
        let dest = data_dir().join("rainmeter").join(stem);
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        // Use built-in tar.exe (ships with Windows 10/11) to avoid extra zip crate dependencies.
        let status = Command::new("tar")
            .args(["-xf"])
            .arg(path)
            .args(["-C"])
            .arg(&dest)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("Could not extract .rmskin package".into());
        }
        let mut inis = Vec::new();
        collect_inis(&dest, &mut inis);
        let mut imported = Vec::new();
        for ini in inis.into_iter().take(12) {
            if let Ok(text) = std::fs::read_to_string(&ini) {
                let name = ini.file_stem().and_then(|s| s.to_str()).unwrap_or("Rainmeter Skin");
                let skin = parse_ini(name, &ini.to_string_lossy(), &text);
                if !skin.meters.is_empty() {
                    imported.push(skin);
                }
            }
        }
        if imported.is_empty() {
            return Err("No compatible String meters found inside .rmskin".into());
        }
        Ok(imported)
    } else {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Rainmeter Skin");
        let skin = parse_ini(name, &path.to_string_lossy(), &text);
        if skin.meters.is_empty() {
            return Err("No compatible String meters found in .ini file".into());
        }
        Ok(vec![skin])
    }
}

fn collect_inis(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_inis(&p, out);
        } else if p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ini")) {
            out.push(p);
        }
    }
}
