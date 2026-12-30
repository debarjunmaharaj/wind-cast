#![windows_subsystem = "windows"]
//! Standalone Wind-cast Studio process:
//! - Hosts an Apple-design HTML5/CSS/Canvas NLE UI inside a frameless Edge/Chrome app window.
//! - Streams registered media with full HTTP `Range` (`206 Partial Content`) for instant 60 fps seeking.
//! - Generates Shotcut/Kdenlive-compatible `.mlt` XML and executes `melt.exe` (with `ffmpeg` fallback).
//! - Security: binds strictly to `127.0.0.1:0`, validates a per-session 128-bit token, serves media by
//!   opaque registered ID only (no arbitrary path query reads), and shuts down when the UI closes.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wind_cast_core::config::RecordFormat;
use wind_cast_core::editor::{AudioFx, ColorGrading, Crop, Effect, MaskShape, MediaClip, ProjectPreset, Timeline, Transition};
use wind_cast_platform::{editor as p_ed, mlt as p_mlt, record as p_rec, util};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const UI_HTML: &str = include_str!("ui.html");
const CSP: &str = "default-src 'self'; media-src 'self' blob:; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; connect-src 'self'";

#[derive(Clone)]
struct MediaEntry {
    path: PathBuf,
    mime: &'static str,
    name: String,
    duration: f64,
    has_audio: bool,
    width: u32,
    height: u32,
    is_audio: bool,
}

struct SharedState {
    token: String,
    media: HashMap<String, MediaEntry>,
    next_id: u64,
    initial_ids: Vec<String>,
    last_output: Option<PathBuf>,
    last_mlt: Option<PathBuf>,
    last_ping: Instant,
    started_at: Instant,
    saw_ping: bool,
    quit: bool,
}

impl SharedState {
    fn register_file(&mut self, path: PathBuf, is_audio: bool) -> (String, MediaEntry) {
        for (id, e) in &self.media {
            if e.path == path {
                return (id.clone(), e.clone());
            }
        }
        let id = format!("m{}", self.next_id);
        self.next_id += 1;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| id.clone());
        let (duration, has_audio, width, height) = p_ed::probe_clip("", &path.to_string_lossy());
        let mime = guess_mime(&path);
        let entry = MediaEntry { path, mime, name, duration, has_audio, width, height, is_audio };
        self.media.insert(id.clone(), entry.clone());
        (id, entry)
    }
}

fn gen_token() -> String {
    let mut h1 = RandomState::new().build_hasher();
    let mut h2 = RandomState::new().build_hasher();
    h1.write_u64(std::process::id() as u64);
    h2.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
    format!("{:016x}{:016x}", h1.finish(), h2.finish())
}

fn guess_mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "mp4" | "m4v" | "mov" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" | "aac" => "audio/mp4",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        _ => "application/octet-stream",
    }
}

fn pick_dialog(title: &str, spec: PCWSTR) -> Option<PathBuf> {
    unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = windows::Win32::System::Com::CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let t = HSTRING::from(title);
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(t.as_ptr()), pszSpec: spec }]).ok()?;
        let owner = GetForegroundWindow();
        let owner_opt = (!owner.0.is_null()).then_some(owner);
        d.Show(owner_opt).ok()?;
        let s = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(util::take)?;
        Some(PathBuf::from(s))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UiProject {
    preset: String,
    format: String,
    orig_volume: f32,
    clips: Vec<UiClip>,
    audio_tracks: Vec<UiAudio>,
    texts: Vec<UiText>,
    markers: Vec<UiMarker>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UiClip {
    media_id: String,
    name: String,
    start_sec: f64,
    end_sec: f64,
    duration_sec: f64,
    track: u8,
    timeline_pos: f64,
    speed: f32,
    freeze_sec: f64,
    rotate_deg: u16,
    flip_h: bool,
    mute_audio: bool,
    volume: f32,
    fade_in: f32,
    fade_out: f32,
    audio_fx: String,
    denoise: bool,
    transition: String,
    transition_dur: f32,
    effect: String,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    gamma: f32,
    hue: f32,
    crop_top: f32,
    crop_bottom: f32,
    crop_left: f32,
    crop_right: f32,
    pip_enabled: bool,
    pip_x: f32,
    pip_y: f32,
    pip_w: f32,
    chroma_enabled: bool,
    chroma_hex: String,
    chroma_sim: f32,
    chroma_blend: f32,
    mask: String,
    stabilize: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UiAudio {
    media_id: String,
    name: String,
    start_sec: f64,
    volume: f32,
    fade_in: f32,
    fade_out: f32,
    fx: String,
    denoise: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UiText {
    text: String,
    start_sec: f64,
    end_sec: f64,
    x_frac: f32,
    y_frac: f32,
    size: u32,
    color_hex: String,
    bg_box: bool,
    is_caption: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UiMarker {
    time_sec: f64,
    label: String,
}

fn parse_fx(s: &str) -> Effect {
    Effect::ALL.iter().copied().find(|v| format!("{v:?}").eq_ignore_ascii_case(s)).unwrap_or(Effect::None)
}
fn parse_trans(s: &str) -> Transition {
    Transition::ALL.iter().copied().find(|v| format!("{v:?}").eq_ignore_ascii_case(s)).unwrap_or(Transition::None)
}
fn parse_mask(s: &str) -> MaskShape {
    MaskShape::ALL.iter().copied().find(|v| format!("{v:?}").eq_ignore_ascii_case(s)).unwrap_or(MaskShape::None)
}
fn parse_afx(s: &str) -> AudioFx {
    AudioFx::ALL.iter().copied().find(|v| format!("{v:?}").eq_ignore_ascii_case(s)).unwrap_or(AudioFx::None)
}

fn to_timeline(proj: &UiProject, media: &HashMap<String, MediaEntry>) -> Result<Timeline, String> {
    let mut tl = Timeline::default();
    tl.preset = ProjectPreset::ALL.iter().copied().find(|v| format!("{v:?}").eq_ignore_ascii_case(&proj.preset)).unwrap_or(ProjectPreset::Fhd30);
    tl.format = match proj.format.as_str() {
        "mkv" => RecordFormat::Mkv,
        "webm" => RecordFormat::Webm,
        _ => RecordFormat::Mp4,
    };
    tl.orig_volume = proj.orig_volume.clamp(0.0, 2.0);
    for (i, uc) in proj.clips.iter().enumerate() {
        let Some(m) = media.get(&uc.media_id) else {
            return Err(format!("Unknown media id: {}", uc.media_id));
        };
        let mut c = MediaClip::new((i + 1) as u64, m.path.to_string_lossy().into_owned(), uc.name.clone(), uc.duration_sec.max(0.5), m.has_audio, m.width, m.height);
        c.start_sec = uc.start_sec.max(0.0);
        c.end_sec = uc.end_sec.max(c.start_sec + 0.1).min(c.duration_sec);
        c.track = uc.track.min(1);
        c.timeline_pos = uc.timeline_pos.max(0.0);
        c.speed = uc.speed.clamp(0.25, 4.0);
        c.freeze_sec = uc.freeze_sec.max(0.0);
        c.rotate_deg = uc.rotate_deg % 360;
        c.flip_h = uc.flip_h;
        c.mute_audio = uc.mute_audio;
        c.volume = uc.volume.clamp(0.0, 2.0);
        c.fade_in = uc.fade_in.max(0.0);
        c.fade_out = uc.fade_out.max(0.0);
        c.audio_fx = parse_afx(&uc.audio_fx);
        c.denoise = uc.denoise;
        c.transition = parse_trans(&uc.transition);
        c.transition_dur = uc.transition_dur.clamp(0.15, 2.5);
        c.effect = parse_fx(&uc.effect);
        c.color = ColorGrading { brightness: uc.brightness, contrast: uc.contrast, saturation: uc.saturation, gamma: uc.gamma, hue: uc.hue };
        c.crop = Crop { top: uc.crop_top, bottom: uc.crop_bottom, left: uc.crop_left, right: uc.crop_right };
        c.pip = uc.pip_enabled.then_some((uc.pip_x, uc.pip_y, uc.pip_w));
        c.chroma = wind_cast_core::editor::ChromaKey { enabled: uc.chroma_enabled, hex: uc.chroma_hex.clone(), similarity: uc.chroma_sim, blend: uc.chroma_blend };
        c.mask = parse_mask(&uc.mask);
        c.stabilize = uc.stabilize;
        tl.clips.push(c);
    }
    for (i, ua) in proj.audio_tracks.iter().enumerate() {
        let Some(m) = media.get(&ua.media_id) else { continue };
        tl.audio_tracks.push(wind_cast_core::editor::AudioTrack {
            id: (i + 1) as u64,
            path: m.path.to_string_lossy().into_owned(),
            name: ua.name.clone(),
            start_sec: ua.start_sec.max(0.0),
            volume: ua.volume.clamp(0.0, 2.0),
            fade_in: ua.fade_in.max(0.0),
            fade_out: ua.fade_out.max(0.0),
            fx: parse_afx(&ua.fx),
            denoise: ua.denoise,
        });
    }
    for (i, t) in proj.texts.iter().enumerate() {
        tl.texts.push(wind_cast_core::editor::TextOverlay {
            id: (i + 1) as u64,
            text: t.text.clone(),
            start_sec: t.start_sec.max(0.0),
            end_sec: t.end_sec.max(t.start_sec + 0.2),
            x_frac: t.x_frac,
            y_frac: t.y_frac,
            size: t.size,
            color_hex: t.color_hex.clone(),
            bg_box: t.bg_box,
            is_caption: t.is_caption,
        });
    }
    for m in &proj.markers {
        tl.markers.push(wind_cast_core::editor::Marker { time_sec: m.time_sec.max(0.0), label: m.label.clone() });
    }
    Ok(tl)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaDto {
    id: String,
    name: String,
    duration: f64,
    has_audio: bool,
    width: u32,
    height: u32,
    is_audio: bool,
    url: String,
}

fn entry_dto(token: &str, id: &str, e: &MediaEntry) -> MediaDto {
    MediaDto {
        id: id.into(),
        name: e.name.clone(),
        duration: e.duration,
        has_audio: e.has_audio,
        width: e.width,
        height: e.height,
        is_audio: e.is_audio,
        url: format!("/api/media/{id}?t={token}"),
    }
}

fn write_resp(s: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let hdr = format!("HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nContent-Security-Policy: {CSP}\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len());
    let _ = s.write_all(hdr.as_bytes());
    let _ = s.write_all(body);
}

fn write_json<T: Serialize>(s: &mut TcpStream, status: &str, val: &T) {
    let body = serde_json::to_vec(val).unwrap_or_else(|_| b"{}".to_vec());
    write_resp(s, status, "application/json; charset=utf-8", &body);
}

fn serve_range(s: &mut TcpStream, path: &Path, mime: &str, range_hdr: Option<&str>) {
    let Ok(mut f) = std::fs::File::open(path) else {
        return write_resp(s, "404 Not Found", "text/plain", b"not found");
    };
    let Ok(meta) = f.metadata() else {
        return write_resp(s, "500 Internal Server Error", "text/plain", b"stat error");
    };
    let total = meta.len();
    let (start, end, partial) = if let Some(r) = range_hdr.and_then(|h| h.strip_prefix("bytes=")) {
        let mut sp = r.split('-');
        let a = sp.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        let b = sp.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or_else(|| (a + 4 * 1024 * 1024).min(total.saturating_sub(1)));
        let st = a.min(total.saturating_sub(1));
        let en = b.min(total.saturating_sub(1)).max(st);
        (st, en, true)
    } else {
        (0, total.saturating_sub(1), false)
    };
    let len = if total == 0 { 0 } else { end - start + 1 };
    let status = if partial { "206 Partial Content" } else { "200 OK" };
    let hdr = if partial {
        format!("HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n")
    } else {
        format!("HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n")
    };
    if s.write_all(hdr.as_bytes()).is_err() {
        return;
    }
    let _ = f.seek(SeekFrom::Start(start));
    let mut left = len;
    let mut buf = [0u8; 64 * 1024];
    while left > 0 {
        let want = (left as usize).min(buf.len());
        match f.read(&mut buf[..want]) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if s.write_all(&buf[..n]).is_err() {
                    break;
                }
                left -= n as u64;
            }
        }
    }
}

fn query_param<'a>(target: &'a str, key: &str) -> Option<&'a str> {
    let q = target.split_once('?')?.1;
    q.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == key).then_some(v)
    })
}

fn studio_out_dir() -> PathBuf {
    let d = p_rec::default_output_dir();
    let _ = std::fs::create_dir_all(&d);
    d
}

fn timestamp() -> String {
    let now = util::local_now();
    let d = wind_cast_core::date::Date::of(now);
    let m = wind_cast_core::date::minutes(now);
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", d.y, d.m, d.d, m / 60, m % 60, now.rem_euclid(60))
}

fn handle(mut stream: TcpStream, state: Arc<Mutex<SharedState>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).is_err() || req_line.is_empty() {
        return;
    }
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    let path = target.split('?').next().unwrap_or("/");

    let mut content_len = 0usize;
    let mut hdr_token = String::new();
    let mut range_hdr: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            let val = v.trim();
            match kl.as_str() {
                "content-length" => content_len = val.parse().unwrap_or(0),
                "x-windcast-token" => hdr_token = val.to_string(),
                "range" => range_hdr = Some(val.to_string()),
                _ => {}
            }
        }
    }
    if content_len > 16 * 1024 * 1024 {
        return write_resp(&mut stream, "413 Payload Too Large", "text/plain", b"too large");
    }
    let mut body = vec![0u8; content_len];
    if content_len > 0 && reader.read_exact(&mut body).is_err() {
        return;
    }

    if method == "GET" && path == "/" {
        return write_resp(&mut stream, "200 OK", "text/html; charset=utf-8", UI_HTML.as_bytes());
    }

    let tok_ok = {
        let st = state.lock().unwrap();
        let qtok = query_param(target, "t").unwrap_or("");
        hdr_token == st.token || qtok == st.token
    };
    if !tok_ok {
        return write_resp(&mut stream, "403 Forbidden", "text/plain", b"invalid token");
    }

    if let Some(id) = path.strip_prefix("/api/media/") {
        let entry = state.lock().unwrap().media.get(id).cloned();
        return match entry {
            Some(e) => serve_range(&mut stream, &e.path, e.mime, range_hdr.as_deref()),
            None => write_resp(&mut stream, "404 Not Found", "text/plain", b"unknown media"),
        };
    }

    match (method, path) {
        ("GET", "/api/info") => {
            let st = state.lock().unwrap();
            let initial: Vec<MediaDto> = st.initial_ids.iter().filter_map(|id| st.media.get(id).map(|e| entry_dto(&st.token, id, e))).collect();
            let v = serde_json::json!({
                "melt": p_mlt::find_melt().is_some(),
                "shotcut": p_mlt::find_shotcut().is_some(),
                "ffmpeg": p_rec::find_ffmpeg("").is_some(),
                "outputDir": studio_out_dir().to_string_lossy(),
                "initialMedia": initial,
            });
            write_json(&mut stream, "200 OK", &v);
        }
        ("POST", "/api/heartbeat") => {
            let mut st = state.lock().unwrap();
            st.last_ping = Instant::now();
            st.saw_ping = true;
            write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": true }));
        }
        ("POST", "/api/quit") => {
            state.lock().unwrap().quit = true;
            write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": true }));
        }
        ("POST", "/api/pick/video") => {
            let picked = pick_dialog("Import Video (*.mp4;*.mkv;*.webm;*.mov;*.avi)", w!("*.mp4;*.mkv;*.webm;*.mov;*.avi"));
            match picked {
                Some(p) => {
                    let mut st = state.lock().unwrap();
                    let (id, e) = st.register_file(p, false);
                    let dto = entry_dto(&st.token, &id, &e);
                    write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": true, "media": dto }));
                }
                None => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": false })),
            }
        }
        ("POST", "/api/pick/audio") => {
            let picked = pick_dialog("Import Audio (*.mp3;*.wav;*.m4a;*.aac;*.ogg;*.flac)", w!("*.mp3;*.wav;*.m4a;*.aac;*.ogg;*.flac"));
            match picked {
                Some(p) => {
                    let mut st = state.lock().unwrap();
                    let (id, e) = st.register_file(p, true);
                    let dto = entry_dto(&st.token, &id, &e);
                    write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": true, "media": dto }));
                }
                None => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": false })),
            }
        }
        ("POST", "/api/pick/srt") => {
            let picked = pick_dialog("Import Subtitles (*.srt)", w!("*.srt"));
            match picked.and_then(|p| {
                let text = std::fs::read_to_string(&p).ok()?;
                let name = p.file_name()?.to_string_lossy().into_owned();
                Some((text, name))
            }) {
                Some((text, name)) => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": true, "text": text, "name": name })),
                None => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": false })),
            }
        }
        ("POST", "/api/preview-mlt") => {
            let Ok(proj) = serde_json::from_slice::<UiProject>(&body) else {
                return write_json(&mut stream, "400 Bad Request", &serde_json::json!({ "ok": false, "error": "Invalid project JSON" }));
            };
            let res = {
                let mut st = state.lock().unwrap();
                to_timeline(&proj, &st.media).and_then(|tl| {
                    let mlt_p = std::env::temp_dir().join("wind-cast-studio-preview.mlt");
                    p_mlt::save_mlt_file(&tl, &mlt_p)?;
                    st.last_mlt = Some(mlt_p.clone());
                    p_mlt::preview_mlt(&mlt_p)
                })
            };
            match res {
                Ok(()) => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": true })),
                Err(e) => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": false, "error": e })),
            }
        }
        ("POST", "/api/open-shotcut") => {
            let Ok(proj) = serde_json::from_slice::<UiProject>(&body) else {
                return write_json(&mut stream, "400 Bad Request", &serde_json::json!({ "ok": false, "error": "Invalid project JSON" }));
            };
            let res = {
                let mut st = state.lock().unwrap();
                to_timeline(&proj, &st.media).and_then(|tl| {
                    let mlt_p = studio_out_dir().join(format!("wind-cast-project-{}.mlt", timestamp()));
                    p_mlt::save_mlt_file(&tl, &mlt_p)?;
                    st.last_mlt = Some(mlt_p.clone());
                    p_mlt::open_in_shotcut(&mlt_p).map(|()| mlt_p.to_string_lossy().into_owned())
                })
            };
            match res {
                Ok(p) => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": true, "path": p })),
                Err(e) => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": false, "error": e })),
            }
        }
        ("POST", "/api/save-mlt") => {
            let Ok(proj) = serde_json::from_slice::<UiProject>(&body) else {
                return write_json(&mut stream, "400 Bad Request", &serde_json::json!({ "ok": false, "error": "Invalid project JSON" }));
            };
            let res = {
                let mut st = state.lock().unwrap();
                to_timeline(&proj, &st.media).and_then(|tl| {
                    let mlt_p = studio_out_dir().join(format!("wind-cast-project-{}.mlt", timestamp()));
                    p_mlt::save_mlt_file(&tl, &mlt_p)?;
                    st.last_mlt = Some(mlt_p.clone());
                    st.last_output = Some(mlt_p.clone());
                    Ok(mlt_p.to_string_lossy().into_owned())
                })
            };
            match res {
                Ok(p) => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": true, "path": p })),
                Err(e) => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": false, "error": e })),
            }
        }
        ("POST", "/api/export") => {
            let Ok(proj) = serde_json::from_slice::<UiProject>(&body) else {
                return write_json(&mut stream, "400 Bad Request", &serde_json::json!({ "ok": false, "error": "Invalid project JSON" }));
            };
            let (tl_res, engine) = {
                let st = state.lock().unwrap();
                let eng = if p_mlt::find_melt().is_some() { "MLT 7.43" } else { "ffmpeg" };
                (to_timeline(&proj, &st.media), eng)
            };
            let res = tl_res.and_then(|tl| {
                let ext = match tl.format {
                    RecordFormat::Mp4 => "mp4",
                    RecordFormat::Mkv => "mkv",
                    RecordFormat::Webm => "webm",
                };
                let stamp = timestamp();
                let out_dir = studio_out_dir();
                let mlt_p = out_dir.join(format!("wind-cast-edit-{stamp}.mlt"));
                let out_p = out_dir.join(format!("wind-cast-edit-{stamp}.{ext}"));
                let saved = p_mlt::export_mlt("", &tl, &mlt_p, &out_p.to_string_lossy())?;
                state.lock().unwrap().last_output = Some(saved.clone());
                Ok(saved.to_string_lossy().into_owned())
            });
            match res {
                Ok(out) => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": true, "output": out, "engine": engine })),
                Err(e) => write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": false, "error": e })),
            }
        }
        ("POST", "/api/reveal") => {
            if let Some(p) = state.lock().unwrap().last_output.clone() {
                util::reveal(&p.to_string_lossy());
            }
            write_json(&mut stream, "200 OK", &serde_json::json!({ "ok": true }));
        }
        _ => write_resp(&mut stream, "404 Not Found", "text/plain", b"not found"),
    }
}

fn launch_app_window(url: &str) {
    let candidates = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    ];
    for exe in candidates {
        if Path::new(exe).is_file() {
            let ok = Command::new(exe)
                .args([&format!("--app={url}"), "--window-size=1440,900", "--start-maximized", "--disable-features=TranslateUI"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok();
            if ok {
                return;
            }
        }
    }
    util::open(url);
}

fn main() {
    let token = gen_token();
    let listener = match TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l,
        Err(_) => return,
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let _ = listener.set_nonblocking(true);

    let mut initial = SharedState {
        token: token.clone(),
        media: HashMap::new(),
        next_id: 1,
        initial_ids: Vec::new(),
        last_output: None,
        last_mlt: None,
        last_ping: Instant::now(),
        started_at: Instant::now(),
        saw_ping: false,
        quit: false,
    };
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--open" && i + 1 < args.len() {
            let p = PathBuf::from(&args[i + 1]);
            if p.is_file() {
                let (id, _) = initial.register_file(p, false);
                initial.initial_ids.push(id);
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    let headless = args.iter().any(|a| a == "--headless");
    let state = Arc::new(Mutex::new(initial));
    let url = format!("http://127.0.0.1:{port}/#t={token}");
    if !headless {
        launch_app_window(&url);
    }

    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let st = state.clone();
                std::thread::spawn(move || handle(stream, st));
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => break,
        }
        let st = state.lock().unwrap();
        if st.quit || (st.saw_ping && st.last_ping.elapsed() > Duration::from_secs(45)) || (!st.saw_ping && st.started_at.elapsed() > Duration::from_secs(90)) {
            break;
        }
    }
}
