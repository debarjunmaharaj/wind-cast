//! Platform runner for Wind-cast Studio: probes media, runs a persistent `ffmpeg -re` BGRA
//! streaming pipe paired with synced `ffplay -nodisp` audio (`StudioPlayer`), provides a single
//! coalesced scrubber worker (`Scrubber`), launches fullscreen `ffplay`, and exports via `ffmpeg`.
use crate::image::Pixels;
use crate::record::find_ffmpeg;
use std::io::{BufReader, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;
use wind_cast_core::editor::{build_ffmpeg_args, Timeline};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

pub const PREVIEW_W: u32 = 640;
pub const PREVIEW_H: u32 = 360;
pub const PREVIEW_FPS: u32 = 24;

/// Parse `Duration: HH:MM:SS.xx`, whether an `Audio:` stream exists, and video `WxH` from `ffmpeg -i`.
pub fn parse_probe_stderr(stderr: &str) -> (f64, bool, u32, u32) {
    let mut dur = 5.0;
    let mut vw = 1280u32;
    let mut vh = 720u32;
    for line in stderr.lines() {
        if let Some(pos) = line.find("Duration:") {
            let rest = line[pos + 9..].trim();
            if let Some(tok) = rest.split([',', ' ']).next() {
                let mut parts = tok.split(':');
                if let (Some(h), Some(m), Some(s)) = (parts.next(), parts.next(), parts.next()) {
                    if let (Ok(h), Ok(m), Ok(s)) = (h.parse::<f64>(), m.parse::<f64>(), s.parse::<f64>()) {
                        let total = h * 3600.0 + m * 60.0 + s;
                        if total > 0.1 {
                            dur = total;
                        }
                    }
                }
            }
        }
        if line.contains("Stream #") && line.contains("Video:") {
            for tok in line.split([',', ' ']) {
                if let Some((a, b)) = tok.split_once('x') {
                    if let (Ok(w), Ok(h)) = (a.parse::<u32>(), b.parse::<u32>()) {
                        if (64..=8192).contains(&w) && (64..=8192).contains(&h) {
                            vw = w;
                            vh = h;
                            break;
                        }
                    }
                }
            }
        }
    }
    let has_audio = stderr.lines().any(|l| l.contains("Stream #") && l.contains("Audio:"));
    (dur, has_audio, vw, vh)
}

/// Probe clip `(duration_sec, has_audio, width, height)` using `ffmpeg -i`.
pub fn probe_clip(custom_ffmpeg: &str, path: &str) -> (f64, bool, u32, u32) {
    let Some(ffmpeg) = find_ffmpeg(custom_ffmpeg) else {
        return (5.0, true, 1280, 720);
    };
    let Ok(out) = Command::new(ffmpeg)
        .args(["-hide_banner", "-i", path])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
    else {
        return (5.0, true, 1280, 720);
    };
    parse_probe_stderr(&String::from_utf8_lossy(&out.stderr))
}

fn find_ffplay(custom_ffmpeg: &str) -> Option<PathBuf> {
    let ff = find_ffmpeg(custom_ffmpeg)?;
    let beside = ff.parent().map(|p| p.join("ffplay.exe")).filter(|p| p.is_file());
    if beside.is_some() {
        return beside;
    }
    if Path::new("ffplay").is_file() {
        return Some(PathBuf::from("ffplay"));
    }
    Some(PathBuf::from("ffplay"))
}

/// Extract a single raw BGRA preview frame directly to memory (zero temp files).
pub fn extract_frame(custom_ffmpeg: &str, path: &str, sec: f64, vf: &str, w: u32, h: u32) -> Option<Pixels> {
    let ffmpeg = find_ffmpeg(custom_ffmpeg)?;
    let (ew, eh) = ((w.max(64) & !1), (h.max(36) & !1));
    let out = Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{:.3}", sec.max(0.0)),
            "-i",
            path,
            "-frames:v",
            "1",
            "-vf",
            vf,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgra",
            "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
        .ok()?;
    let need = (ew * eh * 4) as usize;
    if !out.status.success() || out.stdout.len() < need {
        return None;
    }
    Some(Pixels { w: ew, h: eh, bgra: out.stdout[..need].to_vec() })
}

/// Persistent real-time A/V preview player:
/// - ONE `ffmpeg -re` decoder streaming `640×360 @ 24 fps` raw BGRA frames into a latest-frame mailbox.
/// - ONE `ffplay -nodisp` process playing synced audio at matching `atempo` & volume.
/// Both children are terminated cleanly on `stop()` and `Drop`.
pub struct StudioPlayer {
    video: Option<Child>,
    audio: Option<Child>,
    stop: Arc<AtomicBool>,
    frame: Arc<Mutex<Option<Pixels>>>,
    dirty: Arc<AtomicBool>,
    pub started_at: Instant,
    pub start_timeline_sec: f64,
    pub clip_end_timeline_sec: f64,
    pub clip_idx: usize,
}

#[allow(clippy::too_many_arguments)]
impl StudioPlayer {
    pub fn start(
        custom_ffmpeg: &str,
        clip_path: &str,
        src_start_sec: f64,
        src_dur_sec: f64,
        vf: &str,
        audio: Option<(&str, f64, f64, u32, &str)>,
        clip_idx: usize,
        start_timeline_sec: f64,
        clip_end_timeline_sec: f64,
        on_frame: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, String> {
        let ffmpeg = find_ffmpeg(custom_ffmpeg).ok_or_else(|| "ffmpeg not found".to_string())?;
        let mut vcmd = Command::new(&ffmpeg);
        vcmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{:.3}", src_start_sec.max(0.0)),
            "-re",
            "-i",
            clip_path,
            "-t",
            &format!("{:.3}", src_dur_sec.max(0.1)),
            "-vf",
            vf,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgra",
            "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0);

        let mut video = vcmd.spawn().map_err(|e| format!("Preview decoder failed: {e}"))?;
        let stdout = video.stdout.take().ok_or_else(|| "Missing ffmpeg stdout".to_string())?;

        let audio_child = if let Some((apath, astart, adur, vol, atempo)) = audio {
            if let Some(ffplay) = find_ffplay(custom_ffmpeg) {
                let mut acmd = Command::new(ffplay);
                acmd.args([
                    "-nodisp",
                    "-autoexit",
                    "-loglevel",
                    "error",
                    "-ss",
                    &format!("{:.3}", astart.max(0.0)),
                    "-t",
                    &format!("{:.3}", adur.max(0.1)),
                    "-volume",
                    &vol.clamp(0, 100).to_string(),
                ]);
                if !atempo.is_empty() && atempo != "atempo=1.000" {
                    acmd.args(["-af", atempo]);
                }
                acmd.arg(apath)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NO_WINDOW.0);
                acmd.spawn().ok()
            } else {
                None
            }
        } else {
            None
        };

        let stop = Arc::new(AtomicBool::new(false));
        let frame = Arc::new(Mutex::new(None));
        let dirty = Arc::new(AtomicBool::new(false));

        let stop_r = stop.clone();
        let frame_r = frame.clone();
        let dirty_r = dirty.clone();
        std::thread::Builder::new()
            .name("studio-pipe".into())
            .spawn(move || {
                let size = (PREVIEW_W * PREVIEW_H * 4) as usize;
                let mut reader = BufReader::with_capacity(size, stdout);
                let mut buf = vec![0u8; size];
                while !stop_r.load(Ordering::Relaxed) {
                    if reader.read_exact(&mut buf).is_err() {
                        break;
                    }
                    if stop_r.load(Ordering::Relaxed) {
                        break;
                    }
                    if let Ok(mut slot) = frame_r.lock() {
                        *slot = Some(Pixels { w: PREVIEW_W, h: PREVIEW_H, bgra: buf.clone() });
                    }
                    if !dirty_r.swap(true, Ordering::AcqRel) {
                        on_frame();
                    }
                }
            })
            .ok();

        Ok(Self {
            video: Some(video),
            audio: audio_child,
            stop,
            frame,
            dirty,
            started_at: Instant::now(),
            start_timeline_sec,
            clip_end_timeline_sec,
            clip_idx,
        })
    }

    /// Wall-clock timeline position clamped to the active clip's end.
    pub fn position(&self) -> f64 {
        (self.start_timeline_sec + self.started_at.elapsed().as_secs_f64()).min(self.clip_end_timeline_sec)
    }

    /// Pop the latest decoded frame (if newer than the last painted frame).
    pub fn take_frame(&self) -> Option<Pixels> {
        self.dirty.store(false, Ordering::Release);
        self.frame.lock().ok()?.take()
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(mut c) = self.video.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if let Some(mut c) = self.audio.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for StudioPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

struct ScrubReq {
    custom_ffmpeg: String,
    path: String,
    sec: f64,
    vf: String,
}

/// Single-threaded coalesced thumbnail scrubber: skips intermediate scrub positions so dragging never lags.
pub struct Scrubber {
    req: Arc<(Mutex<Option<ScrubReq>>, Condvar)>,
}

impl Scrubber {
    pub fn new(on_done: Arc<dyn Fn(Pixels) + Send + Sync>) -> Self {
        let pair: Arc<(Mutex<Option<ScrubReq>>, Condvar)> = Arc::new((Mutex::new(None), Condvar::new()));
        let bg = pair.clone();
        std::thread::Builder::new()
            .name("studio-scrub".into())
            .spawn(move || loop {
                let r = {
                    let (lock, cv) = &*bg;
                    let mut g = lock.lock().unwrap();
                    while g.is_none() {
                        g = cv.wait(g).unwrap();
                    }
                    g.take().unwrap()
                };
                if let Some(px) = extract_frame(&r.custom_ffmpeg, &r.path, r.sec, &r.vf, PREVIEW_W, PREVIEW_H) {
                    // Only report if no newer scrub position already superseded this one.
                    let newer = bg.0.lock().is_ok_and(|g| g.is_some());
                    if !newer {
                        on_done(px);
                    }
                }
            })
            .ok();
        Self { req: pair }
    }

    pub fn request(&self, custom_ffmpeg: String, path: String, sec: f64, vf: String) {
        let (lock, cv) = &*self.req;
        if let Ok(mut g) = lock.lock() {
            *g = Some(ScrubReq { custom_ffmpeg, path, sec, vf });
            cv.notify_one();
        }
    }
}

/// Launch `ffplay` for real A/V preview (or borderless fullscreen playback with `-fs`).
pub fn play_ffplay(custom_ffmpeg: &str, path: &str, start_sec: f64, fullscreen: bool) -> Result<(), String> {
    let ffplay = find_ffplay(custom_ffmpeg).ok_or_else(|| "ffplay not found next to ffmpeg".to_string())?;
    let mut cmd = Command::new(ffplay);
    cmd.args(["-loglevel", "error", "-autoexit", "-window_title", "Wind-cast Studio Preview", "-ss", &format!("{:.2}", start_sec.max(0.0))]);
    if fullscreen {
        cmd.arg("-fs");
    }
    cmd.arg(path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("Failed to start ffplay: {e}"))?;
    Ok(())
}

/// Render `tl` to `output` using `ffmpeg` and return the saved path or the stderr reason.
pub fn export(custom_ffmpeg: &str, tl: &Timeline, output: &str) -> Result<PathBuf, String> {
    let ffmpeg = find_ffmpeg(custom_ffmpeg)
        .ok_or_else(|| "ffmpeg not found. Set path in Settings → General or install: winget install Gyan.FFmpeg".to_string())?;
    let args = build_ffmpeg_args(tl, output)?;
    let out_path = PathBuf::from(output);
    if let Some(parent) = out_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let out = Command::new(ffmpeg)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
        .map_err(|e| format!("Failed to start ffmpeg: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let first = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("ffmpeg export failed");
        return Err(first.trim().to_string());
    }
    Ok(out_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_player_streams_multiple_live_frames_and_stops_cleanly() {
        let Some(ff) = find_ffmpeg("") else { return };
        let tmp = std::env::temp_dir().join("wind-cast-player-test.mp4");
        let gen = Command::new(&ff)
            .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=duration=2:size=320x180:rate=24", "-c:v", "libx264", "-pix_fmt", "yuv420p"])
            .arg(&tmp)
            .creation_flags(CREATE_NO_WINDOW.0)
            .status()
            .unwrap();
        assert!(gen.success());

        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let cb_count = count.clone();
        let vf = "scale=640:360:force_original_aspect_ratio=decrease,pad=640:360:(ow-iw)/2:(oh-ih)/2,fps=24";
        let mut player = StudioPlayer::start("", &tmp.to_string_lossy(), 0.0, 1.5, vf, None, 0, 0.0, 1.5, Arc::new(move || {
            cb_count.fetch_add(1, Ordering::Relaxed);
        }))
        .unwrap();

        let mut received = 0usize;
        let deadline = Instant::now() + std::time::Duration::from_millis(1200);
        while Instant::now() < deadline && received < 5 {
            if let Some(px) = player.take_frame() {
                assert_eq!((px.w, px.h, px.bgra.len()), (PREVIEW_W, PREVIEW_H, (PREVIEW_W * PREVIEW_H * 4) as usize));
                received += 1;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let pos = player.position();
        player.stop();
        let _ = std::fs::remove_file(&tmp);
        assert!(received >= 3, "expected smooth live frames, got {received} (cb={})", count.load(Ordering::Relaxed));
        assert!(pos > 0.2, "expected advancing wall-clock position, got {pos}");
    }
}
