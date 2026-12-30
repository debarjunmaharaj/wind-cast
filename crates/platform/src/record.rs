//! Native screen recording powered by `ffmpeg` (`gdigrab` + optional DirectShow audio).
//! Auto-discovers `ffmpeg.exe` across PATH, WinGet Links/Packages, Chocolatey, Scoop, and custom paths.
//! Captures stderr on failure and verifies ffmpeg stays alive before reporting recording started.
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use wind_cast_core::config::{RecordAudio, RecordFormat, RecordQuality, Recording};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

pub struct Recorder {
    child: Child,
    pub path: PathBuf,
    pub started: Instant,
    pub has_audio: bool,
    pub audio_name: Option<String>,
    log_path: PathBuf,
}

pub fn default_output_dir() -> PathBuf {
    let base = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Videos").join("wind-cast")
}

pub fn output_dir(cfg: &Recording) -> PathBuf {
    let d = cfg.dir.trim();
    if d.is_empty() {
        default_output_dir()
    } else {
        PathBuf::from(d)
    }
}

/// Find `ffmpeg.exe` reliably even when launched from Explorer/Startup with a trimmed PATH.
pub fn find_ffmpeg(custom: &str) -> Option<PathBuf> {
    let c = custom.trim();
    if !c.is_empty() && Path::new(c).is_file() {
        return Some(PathBuf::from(c));
    }
    if Command::new("ffmpeg")
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .status()
        .is_ok_and(|s| s.success())
    {
        return Some(PathBuf::from("ffmpeg"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let link = local.join(r"Microsoft\WinGet\Links\ffmpeg.exe");
        if link.is_file() {
            return Some(link);
        }
        let pkgs = local.join(r"Microsoft\WinGet\Packages");
        if let Ok(rd) = std::fs::read_dir(pkgs) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if name.contains("ffmpeg") {
                    if let Some(found) = find_named_exe(&e.path(), "ffmpeg.exe", 3) {
                        return Some(found);
                    }
                }
            }
        }
    }
    let mut fixed = vec![PathBuf::from(r"C:\ffmpeg\bin\ffmpeg.exe")];
    if let Some(u) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        fixed.push(u.join(r"scoop\shims\ffmpeg.exe"));
        fixed.push(u.join(r"scoop\apps\ffmpeg\current\bin\ffmpeg.exe"));
    }
    if let Some(ch) = std::env::var_os("ChocolateyInstall").map(PathBuf::from) {
        fixed.push(ch.join(r"bin\ffmpeg.exe"));
    }
    fixed.into_iter().find(|p| p.is_file())
}

/// Discover DirectShow audio capture devices (e.g. `"Microphone (Realtek(R) Audio)"`).
pub fn list_audio_devices(custom_ffmpeg: &str) -> Vec<String> {
    let Some(ffmpeg) = find_ffmpeg(custom_ffmpeg) else { return vec![] };
    let Ok(out) = Command::new(ffmpeg)
        .args(["-hide_banner", "-list_devices", "true", "-f", "dshow", "-i", "dummy"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
    else {
        return vec![];
    };
    let text = String::from_utf8_lossy(&out.stderr);
    text.lines()
        .filter(|l| l.contains("(audio)"))
        .filter_map(|l| {
            let start = l.find('"')? + 1;
            let rest = &l[start..];
            let end = rest.find('"')?;
            Some(rest[..end].to_string())
        })
        .collect()
}

fn find_named_exe(dir: &Path, target: &str, depth: u8) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let rd = std::fs::read_dir(dir).ok()?;
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(target)) {
            return Some(p);
        } else if p.is_dir() {
            if let Some(found) = find_named_exe(&p, target, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn format_ext(f: RecordFormat) -> &'static str {
    match f {
        RecordFormat::Mp4 => "mp4",
        RecordFormat::Mkv => "mkv",
        RecordFormat::Webm => "webm",
    }
}

impl Recorder {
    pub fn start(cfg: &Recording, x: i32, y: i32, w: i32, h: i32, stamp: &str) -> Result<Recorder, String> {
        let ffmpeg = find_ffmpeg(&cfg.ffmpeg_path).ok_or_else(|| "ffmpeg not found. Set path in Settings → General or install: winget install Gyan.FFmpeg".to_string())?;
        let dir = output_dir(cfg);
        std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create folder {}: {e}", dir.display()))?;
        let path = dir.join(format!("wind-cast-{stamp}.{}", format_ext(cfg.format)));
        let log_path = std::env::temp_dir().join("wind-cast-rec.log");
        let log_file = std::fs::File::create(&log_path).map_err(|e| format!("Cannot open log: {e}"))?;

        let fps = cfg.fps.clamp(10, 60).to_string();
        // H.264 yuv420p requires even width & height.
        let ew = (w.max(2) & !1).to_string();
        let eh = (h.max(2) & !1).to_string();
        // Crisp desktop text/UI quality presets (no more blurry ultrafast CRF 26).
        let (preset, crf) = match cfg.quality {
            RecordQuality::Fast => ("superfast", "21"),
            RecordQuality::Balanced => ("veryfast", "18"),
            RecordQuality::High => ("fast", "15"),
        };

        let audio_name = match cfg.audio {
            RecordAudio::Off => None,
            RecordAudio::Mic => {
                let explicit = cfg.audio_device.trim();
                if !explicit.is_empty() {
                    Some(explicit.to_string())
                } else {
                    list_audio_devices(&cfg.ffmpeg_path).into_iter().next()
                }
            }
        };

        let mut cmd = Command::new(ffmpeg);
        cmd.args([
            "-y",
            "-loglevel",
            "error",
            "-thread_queue_size",
            "512",
            "-f",
            "gdigrab",
            "-framerate",
            &fps,
            "-offset_x",
            &x.to_string(),
            "-offset_y",
            &y.to_string(),
            "-video_size",
            &format!("{ew}x{eh}"),
            "-draw_mouse",
            if cfg.cursor { "1" } else { "0" },
            "-i",
            "desktop",
        ]);

        if let Some(dev) = &audio_name {
            cmd.args(["-thread_queue_size", "512", "-f", "dshow", "-i", &format!("audio={dev}")]);
        }

        match cfg.format {
            RecordFormat::Webm => {
                cmd.args(["-c:v", "libvpx", "-deadline", "realtime", "-cpu-used", "5", "-crf", crf, "-b:v", "0", "-pix_fmt", "yuv420p"]);
                if audio_name.is_some() {
                    cmd.args(["-c:a", "libopus", "-b:a", "128k"]);
                }
            }
            RecordFormat::Mp4 => {
                cmd.args([
                    "-c:v",
                    "libx264",
                    "-preset",
                    preset,
                    "-crf",
                    crf,
                    "-pix_fmt",
                    "yuv420p",
                    "-color_range",
                    "tv",
                    "-movflags",
                    "+faststart",
                ]);
                if audio_name.is_some() {
                    cmd.args(["-c:a", "aac", "-b:a", "192k", "-ar", "48000"]);
                }
            }
            RecordFormat::Mkv => {
                cmd.args(["-c:v", "libx264", "-preset", preset, "-crf", crf, "-pix_fmt", "yuv420p"]);
                if audio_name.is_some() {
                    cmd.args(["-c:a", "aac", "-b:a", "192k", "-ar", "48000"]);
                }
            }
        }
        let mut child = cmd
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::from(log_file))
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .map_err(|e| format!("Failed to start ffmpeg: {e}"))?;

        // Give ffmpeg a moment to catch immediate gdigrab / dshow / encoder errors.
        std::thread::sleep(Duration::from_millis(180));
        if let Ok(Some(status)) = child.try_wait() {
            let err = std::fs::read_to_string(&log_path).unwrap_or_default();
            let first = err.lines().find(|l| !l.trim().is_empty()).unwrap_or("ffmpeg exited immediately");
            return Err(format!("Code {}: {}", status.code().unwrap_or(-1), first.trim()));
        }

        let has_audio = audio_name.is_some();
        Ok(Recorder { child, path, started: Instant::now(), has_audio, audio_name, log_path })
    }

    /// Gracefully flush and close the output container.
    pub fn stop(mut self) -> PathBuf {
        if let Some(mut stdin) = self.child.stdin.take() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }
        for _ in 0..50 {
            if let Ok(Some(_)) = self.child.try_wait() {
                let _ = std::fs::remove_file(&self.log_path);
                return self.path;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.log_path);
        self.path
    }
}
