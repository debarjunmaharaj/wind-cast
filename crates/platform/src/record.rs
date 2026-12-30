//! Native screen recording powered by `ffmpeg` (`gdigrab` → H.264 MP4).
//! Writes to `%USERPROFILE%\Videos\wind-cast\wind-cast-YYYYMMDD-HHMMSS.mp4`.
//! Finalizes MP4 cleanly by writing `q\n` to ffmpeg's stdin.
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Instant;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

pub struct Recorder {
    child: Child,
    pub path: PathBuf,
    pub started: Instant,
}

pub fn output_dir() -> PathBuf {
    let base = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Videos").join("wind-cast")
}

/// Find `ffmpeg.exe` on `PATH` (or common WinGet package location).
pub fn find_ffmpeg() -> Option<PathBuf> {
    let probe = Command::new("ffmpeg").arg("-version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).status();
    if probe.is_ok_and(|s| s.success()) {
        return Some(PathBuf::from("ffmpeg"));
    }
    None
}

impl Recorder {
    pub fn start(x: i32, y: i32, w: i32, h: i32, stamp: &str) -> Result<Recorder, String> {
        let ffmpeg = find_ffmpeg().ok_or_else(|| "ffmpeg not found. Install via: winget install Gyan.FFmpeg".to_string())?;
        let dir = output_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("wind-cast-{stamp}.mp4"));
        // H.264 yuv420p requires even width/height.
        let ew = (w.max(2) & !1).to_string();
        let eh = (h.max(2) & !1).to_string();
        let child = Command::new(ffmpeg)
            .args([
                "-y",
                "-f",
                "gdigrab",
                "-framerate",
                "30",
                "-offset_x",
                &x.to_string(),
                "-offset_y",
                &y.to_string(),
                "-video_size",
                &format!("{ew}x{eh}"),
                "-draw_mouse",
                "1",
                "-i",
                "desktop",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(Recorder { child, path, started: Instant::now() })
    }

    pub fn elapsed_secs(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// Gracefully flush and close the MP4 container.
    pub fn stop(mut self) -> PathBuf {
        if let Some(mut stdin) = self.child.stdin.take() {
            let _ = stdin.write_all(b"q\n");
            let _ = stdin.flush();
        }
        for _ in 0..40 {
            if let Ok(Some(_)) = self.child.try_wait() {
                return self.path;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.path
    }
}
