//! Wind-cast Studio core NLE engine (pure Rust, zero OS dependencies).
//! Supports multi-track V1/V2 + PiP/overlay, multi-track audio, transitions (`xfade`),
//! effects/filters, color grading, speed/time remapping (0.25x–4x), freeze frames, keyframes,
//! crop/rotate/flip, chroma key, masking, stabilization (`deshake`), text/titles/captions (SRT),
//! markers/chapters, edit modes (Normal/Ripple/Roll/Slip/Slide/Insert/Overwrite), snap-to-grid,
//! undo/redo, copy/paste/duplicate, presets, and real `ffmpeg` filter_complex generation.
use crate::config::RecordFormat;
use serde::{Deserialize, Serialize};

macro_rules! studio_enum {
    ($(#[$m:meta])* $n:ident { $($v:ident $label:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n {
            pub const ALL: &'static [$n] = &[$($n::$v),+];
            pub fn label(self) -> &'static str {
                match self { $($n::$v => $label),+ }
            }
        }
    };
}

studio_enum!(ProjectPreset {
    Fhd30 "1080p 30",
    Fhd60 "1080p 60",
    Hd30 "720p 30",
    Vertical "9:16 30",
    Square "1:1 30",
    Uhd30 "4K 30",
});

impl ProjectPreset {
    pub fn spec(self) -> (u32, u32, u32) {
        match self {
            ProjectPreset::Fhd30 => (1920, 1080, 30),
            ProjectPreset::Fhd60 => (1920, 1080, 60),
            ProjectPreset::Hd30 => (1280, 720, 30),
            ProjectPreset::Vertical => (1080, 1920, 30),
            ProjectPreset::Square => (1080, 1080, 30),
            ProjectPreset::Uhd30 => (3840, 2160, 30),
        }
    }
}

studio_enum!(Transition {
    None "None",
    Crossfade "Crossfade",
    FadeBlack "Fade Black",
    SlideLeft "Slide Left",
    WipeRight "Wipe Right",
});

impl Transition {
    pub fn xfade_name(self) -> Option<&'static str> {
        match self {
            Transition::None => None,
            Transition::Crossfade => Some("fade"),
            Transition::FadeBlack => Some("fadeblack"),
            Transition::SlideLeft => Some("slideleft"),
            Transition::WipeRight => Some("wiperight"),
        }
    }
}

studio_enum!(Effect {
    None "None",
    Grayscale "B&W",
    Sepia "Sepia",
    Invert "Invert",
    Blur "Blur",
    Sharpen "Sharpen",
    Vignette "Vignette",
    Warm "Warm",
    Cool "Cool",
    Vintage "Vintage",
});

studio_enum!(MaskShape {
    None "None",
    Circle "Circle",
    Rounded "Rounded",
    Letterbox "Letterbox",
});

studio_enum!(AudioFx {
    None "None",
    BassBoost "Bass+",
    Treble "Treble+",
    Echo "Echo",
    Radio "Radio",
    Compress "Compress",
});

studio_enum!(EditMode {
    Normal "Select",
    Ripple "Ripple",
    Roll "Roll",
    Slip "Slip",
    Slide "Slide",
    Insert "Insert",
    Overwrite "Overwrite",
});

studio_enum!(StudioTab {
    Media "Media",
    Color "Color",
    Effects "FX",
    Text "Text",
    Audio "Audio",
    Export "Export",
});

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColorGrading {
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub gamma: f32,
    pub hue: f32,
}

impl Default for ColorGrading {
    fn default() -> Self {
        Self { brightness: 0.0, contrast: 1.0, saturation: 1.0, gamma: 1.0, hue: 0.0 }
    }
}

impl ColorGrading {
    pub fn is_default(self) -> bool {
        self.brightness.abs() < 0.005
            && (self.contrast - 1.0).abs() < 0.005
            && (self.saturation - 1.0).abs() < 0.005
            && (self.gamma - 1.0).abs() < 0.005
            && self.hue.abs() < 0.5
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

impl Crop {
    pub fn is_default(self) -> bool {
        self.top < 0.005 && self.bottom < 0.005 && self.left < 0.005 && self.right < 0.005
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChromaKey {
    pub enabled: bool,
    pub hex: String,
    pub similarity: f32,
    pub blend: f32,
}

impl Default for ChromaKey {
    fn default() -> Self {
        Self { enabled: false, hex: "#00ff00".into(), similarity: 0.25, blend: 0.08 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    /// Position inside the clip (`0.0..=1.0`).
    pub time_frac: f32,
    pub x_off: f32,
    pub y_off: f32,
    pub scale: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MediaClip {
    pub id: u64,
    pub path: String,
    pub name: String,
    pub start_sec: f64,
    pub end_sec: f64,
    pub duration_sec: f64,
    /// Track index (`0 = V1 Base`, `1 = V2 Overlay/PiP`).
    pub track: u8,
    /// Explicit start position on the timeline in seconds.
    pub timeline_pos: f64,
    pub speed: f32,
    /// Optional freeze frame duration added at the end of the clip.
    pub freeze_sec: f64,
    pub rotate_deg: u16,
    pub flip_h: bool,
    pub mute_audio: bool,
    pub has_audio: bool,
    pub volume: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub audio_fx: AudioFx,
    pub denoise: bool,
    pub transition: Transition,
    pub transition_dur: f32,
    pub effect: Effect,
    pub color: ColorGrading,
    pub crop: Crop,
    /// Picture-in-picture placement `(x_frac, y_frac, width_frac)`.
    pub pip: Option<(f32, f32, f32)>,
    pub chroma: ChromaKey,
    pub mask: MaskShape,
    pub stabilize: bool,
    pub keyframes: Vec<Keyframe>,
    pub src_w: u32,
    pub src_h: u32,
}

impl MediaClip {
    pub fn new(id: u64, path: String, name: String, duration_sec: f64, has_audio: bool, src_w: u32, src_h: u32) -> Self {
        let d = duration_sec.max(0.5);
        Self {
            id,
            path,
            name,
            start_sec: 0.0,
            end_sec: d,
            duration_sec: d,
            track: 0,
            timeline_pos: 0.0,
            speed: 1.0,
            freeze_sec: 0.0,
            rotate_deg: 0,
            flip_h: false,
            mute_audio: false,
            has_audio,
            volume: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            audio_fx: AudioFx::None,
            denoise: false,
            transition: Transition::None,
            transition_dur: 0.6,
            effect: Effect::None,
            color: ColorGrading::default(),
            crop: Crop::default(),
            pip: None,
            chroma: ChromaKey::default(),
            mask: MaskShape::None,
            stabilize: false,
            keyframes: vec![],
            src_w: src_w.max(2),
            src_h: src_h.max(2),
        }
    }
    /// Effective timeline length after trim, speed scaling, and freeze tail.
    pub fn effective_len(&self) -> f64 {
        ((self.end_sec - self.start_sec).max(0.1)) / (self.speed.clamp(0.25, 4.0) as f64) + self.freeze_sec.max(0.0)
    }
    pub fn timeline_end(&self) -> f64 {
        self.timeline_pos + self.effective_len()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioTrack {
    pub id: u64,
    pub path: String,
    pub name: String,
    pub start_sec: f64,
    pub volume: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub fx: AudioFx,
    pub denoise: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextOverlay {
    pub id: u64,
    pub text: String,
    pub start_sec: f64,
    pub end_sec: f64,
    pub x_frac: f32,
    pub y_frac: f32,
    pub size: u32,
    pub color_hex: String,
    pub bg_box: bool,
    pub is_caption: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub time_sec: f64,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LibraryItem {
    pub path: String,
    pub name: String,
    pub duration_sec: f64,
    pub has_audio: bool,
    pub is_audio: bool,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug, PartialEq)]
struct Snapshot {
    clips: Vec<MediaClip>,
    audio_tracks: Vec<AudioTrack>,
    texts: Vec<TextOverlay>,
    markers: Vec<Marker>,
    selected: Option<usize>,
    playhead: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub clips: Vec<MediaClip>,
    pub audio_tracks: Vec<AudioTrack>,
    pub texts: Vec<TextOverlay>,
    pub markers: Vec<Marker>,
    pub library: Vec<LibraryItem>,
    pub selected: Option<usize>,
    pub selected_audio: Option<usize>,
    pub selected_text: Option<usize>,
    pub playhead: f64,
    pub playing: bool,
    pub zoom: f32,
    pub scroll_sec: f64,
    pub snap: bool,
    pub edit_mode: EditMode,
    pub preset: ProjectPreset,
    pub format: RecordFormat,
    pub orig_volume: f32,
    pub fullscreen: bool,
    pub tab: StudioTab,
    pub clipboard: Option<MediaClip>,
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
    next_id: u64,
    pub status: String,
    pub exporting: bool,
    pub last_output: Option<String>,
    pub snap_guide: Option<f64>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            clips: vec![],
            audio_tracks: vec![],
            texts: vec![],
            markers: vec![],
            library: vec![],
            selected: None,
            selected_audio: None,
            selected_text: None,
            playhead: 0.0,
            playing: false,
            zoom: 1.0,
            scroll_sec: 0.0,
            snap: true,
            edit_mode: EditMode::Normal,
            preset: ProjectPreset::Fhd30,
            format: RecordFormat::Mp4,
            orig_volume: 1.0,
            fullscreen: true,
            tab: StudioTab::Media,
            clipboard: None,
            undo_stack: vec![],
            redo_stack: vec![],
            next_id: 1,
            status: "Import media or click Add last recording".into(),
            exporting: false,
            last_output: None,
            snap_guide: None,
        }
    }
}

impl Timeline {
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            clips: self.clips.clone(),
            audio_tracks: self.audio_tracks.clone(),
            texts: self.texts.clone(),
            markers: self.markers.clone(),
            selected: self.selected,
            playhead: self.playhead,
        }
    }
    pub fn push_undo(&mut self) {
        let s = self.snapshot();
        if self.undo_stack.last() != Some(&s) {
            self.undo_stack.push(s);
            if self.undo_stack.len() > 40 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
    }
    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            self.status = "Nothing to undo".into();
            return false;
        };
        self.redo_stack.push(self.snapshot());
        self.clips = prev.clips;
        self.audio_tracks = prev.audio_tracks;
        self.texts = prev.texts;
        self.markers = prev.markers;
        self.selected = prev.selected;
        self.playhead = prev.playhead;
        self.status = "Undone".into();
        true
    }
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            self.status = "Nothing to redo".into();
            return false;
        };
        self.undo_stack.push(self.snapshot());
        self.clips = next.clips;
        self.audio_tracks = next.audio_tracks;
        self.texts = next.texts;
        self.markers = next.markers;
        self.selected = next.selected;
        self.playhead = next.playhead;
        self.status = "Redone".into();
        true
    }
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn pack_v1(&mut self) {
        let mut cursor = 0.0;
        let mut v1_idxs: Vec<usize> = self.clips.iter().enumerate().filter(|(_, c)| c.track == 0).map(|(i, _)| i).collect();
        v1_idxs.sort_by(|a, b| self.clips[*a].timeline_pos.total_cmp(&self.clips[*b].timeline_pos));
        for i in v1_idxs {
            self.clips[i].timeline_pos = cursor;
            cursor += self.clips[i].effective_len();
        }
    }

    pub fn add_clip(&mut self, path: String, name: String, duration_sec: f64, has_audio: bool, w: u32, h: u32) {
        self.push_undo();
        if !self.library.iter().any(|l| l.path == path) {
            self.library.push(LibraryItem { path: path.clone(), name: name.clone(), duration_sec, has_audio, is_audio: false, w, h });
        }
        let id = self.next_id;
        self.next_id += 1;
        let mut clip = MediaClip::new(id, path, name.clone(), duration_sec, has_audio, w, h);
        match self.edit_mode {
            EditMode::Insert => {
                let at = self.playhead;
                let len = clip.effective_len();
                for c in self.clips.iter_mut().filter(|c| c.track == 0 && c.timeline_pos >= at - 0.05) {
                    c.timeline_pos += len;
                }
                clip.timeline_pos = at;
            }
            EditMode::Overwrite => {
                let at = self.playhead;
                let end = at + clip.effective_len();
                self.clips.retain(|c| c.track != 0 || c.timeline_end() <= at + 0.05 || c.timeline_pos >= end - 0.05);
                clip.timeline_pos = at;
            }
            _ => {
                clip.timeline_pos = self.v1_end();
            }
        }
        self.clips.push(clip);
        self.selected = Some(self.clips.len() - 1);
        self.status = format!("Added {name}");
    }

    pub fn add_from_library(&mut self, idx: usize) {
        let Some(item) = self.library.get(idx).cloned() else { return };
        if item.is_audio {
            self.set_audio(item.path, item.name);
        } else {
            self.add_clip(item.path, item.name, item.duration_sec, item.has_audio, item.w, item.h);
        }
    }

    pub fn set_audio(&mut self, path: String, name: String) {
        self.push_undo();
        if !self.library.iter().any(|l| l.path == path) {
            self.library.push(LibraryItem { path: path.clone(), name: name.clone(), duration_sec: 0.0, has_audio: true, is_audio: true, w: 0, h: 0 });
        }
        let id = self.next_id;
        self.next_id += 1;
        self.audio_tracks.push(AudioTrack {
            id,
            path,
            name: name.clone(),
            start_sec: self.playhead.max(0.0),
            volume: 0.8,
            fade_in: 0.0,
            fade_out: 0.0,
            fx: AudioFx::None,
            denoise: false,
        });
        self.selected_audio = Some(self.audio_tracks.len() - 1);
        self.status = format!("Audio track: {name}");
    }

    pub fn v1_end(&self) -> f64 {
        self.clips.iter().filter(|c| c.track == 0).map(|c| c.timeline_end()).fold(0.0, f64::max)
    }

    pub fn total_duration(&self) -> f64 {
        let c_end = self.clips.iter().map(|c| c.timeline_end()).fold(0.0, f64::max);
        let t_end = self.texts.iter().map(|t| t.end_sec).fold(0.0, f64::max);
        c_end.max(t_end)
    }

    pub fn clamp_playhead(&mut self) {
        let tot = self.total_duration();
        self.playhead = self.playhead.clamp(0.0, tot);
    }

    /// Active clip under `playhead` (prefers V2 top layer when overlapping, else V1).
    pub fn clip_at(&self, sec: f64) -> Option<(usize, f64)> {
        let mut best: Option<(u8, usize, f64)> = None;
        for (i, c) in self.clips.iter().enumerate() {
            if sec >= c.timeline_pos && sec <= c.timeline_end() {
                let src_t = (c.start_sec + (sec - c.timeline_pos) * (c.speed as f64)).clamp(c.start_sec, c.end_sec);
                if best.is_none_or(|b| c.track >= b.0) {
                    best = Some((c.track, i, src_t));
                }
            }
        }
        best.map(|(_, i, s)| (i, s))
    }

    /// Magnetic snap to 0.5s grid, clip edges, markers, and playhead.
    pub fn snap_time(&mut self, t: f64, ignore_clip: Option<usize>) -> f64 {
        let t = t.max(0.0);
        if !self.snap {
            self.snap_guide = None;
            return t;
        }
        let thresh = (0.35 / self.zoom.max(0.5)) as f64;
        let mut best = (thresh, None);
        let grid = (t * 2.0).round() * 0.5;
        let dg = (t - grid).abs();
        if dg < best.0 {
            best = (dg, Some(grid));
        }
        let mut check = |cand: f64| {
            let d = (t - cand).abs();
            if d < best.0 {
                best = (d, Some(cand));
            }
        };
        check(0.0);
        check(self.playhead);
        for m in &self.markers {
            check(m.time_sec);
        }
        for (i, c) in self.clips.iter().enumerate() {
            if Some(i) != ignore_clip {
                check(c.timeline_pos);
                check(c.timeline_end());
            }
        }
        self.snap_guide = best.1;
        best.1.unwrap_or(t)
    }

    pub fn move_clip_to(&mut self, idx: usize, target_sec: f64, track: u8) {
        if idx >= self.clips.len() {
            return;
        }
        let snapped = self.snap_time(target_sec, Some(idx));
        let delta = snapped - self.clips[idx].timeline_pos;
        if self.edit_mode == EditMode::Slide && self.clips[idx].track == 0 {
            let orig_pos = self.clips[idx].timeline_pos;
            let orig_end = self.clips[idx].timeline_end();
            for (i, other) in self.clips.iter_mut().enumerate() {
                if i != idx && other.track == 0 {
                    if (other.timeline_end() - orig_pos).abs() < 0.2 {
                        other.end_sec = (other.end_sec + delta * other.speed as f64).clamp(other.start_sec + 0.3, other.duration_sec);
                    } else if (other.timeline_pos - orig_end).abs() < 0.2 {
                        other.start_sec = (other.start_sec + delta * other.speed as f64).clamp(0.0, other.end_sec - 0.3);
                        other.timeline_pos = (other.timeline_pos + delta).max(0.0);
                    }
                }
            }
        }
        self.clips[idx].timeline_pos = snapped.max(0.0);
        self.clips[idx].track = track.min(1);
        if track == 1 && self.clips[idx].pip.is_none() {
            self.clips[idx].pip = Some((0.64, 0.06, 0.30));
        }
    }

    pub fn trim_start_by(&mut self, idx: usize, delta_sec: f64) {
        if idx >= self.clips.len() {
            return;
        }
        let mode = self.edit_mode;
        let c = &mut self.clips[idx];
        let old_pos = c.timeline_pos;
        let src_delta = delta_sec * c.speed as f64;
        if mode == EditMode::Slip {
            let len = c.end_sec - c.start_sec;
            let ns = (c.start_sec + src_delta).clamp(0.0, (c.duration_sec - len).max(0.0));
            c.start_sec = ns;
            c.end_sec = (ns + len).min(c.duration_sec);
            return;
        }
        let new_start = (c.start_sec + src_delta).clamp(0.0, (c.end_sec - 0.25).max(0.0));
        let applied = (new_start - c.start_sec) / c.speed as f64;
        c.start_sec = new_start;
        if mode == EditMode::Ripple && c.track == 0 {
            for (i, other) in self.clips.iter_mut().enumerate() {
                if i != idx && other.track == 0 && other.timeline_pos > old_pos {
                    other.timeline_pos = (other.timeline_pos - applied).max(0.0);
                }
            }
        } else if mode == EditMode::Roll && c.track == 0 {
            c.timeline_pos = (c.timeline_pos + applied).max(0.0);
            for (i, other) in self.clips.iter_mut().enumerate() {
                if i != idx && other.track == 0 && (other.timeline_end() - old_pos).abs() < 0.25 {
                    other.end_sec = (other.end_sec + applied * other.speed as f64).clamp(other.start_sec + 0.25, other.duration_sec);
                }
            }
        } else {
            c.timeline_pos = (c.timeline_pos + applied).max(0.0);
        }
        self.clamp_playhead();
    }

    pub fn trim_end_by(&mut self, idx: usize, delta_sec: f64) {
        if idx >= self.clips.len() {
            return;
        }
        let mode = self.edit_mode;
        let c = &mut self.clips[idx];
        let old_end = c.timeline_end();
        let src_delta = delta_sec * c.speed as f64;
        let new_end = (c.end_sec + src_delta).clamp((c.start_sec + 0.25).min(c.duration_sec), c.duration_sec);
        let applied = (new_end - c.end_sec) / c.speed as f64;
        c.end_sec = new_end;
        if mode == EditMode::Ripple && c.track == 0 {
            for (i, other) in self.clips.iter_mut().enumerate() {
                if i != idx && other.track == 0 && other.timeline_pos >= old_end - 0.1 {
                    other.timeline_pos = (other.timeline_pos + applied).max(0.0);
                }
            }
        } else if mode == EditMode::Roll && c.track == 0 {
            for (i, other) in self.clips.iter_mut().enumerate() {
                if i != idx && other.track == 0 && (other.timeline_pos - old_end).abs() < 0.25 {
                    other.start_sec = (other.start_sec + applied * other.speed as f64).clamp(0.0, other.end_sec - 0.25);
                    other.timeline_pos = (other.timeline_pos + applied).max(0.0);
                }
            }
        }
        self.clamp_playhead();
    }

    pub fn split_at_playhead(&mut self) -> bool {
        let hit = self
            .selected
            .and_then(|i| {
                let c = self.clips.get(i)?;
                (self.playhead > c.timeline_pos + 0.15 && self.playhead < c.timeline_end() - 0.15).then_some(i)
            })
            .or_else(|| self.clips.iter().position(|c| self.playhead > c.timeline_pos + 0.15 && self.playhead < c.timeline_end() - 0.15));
        let Some(i) = hit else {
            self.status = "Place playhead inside a clip to split".into();
            return false;
        };
        self.push_undo();
        let offset = (self.playhead - self.clips[i].timeline_pos) * self.clips[i].speed as f64;
        let cut = (self.clips[i].start_sec + offset).clamp(self.clips[i].start_sec + 0.1, self.clips[i].end_sec - 0.1);
        let mut second = self.clips[i].clone();
        second.id = self.next_id;
        self.next_id += 1;
        second.start_sec = cut;
        second.timeline_pos = self.playhead;
        second.transition = Transition::None;
        self.clips[i].end_sec = cut;
        self.clips[i].freeze_sec = 0.0;
        self.clips.insert(i + 1, second);
        self.selected = Some(i + 1);
        self.status = "Split clip at playhead".into();
        true
    }

    pub fn delete_selected(&mut self, ripple: bool) {
        let Some(i) = self.selected else { return };
        if i >= self.clips.len() {
            return;
        }
        self.push_undo();
        let gone = self.clips.remove(i);
        if ripple && gone.track == 0 {
            let gap = gone.effective_len();
            for c in self.clips.iter_mut().filter(|c| c.track == 0 && c.timeline_pos >= gone.timeline_pos) {
                c.timeline_pos = (c.timeline_pos - gap).max(0.0);
            }
        }
        self.selected = if self.clips.is_empty() { None } else { Some(i.min(self.clips.len() - 1)) };
        self.clamp_playhead();
        self.status = if ripple { "Ripple deleted clip".into() } else { "Deleted clip".into() };
    }

    pub fn copy_selected(&mut self) {
        if let Some(c) = self.selected.and_then(|i| self.clips.get(i)).cloned() {
            self.clipboard = Some(c);
            self.status = "Copied clip".into();
        }
    }

    pub fn paste_at_playhead(&mut self) {
        let Some(mut c) = self.clipboard.clone() else { return };
        self.push_undo();
        c.id = self.next_id;
        self.next_id += 1;
        c.timeline_pos = self.playhead;
        self.clips.push(c);
        self.selected = Some(self.clips.len() - 1);
        self.status = "Pasted clip at playhead".into();
    }

    pub fn duplicate_selected(&mut self) {
        let Some(mut c) = self.selected.and_then(|i| self.clips.get(i)).cloned() else { return };
        self.push_undo();
        c.id = self.next_id;
        self.next_id += 1;
        c.timeline_pos = c.timeline_end();
        self.clips.push(c);
        self.selected = Some(self.clips.len() - 1);
        self.status = "Duplicated clip".into();
    }

    pub fn add_marker(&mut self, label: String) {
        self.push_undo();
        let t = self.playhead;
        self.markers.push(Marker { time_sec: t, label: if label.trim().is_empty() { format!("Chapter {}", self.markers.len() + 1) } else { label } });
        self.markers.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
        self.status = "Marker added".into();
    }

    pub fn jump_marker(&mut self, forward: bool) {
        let hit = if forward {
            self.markers.iter().find(|m| m.time_sec > self.playhead + 0.05).map(|m| m.time_sec)
        } else {
            self.markers.iter().rev().find(|m| m.time_sec < self.playhead - 0.05).map(|m| m.time_sec)
        };
        if let Some(t) = hit {
            self.playhead = t;
        }
    }

    pub fn add_text(&mut self, text: String, is_caption: bool) {
        self.push_undo();
        let id = self.next_id;
        self.next_id += 1;
        let t = if text.trim().is_empty() { if is_caption { "Subtitle line" } else { "Title text" }.into() } else { text };
        let start = self.playhead;
        let end = (start + 3.5).max(start + 1.0);
        self.texts.push(TextOverlay {
            id,
            text: t,
            start_sec: start,
            end_sec: end,
            x_frac: 0.5,
            y_frac: if is_caption { 0.88 } else { 0.16 },
            size: if is_caption { 36 } else { 58 },
            color_hex: "#ffffff".into(),
            bg_box: is_caption,
            is_caption,
        });
        self.selected_text = Some(self.texts.len() - 1);
        self.status = if is_caption { "Caption added".into() } else { "Title added".into() };
    }

    /// Parse standard `.srt` subtitle entries into caption overlays.
    pub fn import_srt(&mut self, raw: &str) -> usize {
        self.push_undo();
        let mut added = 0;
        for block in raw.replace("\r\n", "\n").split("\n\n") {
            let mut lines = block.lines().map(str::trim).filter(|l| !l.is_empty());
            let first = match lines.next() {
                Some(l) => l,
                None => continue,
            };
            let time_line = if first.contains("-->") { first } else { match lines.next() { Some(l) => l, None => continue } };
            let Some((a, b)) = time_line.split_once("-->") else { continue };
            let (Some(start), Some(end)) = (parse_srt_time(a.trim()), parse_srt_time(b.trim())) else { continue };
            let text = lines.collect::<Vec<_>>().join(" ");
            if text.is_empty() {
                continue;
            }
            let id = self.next_id;
            self.next_id += 1;
            self.texts.push(TextOverlay { id, text, start_sec: start, end_sec: end.max(start + 0.5), x_frac: 0.5, y_frac: 0.88, size: 36, color_hex: "#ffffff".into(), bg_box: true, is_caption: true });
            added += 1;
        }
        self.status = format!("Imported {added} subtitle(s)");
        added
    }

    pub fn export_srt(&self) -> String {
        self.texts
            .iter()
            .filter(|t| t.is_caption)
            .enumerate()
            .map(|(i, t)| format!("{}\n{} --> {}\n{}\n", i + 1, fmt_srt_time(t.start_sec), fmt_srt_time(t.end_sec), t.text))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn add_keyframe_at_playhead(&mut self) {
        let Some(c) = self.selected.and_then(|i| self.clips.get_mut(i)) else { return };
        let frac = ((self.playhead - c.timeline_pos) / c.effective_len().max(0.1)).clamp(0.0, 1.0) as f32;
        let (x, y) = c.pip.map_or((0.0, 0.0), |p| (p.0, p.1));
        let k = Keyframe { time_frac: frac, x_off: x, y_off: y, scale: 1.0 };
        c.keyframes.retain(|e| (e.time_frac - frac).abs() > 0.05);
        c.keyframes.push(k);
        c.keyframes.sort_by(|a, b| a.time_frac.total_cmp(&b.time_frac));
        self.status = format!("Keyframe at {}%", (frac * 100.0).round() as u32);
    }

    pub fn cycle_speed(&mut self) {
        self.push_undo();
        let Some(c) = self.selected.and_then(|i| self.clips.get_mut(i)) else { return };
        c.speed = match c.speed {
            s if s < 0.4 => 0.5,
            s if s < 0.8 => 1.0,
            s if s < 1.3 => 1.5,
            s if s < 1.8 => 2.0,
            s if s < 3.0 => 4.0,
            _ => 0.25,
        };
        self.clamp_playhead();
    }

    pub fn toggle_freeze(&mut self) {
        self.push_undo();
        if let Some(c) = self.selected.and_then(|i| self.clips.get_mut(i)) {
            c.freeze_sec = if c.freeze_sec > 0.1 { 0.0 } else { 2.0 };
            self.status = if c.freeze_sec > 0.0 { "Added 2s freeze frame".into() } else { "Removed freeze frame".into() };
        }
    }

    pub fn move_selected(&mut self, delta: isize) {
        let Some(i) = self.selected else { return };
        let Some(to) = i.checked_add_signed(delta).filter(|t| *t < self.clips.len()) else { return };
        self.push_undo();
        let (pa, pb) = (self.clips[i].timeline_pos, self.clips[to].timeline_pos);
        self.clips.swap(i, to);
        self.clips[i].timeline_pos = pa;
        self.clips[to].timeline_pos = pb;
        self.selected = Some(to);
        self.pack_v1();
    }

    pub fn rotate_selected(&mut self) {
        self.push_undo();
        if let Some(c) = self.selected.and_then(|i| self.clips.get_mut(i)) {
            c.rotate_deg = (c.rotate_deg + 90) % 360;
        }
    }
    pub fn toggle_flip(&mut self) {
        self.push_undo();
        if let Some(c) = self.selected.and_then(|i| self.clips.get_mut(i)) {
            c.flip_h ^= true;
        }
    }
    pub fn toggle_mute(&mut self) {
        self.push_undo();
        if let Some(c) = self.selected.and_then(|i| self.clips.get_mut(i)) {
            c.mute_audio ^= true;
        }
    }
    pub fn toggle_layer(&mut self) {
        self.push_undo();
        if let Some(c) = self.selected.and_then(|i| self.clips.get_mut(i)) {
            c.track = if c.track == 0 { 1 } else { 0 };
            if c.track == 1 && c.pip.is_none() {
                c.pip = Some((0.64, 0.06, 0.30));
            }
        }
    }
}

fn parse_srt_time(s: &str) -> Option<f64> {
    let s = s.replace(',', ".");
    let mut parts = s.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let sec: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

fn fmt_srt_time(sec: f64) -> String {
    let ms = ((sec.max(0.0)) * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, (ms / 60_000) % 60, (ms / 1000) % 60, ms % 1000)
}

/// Chain `atempo` stages so speeds across `0.25..=4.0` always stay inside ffmpeg's `[0.5, 2.0]` limit.
pub fn atempo_chain(speed: f32) -> String {
    let mut s = speed.clamp(0.25, 4.0) as f64;
    let mut stages = Vec::new();
    while s > 2.0 {
        stages.push("atempo=2.000".to_string());
        s /= 2.0;
    }
    while s < 0.5 {
        stages.push("atempo=0.500".to_string());
        s *= 2.0;
    }
    stages.push(format!("atempo={s:.3}"));
    stages.join(",")
}

fn audio_fx_filter(fx: AudioFx, denoise: bool) -> String {
    let mut f = Vec::new();
    if denoise {
        f.push("afftdn=nf=-25");
    }
    match fx {
        AudioFx::None => {}
        AudioFx::BassBoost => f.push("bass=g=8"),
        AudioFx::Treble => f.push("treble=g=6"),
        AudioFx::Echo => f.push("aecho=0.8:0.7:120:0.4"),
        AudioFx::Radio => f.push("highpass=f=300,lowpass=f=3400"),
        AudioFx::Compress => f.push("acompressor=threshold=-18dB:ratio=4"),
    }
    f.join(",")
}

fn video_effect_filter(fx: Effect) -> &'static str {
    match fx {
        Effect::None => "",
        Effect::Grayscale => "hue=s=0",
        Effect::Sepia => "colorchannelmixer=.393:.769:.189:0:.349:.686:.168:0:.272:.534:.131",
        Effect::Invert => "negate",
        Effect::Blur => "gblur=sigma=4",
        Effect::Sharpen => "unsharp=5:5:1.2:5:5:0.0",
        Effect::Vignette => "vignette=PI/4",
        Effect::Warm => "colorbalance=rs=0.14:gs=0.04:bs=-0.12",
        Effect::Cool => "colorbalance=rs=-0.10:gs=0.02:bs=0.14",
        Effect::Vintage => "curves=vintage,vignette=PI/5",
    }
}

fn esc_drawtext(s: &str) -> String {
    s.replace('\\', "\\\\").replace(':', "\\:").replace('\'', "\\'").replace('%', "\\%")
}

/// Fast live-preview `-vf` chain for real-time 24 fps playback and scrubbing (skips heavy CPU filters).
pub fn preview_filter(c: &MediaClip, w: u32, h: u32, fps: u32) -> String {
    let sp = c.speed.clamp(0.25, 4.0);
    let mut parts = vec![format!("setpts=(PTS-STARTPTS)/{sp:.3}")];
    if !c.crop.is_default() {
        let cw = (1.0 - c.crop.left - c.crop.right).clamp(0.2, 1.0);
        let ch = (1.0 - c.crop.top - c.crop.bottom).clamp(0.2, 1.0);
        parts.push(format!("crop=iw*{cw:.3}:ih*{ch:.3}:iw*{:.3}:ih*{:.3}", c.crop.left.clamp(0.0, 0.4), c.crop.top.clamp(0.0, 0.4)));
    }
    match c.rotate_deg {
        90 => parts.push("transpose=1".into()),
        180 => parts.push("transpose=1,transpose=1".into()),
        270 => parts.push("transpose=2".into()),
        _ => {}
    }
    if c.flip_h {
        parts.push("hflip".into());
    }
    if !c.color.is_default() {
        parts.push(format!(
            "eq=brightness={:.3}:contrast={:.3}:saturation={:.3}:gamma={:.3},hue=h={:.1}",
            c.color.brightness.clamp(-0.5, 0.5),
            c.color.contrast.clamp(0.5, 2.0),
            c.color.saturation.clamp(0.0, 2.0),
            c.color.gamma.clamp(0.5, 2.0),
            c.color.hue.clamp(-180.0, 180.0)
        ));
    }
    let fx = video_effect_filter(c.effect);
    if !fx.is_empty() {
        parts.push(fx.into());
    }
    let (ew, eh) = ((w.max(64) & !1), (h.max(36) & !1));
    parts.push(format!("scale={ew}:{eh}:force_original_aspect_ratio=decrease,pad={ew}:{eh}:(ow-iw)/2:(oh-ih)/2"));
    if fps > 0 {
        parts.push(format!("fps={fps}"));
    }
    parts.join(",")
}

/// Build an exact `ffmpeg` command line argument list implementing all Studio tracks, effects,
/// transitions, PiP overlays, chroma key, masks, stabilization, text/captions, and audio mixing.
pub fn build_ffmpeg_args(tl: &Timeline, output: &str) -> Result<Vec<String>, String> {
    if tl.clips.is_empty() {
        return Err("No clips on timeline".into());
    }
    let (pw, ph, fps) = tl.preset.spec();
    let mut args = vec!["-y".into(), "-loglevel".into(), "error".into()];
    for c in &tl.clips {
        args.push("-i".into());
        args.push(c.path.clone());
    }
    let aud_base = tl.clips.len();
    for a in &tl.audio_tracks {
        args.push("-i".into());
        args.push(a.path.clone());
    }

    let mut parts = Vec::new();
    let mut v1_idxs: Vec<usize> = tl.clips.iter().enumerate().filter(|(_, c)| c.track == 0).map(|(i, _)| i).collect();
    v1_idxs.sort_by(|a, b| tl.clips[*a].timeline_pos.total_cmp(&tl.clips[*b].timeline_pos));
    let v2_idxs: Vec<usize> = tl.clips.iter().enumerate().filter(|(_, c)| c.track == 1).map(|(i, _)| i).collect();

    // Build per-clip video + audio filter chains.
    for (i, c) in tl.clips.iter().enumerate() {
        let sp = c.speed.clamp(0.25, 4.0);
        let eff_len = c.effective_len();
        let mut vf = format!("[{i}:v]trim=start={:.3}:end={:.3},setpts=(PTS-STARTPTS)/{sp:.3}", c.start_sec, c.end_sec);
        if c.freeze_sec > 0.05 {
            vf += &format!(",tpad=stop_mode=clone:stop_duration={:.3}", c.freeze_sec);
        }
        if !c.crop.is_default() {
            let w = (1.0 - c.crop.left - c.crop.right).clamp(0.2, 1.0);
            let h = (1.0 - c.crop.top - c.crop.bottom).clamp(0.2, 1.0);
            vf += &format!(",crop=iw*{w:.3}:ih*{h:.3}:iw*{:.3}:ih*{:.3}", c.crop.left.clamp(0.0, 0.4), c.crop.top.clamp(0.0, 0.4));
        }
        match c.rotate_deg {
            90 => vf += ",transpose=1",
            180 => vf += ",transpose=1,transpose=1",
            270 => vf += ",transpose=2",
            _ => {}
        }
        if c.flip_h {
            vf += ",hflip";
        }
        if c.stabilize {
            vf += ",deshake";
        }
        if !c.color.is_default() {
            vf += &format!(
                ",eq=brightness={:.3}:contrast={:.3}:saturation={:.3}:gamma={:.3},hue=h={:.1}",
                c.color.brightness.clamp(-0.5, 0.5),
                c.color.contrast.clamp(0.5, 2.0),
                c.color.saturation.clamp(0.0, 2.0),
                c.color.gamma.clamp(0.5, 2.0),
                c.color.hue.clamp(-180.0, 180.0)
            );
        }
        let fx_s = video_effect_filter(c.effect);
        if !fx_s.is_empty() {
            vf += ",";
            vf += fx_s;
        }
        if c.track == 1 {
            let pw_sub = ((c.pip.map_or(0.30, |p| p.2).clamp(0.1, 1.0) * pw as f32) as u32 & !1).max(64);
            vf += &format!(",scale={pw_sub}:-2,setsar=1,fps={fps}");
        } else {
            vf += &format!(",scale={pw}:{ph}:force_original_aspect_ratio=decrease,pad={pw}:{ph}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={fps}");
        }
        if c.chroma.enabled {
            let hex = c.chroma.hex.trim_start_matches('#');
            let hex = if hex.len() == 6 { hex } else { "00ff00" };
            vf += &format!(",colorkey=0x{hex}:{:.2}:{:.2}", c.chroma.similarity.clamp(0.05, 0.6), c.chroma.blend.clamp(0.0, 0.4));
        }
        match c.mask {
            MaskShape::None => {}
            MaskShape::Circle => vf += ",format=yuva420p,geq=lum='p(X,Y)':cb='p(X,Y)':cr='p(X,Y)':a='if(lte(hypot((X-W/2)/(W/2),(Y-H/2)/(H/2)),1),255,0)'",
            MaskShape::Rounded => vf += ",format=yuva420p,geq=lum='p(X,Y)':cb='p(X,Y)':cr='p(X,Y)':a='if(lte(pow(max(abs(X-W/2)-W*0.38,0),2)+pow(max(abs(Y-H/2)-H*0.38,0),2),pow(min(W,H)*0.12,2)),255,0)'",
            MaskShape::Letterbox => vf += ",drawbox=x=0:y=0:w=iw:h=ih*0.12:c=black:t=fill,drawbox=x=0:y=ih*0.88:w=iw:h=ih*0.12:c=black:t=fill",
        }
        if c.fade_in > 0.05 {
            vf += &format!(",fade=t=in:st=0:d={:.3}", (c.fade_in as f64).min(eff_len * 0.5));
        }
        if c.fade_out > 0.05 {
            let d = (c.fade_out as f64).min(eff_len * 0.5);
            vf += &format!(",fade=t=out:st={:.3}:d={d:.3}", (eff_len - d).max(0.0));
        }
        vf += &format!("[v{i}]");
        parts.push(vf);

        let af = if !c.has_audio || c.mute_audio || tl.orig_volume <= 0.01 || c.volume <= 0.01 {
            format!("anullsrc=r=48000:cl=stereo:d={eff_len:.3}[a{i}]")
        } else {
            let vol = (tl.orig_volume * c.volume).clamp(0.0, 2.5);
            let mut chain = format!("[{i}:a]atrim=start={:.3}:end={:.3},asetpts=PTS-STARTPTS,{},volume={vol:.2}", c.start_sec, c.end_sec, atempo_chain(sp));
            let fx = audio_fx_filter(c.audio_fx, c.denoise);
            if !fx.is_empty() {
                chain += ",";
                chain += &fx;
            }
            if c.fade_in > 0.05 {
                chain += &format!(",afade=t=in:st=0:d={:.3}", (c.fade_in as f64).min(eff_len * 0.5));
            }
            if c.fade_out > 0.05 {
                let d = (c.fade_out as f64).min(eff_len * 0.5);
                chain += &format!(",afade=t=out:st={:.3}:d={d:.3}", (eff_len - d).max(0.0));
            }
            if c.freeze_sec > 0.05 {
                chain += &format!(",apad=pad_dur={:.3}", c.freeze_sec);
            }
            chain += &format!(",aresample=48000,aformat=channel_layouts=stereo[a{i}]");
            chain
        };
        parts.push(af);
    }

    // Join V1 clips via `xfade` when transitions are used, else `concat`.
    let use_xfade = v1_idxs.len() > 1 && v1_idxs.iter().skip(1).any(|i| tl.clips[*i].transition != Transition::None);
    let mut cur_v: String;
    let cur_a: String;
    if v1_idxs.is_empty() {
        let dur = tl.total_duration().max(1.0);
        parts.push(format!("color=c=black:s={pw}x{ph}:r={fps}:d={dur:.3}[vbase]"));
        parts.push(format!("anullsrc=r=48000:cl=stereo:d={dur:.3}[amain]"));
        cur_v = "[vbase]".into();
        cur_a = "[amain]".into();
    } else if use_xfade {
        let first = v1_idxs[0];
        let mut v_acc = format!("[v{first}]");
        let mut a_acc = format!("[a{first}]");
        let mut acc_len = tl.clips[first].effective_len();
        for (step, &idx) in v1_idxs.iter().enumerate().skip(1) {
            let c = &tl.clips[idx];
            let td = (c.transition_dur.max(0.15) as f64).min(acc_len * 0.4).min(c.effective_len() * 0.4);
            let off = (acc_len - td).max(0.0);
            let vo = format!("[vx{step}]");
            let ao = format!("[ax{step}]");
            let xname = c.transition.xfade_name().unwrap_or("fade");
            parts.push(format!("{v_acc}[v{idx}]xfade=transition={xname}:duration={td:.3}:offset={off:.3}{vo}"));
            parts.push(format!("{a_acc}[a{idx}]acrossfade=d={td:.3}{ao}"));
            v_acc = vo;
            a_acc = ao;
            acc_len += c.effective_len() - td;
        }
        cur_v = v_acc;
        cur_a = a_acc;
    } else {
        let n = v1_idxs.len();
        let inp: String = v1_idxs.iter().map(|i| format!("[v{i}][a{i}]")).collect();
        parts.push(format!("{inp}concat=n={n}:v=1:a=1[vbase][amain]"));
        cur_v = "[vbase]".into();
        cur_a = "[amain]".into();
    }

    // Layer V2 PiP / Overlay tracks with optional linear keyframe interpolation.
    let mut audio_mix_inputs = vec![cur_a.clone()];
    for (k, &idx) in v2_idxs.iter().enumerate() {
        let c = &tl.clips[idx];
        let (x, y, _) = c.pip.unwrap_or((0.64, 0.06, 0.30));
        let (st_t, en_t) = (c.timeline_pos, c.timeline_end());
        let (x_expr, y_expr) = if c.keyframes.len() >= 2 {
            let (k0, k1) = (c.keyframes[0], *c.keyframes.last().unwrap());
            let dur = (en_t - st_t).max(0.1);
            (
                format!("W*({:.3}+({:.3})*min(max((t-{st_t:.3})/{dur:.3},0),1))", k0.x_off, k1.x_off - k0.x_off),
                format!("H*({:.3}+({:.3})*min(max((t-{st_t:.3})/{dur:.3},0),1))", k0.y_off, k1.y_off - k0.y_off),
            )
        } else {
            (format!("W*{x:.3}"), format!("H*{y:.3}"))
        };
        let vo = format!("[vp{k}]");
        parts.push(format!("{cur_v}[v{idx}]overlay=x='{x_expr}':y='{y_expr}':enable='between(t,{st_t:.3},{en_t:.3})'{vo}"));
        cur_v = vo;
        let delay_ms = (st_t * 1000.0).round() as u64;
        let ad = format!("[ap{k}]");
        parts.push(format!("[a{idx}]adelay={delay_ms}|{delay_ms}{ad}"));
        audio_mix_inputs.push(ad);
    }

    // Burn in Text / Title / Caption overlays.
    for (k, t) in tl.texts.iter().enumerate() {
        let vo = format!("[vt{k}]");
        let hex = t.color_hex.trim_start_matches('#');
        let col = if hex.len() == 6 { hex } else { "ffffff" };
        let bx = if t.bg_box { ":box=1:boxcolor=black@0.55:boxborderw=8" } else { "" };
        parts.push(format!(
            "{cur_v}drawtext=fontfile='C\\:/Windows/Fonts/segoeui.ttf':text='{}':fontsize={}:fontcolor=0x{col}{bx}:x=(w-text_w)*{:.3}:y=(h-text_h)*{:.3}:enable='between(t,{:.3},{:.3})'{vo}",
            esc_drawtext(&t.text),
            t.size.clamp(14, 140),
            t.x_frac.clamp(0.0, 1.0),
            t.y_frac.clamp(0.0, 1.0),
            t.start_sec.max(0.0),
            t.end_sec.max(t.start_sec + 0.1)
        ));
        cur_v = vo;
    }

    // Mix multi-track background audio.
    for (k, a) in tl.audio_tracks.iter().enumerate() {
        let idx = aud_base + k;
        let delay_ms = (a.start_sec.max(0.0) * 1000.0).round() as u64;
        let mut chain = format!("[{idx}:a]volume={:.2}", a.volume.clamp(0.0, 2.0));
        let fx = audio_fx_filter(a.fx, a.denoise);
        if !fx.is_empty() {
            chain += ",";
            chain += &fx;
        }
        if a.fade_in > 0.05 {
            chain += &format!(",afade=t=in:st=0:d={:.3}", a.fade_in);
        }
        if delay_ms > 0 {
            chain += &format!(",adelay={delay_ms}|{delay_ms}");
        }
        let lbl = format!("[abg{k}]");
        chain += &format!(",aresample=48000,aformat=channel_layouts=stereo{lbl}");
        parts.push(chain);
        audio_mix_inputs.push(lbl);
    }

    let final_audio = if audio_mix_inputs.len() > 1 {
        let n = audio_mix_inputs.len();
        parts.push(format!("{}amix=inputs={n}:duration=first:dropout_transition=2[aout]", audio_mix_inputs.join("")));
        "[aout]".to_string()
    } else {
        cur_a
    };

    args.push("-filter_complex".into());
    args.push(parts.join(";"));
    args.extend(["-map".into(), cur_v, "-map".into(), final_audio]);

    match tl.format {
        RecordFormat::Mp4 => {
            args.extend(["-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(), "-crf".into(), "18".into(), "-pix_fmt".into(), "yuv420p".into(), "-movflags".into(), "+faststart".into(), "-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()]);
        }
        RecordFormat::Mkv => {
            args.extend(["-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(), "-crf".into(), "18".into(), "-pix_fmt".into(), "yuv420p".into(), "-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()]);
        }
        RecordFormat::Webm => {
            args.extend(["-c:v".into(), "libvpx".into(), "-deadline".into(), "realtime".into(), "-cpu-used".into(), "5".into(), "-crf".into(), "18".into(), "-b:v".into(), "0".into(), "-pix_fmt".into(), "yuv420p".into(), "-c:a".into(), "libopus".into(), "-b:a".into(), "128k".into()]);
        }
    }
    args.push(output.into());
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_undo_redo_and_ripple_delete() {
        let mut tl = Timeline::default();
        tl.add_clip("a.mp4".into(), "A".into(), 10.0, true, 1280, 720);
        tl.playhead = 4.0;
        assert!(tl.split_at_playhead());
        assert_eq!(tl.clips.len(), 2);
        assert!(tl.undo());
        assert_eq!(tl.clips.len(), 1);
        assert!(tl.redo());
        assert_eq!(tl.clips.len(), 2);
        tl.selected = Some(0);
        tl.delete_selected(true);
        assert_eq!(tl.clips.len(), 1);
        assert!((tl.clips[0].timeline_pos).abs() < 1e-6);
    }

    #[test]
    fn atempo_chains_wide_speed_range() {
        assert_eq!(atempo_chain(0.25), "atempo=0.500,atempo=0.500");
        assert_eq!(atempo_chain(4.0), "atempo=2.000,atempo=2.000");
        assert_eq!(atempo_chain(1.5), "atempo=1.500");
    }

    #[test]
    fn builds_full_nle_filter_graph_with_xfade_pip_chroma_text_audio() {
        let mut tl = Timeline::default();
        tl.preset = ProjectPreset::Hd30;
        tl.add_clip("v1.mp4".into(), "V1".into(), 4.0, true, 1280, 720);
        tl.add_clip("v2.mp4".into(), "V2".into(), 4.0, false, 1280, 720);
        tl.clips[1].transition = Transition::Crossfade;
        tl.clips[1].effect = Effect::Warm;
        tl.clips[1].stabilize = true;
        tl.clips[1].denoise = true;
        tl.add_clip("pip.mp4".into(), "PiP".into(), 3.0, true, 640, 360);
        tl.clips[2].track = 1;
        tl.clips[2].timeline_pos = 1.0;
        tl.clips[2].pip = Some((0.6, 0.05, 0.3));
        tl.clips[2].chroma.enabled = true;
        tl.clips[2].mask = MaskShape::Circle;
        tl.add_text("Hello Wind-cast".into(), false);
        tl.set_audio("bgm.mp3".into(), "BGM".into());
        let args = build_ffmpeg_args(&tl, "out.mp4").unwrap();
        let fc = args.windows(2).find(|w| w[0] == "-filter_complex").unwrap()[1].clone();
        assert!(fc.contains("xfade=transition=fade"));
        assert!(fc.contains("colorbalance="));
        assert!(fc.contains("deshake"));
        assert!(fc.contains("colorkey=0x00ff00"));
        assert!(fc.contains("overlay=x='W*0.600'"));
        assert!(fc.contains("drawtext="));
        assert!(fc.contains("amix=inputs=3"));
    }

    #[test]
    fn srt_roundtrip() {
        let mut tl = Timeline::default();
        let raw = "1\n00:00:01,000 --> 00:00:03,500\nHello world\n\n2\n00:00:04,000 --> 00:00:06,000\nLine two\n";
        assert_eq!(tl.import_srt(raw), 2);
        let out = tl.export_srt();
        assert!(out.contains("00:00:01,000 --> 00:00:03,500"));
        assert!(out.contains("Line two"));
    }

    #[test]
    fn preview_filter_includes_fast_live_transforms_only() {
        let mut c = MediaClip::new(1, "a.mp4".into(), "A".into(), 5.0, true, 1280, 720);
        c.speed = 1.5;
        c.rotate_deg = 90;
        c.flip_h = true;
        c.effect = Effect::Grayscale;
        c.stabilize = true;
        c.mask = MaskShape::Circle;
        let vf = preview_filter(&c, 640, 360, 24);
        assert!(vf.contains("setpts=(PTS-STARTPTS)/1.500"));
        assert!(vf.contains("transpose=1"));
        assert!(vf.contains("hflip"));
        assert!(vf.contains("hue=s=0"));
        assert!(vf.contains("fps=24"));
        assert!(!vf.contains("deshake"));
        assert!(!vf.contains("geq="));
    }
}
