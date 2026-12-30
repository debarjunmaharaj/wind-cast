//! Wind-cast Studio: fullscreen multi-track video editor powered by `ffmpeg` + `ffplay`.
//! Provides tabbed inspector (Media/Library, Color, FX/Transitions/Mask/Chroma/PiP/Crop/Keyframes/Stabilize,
//! Text/Captions/SRT, Audio/Fade/Denoise/FX, Export/Presets), live extracted frame preview with transport,
//! fullscreen playback, edit modes, drag/drop clips, trim handles, snap-to-grid, markers, zoom, undo/redo.
use crate::state::*;
use crate::ui::*;
use wind_cast_core::config::RecordFormat;
use wind_cast_core::editor::{AudioFx, EditMode, Effect, MaskShape, ProjectPreset, StudioTab, Transition};
use wind_cast_core::i18n::tr;
use wind_cast_core::skins::fmt_time;
use wind_cast_core::{color::rgb, color::Color, rect, Rect};

pub const W: f32 = 1080.0;
pub const H: f32 = 700.0;
const PAD: f32 = 14.0;
const HEADER_H: f32 = 44.0;
const TOOLBAR_H: f32 = 38.0;
const TIMELINE_H: f32 = 258.0;
const FOOT_H: f32 = 24.0;
const INSP_W: f32 = 336.0;
const LABEL_W: f32 = 72.0;

/// Pure geometry helper shared with `input.rs` for pixel-accurate drag & trim handle math.
pub fn track_geometry(st: &State, w: f32, h: f32) -> (f32, f32, f32) {
    let inner_w = (w - PAD * 2.0 - 24.0 - LABEL_W).max(200.0);
    let dur = st.studio.total_duration().max(10.0);
    let pps = (inner_w / dur as f32) * st.studio.zoom.clamp(0.5, 8.0);
    let tl_top = h - PAD - FOOT_H - 8.0 - TIMELINE_H;
    let v2_y = tl_top + 10.0 + 24.0 + 6.0;
    let v1_y = v2_y + 52.0;
    (pps, v2_y, v1_y)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let area = ui.p.area();
    // Studio always uses a sleek dark NLE backdrop so color grading and preview read accurately.
    ui.p.fill(area, if st.studio.fullscreen { 0.0 } else { 22.0 }, rgb(0x0b0d13));
    if !st.studio.fullscreen {
        ui.p.stroke(area, 22.0, 1.0, c.rim);
    }
    let mut a = area.inset(PAD, PAD);

    let head = a.cut_top(HEADER_H);
    draw_header(ui, head);
    a.cut_top(10.0);

    let foot = a.cut_bottom(FOOT_H);
    let tl_area = a.cut_bottom(TIMELINE_H);
    a.cut_bottom(8.0);
    let toolbar = a.cut_bottom(TOOLBAR_H);
    a.cut_bottom(10.0);

    // Main split: Tabbed Inspector (left) + Live Preview Stage (right)
    let mut mid = a;
    let insp = mid.cut_left(INSP_W.min(mid.w * 0.34));
    mid.cut_left(12.0);
    draw_inspector(ui, insp);
    draw_stage(ui, mid);

    draw_toolbar(ui, toolbar);
    draw_timeline(ui, tl_area);
    draw_shortcuts_bar(ui, foot);
}

fn draw_header(ui: &mut Ui, mut h: Rect) {
    let (st, c) = (ui.st, ui.c);
    let tl = &st.studio;
    ui.icon_button(h.cut_right(34.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    h.cut_right(6.0);
    let fs_tip = if tl.fullscreen { "Windowed mode" } else { "Fullscreen" };
    ui.icon_button(h.cut_right(34.0).center(30.0, 30.0), g::SCREEN, fs_tip, Act::StudioFullscreenToggle).tip = Some(fs_tip.into());
    h.cut_right(6.0);
    if tl.last_output.is_some() {
        let ow = ui.p.measure("Open file", 12.5, 600) + 38.0;
        ui.button(h.cut_right(ow).center(ow, 32.0), Some(g::FOLDER), "Open file", Kind::Normal, Act::StudioOpenOutput);
        h.cut_right(6.0);
    }
    let exp_lbl = if tl.exporting { "Exporting…" } else { "Export" };
    let exp_w = ui.p.measure(exp_lbl, 13.0, 600) + 42.0;
    ui.button(
        h.cut_right(exp_w).center(exp_w, 32.0),
        Some(g::DOWNLOAD),
        exp_lbl,
        if tl.exporting || tl.clips.is_empty() { Kind::Quiet } else { Kind::Primary },
        if tl.exporting { Act::None } else { Act::StudioExport },
    );
    h.cut_right(8.0);
    let fmts = [
        ("MP4".into(), tl.format == RecordFormat::Mp4, Act::StudioFormat(RecordFormat::Mp4)),
        ("MKV".into(), tl.format == RecordFormat::Mkv, Act::StudioFormat(RecordFormat::Mkv)),
        ("WebM".into(), tl.format == RecordFormat::Webm, Act::StudioFormat(RecordFormat::Webm)),
    ];
    ui.segments(h.cut_right(162.0).center(162.0, 30.0), &fmts);
    h.cut_right(8.0);
    // Undo / Redo buttons
    ui.button(h.cut_right(58.0).center(56.0, 30.0), None, "Redo", if tl.can_redo() { Kind::Normal } else { Kind::Quiet }, if tl.can_redo() { Act::StudioRedo } else { Act::None });
    h.cut_right(4.0);
    ui.button(h.cut_right(58.0).center(56.0, 30.0), None, "Undo", if tl.can_undo() { Kind::Normal } else { Kind::Quiet }, if tl.can_undo() { Act::StudioUndo } else { Act::None });
    h.cut_right(10.0);

    // Title & preset badge
    ui.p.icon(g::CAMERA, h.cut_left(22.0), 17.0, c.accent);
    h.cut_left(8.0);
    ui.text("Wind-cast Studio", h.cut_left(156.0), 16.5, 600, Color::WHITE);
    let pw = ui.p.measure(tl.preset.label(), 11.5, 600) + 20.0;
    let pr = h.cut_left(pw).center(pw, 24.0);
    ui.p.fill(pr, 7.0, c.accent.alpha(0.22));
    ui.center(tl.preset.label(), pr, 11.5, 600, c.accent);
    h.cut_left(10.0);
    ui.text(&tl.status, h, 12.0, 400, if tl.exporting { c.accent } else { Color::WHITE.alpha(0.62) });
}

fn draw_inspector(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let tl = &st.studio;
    ui.p.fill(r, 14.0, rgb(0x131620));
    ui.p.stroke(r, 14.0, 1.0, Color::WHITE.alpha(0.08));
    let mut a = r.inset(12.0, 10.0);

    let tabs: Vec<(String, bool, Act)> = StudioTab::ALL.iter().map(|&t| (t.label().into(), tl.tab == t, Act::StudioTab(t))).collect();
    ui.segments(a.cut_top(30.0), &tabs);
    a.cut_top(10.0);

    match tl.tab {
        StudioTab::Media => draw_tab_media(ui, a),
        StudioTab::Color => draw_tab_color(ui, a),
        StudioTab::Effects => draw_tab_fx(ui, a),
        StudioTab::Text => draw_tab_text(ui, a),
        StudioTab::Audio => draw_tab_audio(ui, a),
        StudioTab::Export => draw_tab_export(ui, a),
    }
    let _ = c;
}

fn small_slider(ui: &mut Ui, a: &mut Rect, label: &str, value_text: &str, norm: f32, slide: Slide) {
    let row = a.cut_top(26.0);
    let mut r = row;
    ui.right(value_text, r.cut_right(44.0), 11.0, 600, Color::WHITE.alpha(0.85));
    ui.text(label, r.cut_left(80.0), 11.5, 400, Color::WHITE.alpha(0.65));
    ui.slider(r.center(r.w.max(60.0), 18.0), norm.clamp(0.0, 1.0), None, label, slide);
    a.cut_top(4.0);
}

fn draw_tab_media(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let tl = &st.studio;
    let btns = a.cut_top(30.0).columns(2, 6.0);
    ui.button(btns[0], Some(g::ADD), "Video", Kind::Primary, Act::StudioAddVideo);
    ui.button(btns[1], Some(g::SPEAKER), "Music / SFX", Kind::Normal, Act::StudioAddAudio);
    a.cut_top(6.0);
    let has_rec = st.last_recording.is_some();
    let r2 = a.cut_top(30.0).columns(2, 6.0);
    ui.button(r2[0], Some(g::CAMERA), "Last Rec", if has_rec { Kind::Normal } else { Kind::Quiet }, if has_rec { Act::StudioAddLastRec } else { Act::None });
    ui.button(r2[1], Some(g::TEXT), "Import SRT", Kind::Normal, Act::StudioImportSrt);
    a.cut_top(10.0);
    ui.text(&format!("Media library ({})", tl.library.len()), a.cut_top(18.0), 11.5, 600, Color::WHITE.alpha(0.55));
    a.cut_top(4.0);
    if tl.library.is_empty() {
        ui.center("Imported files appear here — click to insert", a.cut_top(60.0), 11.5, 400, Color::WHITE.alpha(0.4));
        return;
    }
    for (i, item) in tl.library.iter().take(6).enumerate() {
        let row = a.cut_top(30.0).inset(0.0, 1.5);
        ui.p.fill(row, 8.0, Color::WHITE.alpha(0.06));
        let mut q = row.inset(8.0, 0.0);
        ui.p.icon(if item.is_audio { g::SPEAKER } else { g::CAMERA }, q.cut_left(16.0), 12.0, ui.c.accent);
        q.cut_left(6.0);
        let meta = if item.is_audio { "Audio".into() } else { format!("{} · {}×{}", fmt_time(item.duration_sec), item.w, item.h) };
        ui.right(&meta, q.cut_right(86.0), 10.5, 400, Color::WHITE.alpha(0.55));
        ui.text(&item.name, q, 11.5, 500, Color::WHITE.alpha(0.9));
        ui.spot(row, &item.name, 8.0, Act::StudioLibraryAdd(i));
    }
}

fn draw_tab_color(ui: &mut Ui, mut a: Rect) {
    let Some(c) = ui.st.studio.selected.and_then(|i| ui.st.studio.clips.get(i)) else {
        ui.center("Select a clip to adjust color grading", a, 12.0, 400, Color::WHITE.alpha(0.45));
        return;
    };
    let g = c.color;
    small_slider(ui, &mut a, "Brightness", &format!("{:+.2}", g.brightness), g.brightness + 0.5, Slide::StudioBright);
    small_slider(ui, &mut a, "Contrast", &format!("{:.2}", g.contrast), (g.contrast - 0.5) / 1.5, Slide::StudioContrast);
    small_slider(ui, &mut a, "Saturation", &format!("{:.2}", g.saturation), g.saturation / 2.0, Slide::StudioSat);
    small_slider(ui, &mut a, "Gamma", &format!("{:.2}", g.gamma), (g.gamma - 0.5) / 1.5, Slide::StudioGamma);
    small_slider(ui, &mut a, "Hue", &format!("{:+.0}°", g.hue), (g.hue + 180.0) / 360.0, Slide::StudioHue);
    a.cut_top(8.0);
    ui.button(a.cut_top(30.0), Some(g::REFRESH), "Reset color grading", Kind::Normal, Act::StudioColorReset);
}

fn draw_tab_fx(ui: &mut Ui, mut a: Rect) {
    let Some(clip) = ui.st.studio.selected.and_then(|i| ui.st.studio.clips.get(i)) else {
        ui.center("Select a clip to apply effects & transforms", a, 12.0, 400, Color::WHITE.alpha(0.45));
        return;
    };
    let c = ui.c;
    // Effects grid (2x5)
    ui.text("Effect / Filter", a.cut_top(16.0), 11.0, 600, Color::WHITE.alpha(0.55));
    a.cut_top(3.0);
    for chunk in Effect::ALL.chunks(5) {
        let cells = a.cut_top(24.0).columns(5, 3.0);
        for (r, &fx) in cells.into_iter().zip(chunk) {
            let on = clip.effect == fx;
            ui.p.fill(r, 6.0, if on { c.accent } else { Color::WHITE.alpha(0.07) });
            ui.center(fx.label(), r, 9.8, 600, if on { c.on_accent } else { Color::WHITE.alpha(0.85) });
            ui.spot(r, fx.label(), 6.0, Act::StudioEffect(fx));
        }
        a.cut_top(3.0);
    }
    a.cut_top(4.0);
    // Transition selector
    ui.text("Transition (into clip)", a.cut_top(16.0), 11.0, 600, Color::WHITE.alpha(0.55));
    let tcells = a.cut_top(24.0).columns(Transition::ALL.len(), 3.0);
    for (r, &tr_) in tcells.into_iter().zip(Transition::ALL) {
        let on = clip.transition == tr_;
        ui.p.fill(r, 6.0, if on { c.accent } else { Color::WHITE.alpha(0.07) });
        ui.center(tr_.label(), r, 9.2, 600, if on { c.on_accent } else { Color::WHITE.alpha(0.85) });
        ui.spot(r, tr_.label(), 6.0, Act::StudioTransition(tr_));
    }
    a.cut_top(4.0);
    small_slider(ui, &mut a, "Trans dur", &format!("{:.1}s", clip.transition_dur), (clip.transition_dur - 0.15) / 2.35, Slide::StudioTransDur);

    // Mask + Stabilize + Layer/PiP + Freeze + Keyframe
    let row_m = a.cut_top(24.0).columns(MaskShape::ALL.len(), 3.0);
    for (r, &m) in row_m.into_iter().zip(MaskShape::ALL) {
        let on = clip.mask == m;
        ui.p.fill(r, 6.0, if on { c.accent } else { Color::WHITE.alpha(0.07) });
        ui.center(m.label(), r, 9.5, 600, if on { c.on_accent } else { Color::WHITE.alpha(0.85) });
        ui.spot(r, m.label(), 6.0, Act::StudioMask(m));
    }
    a.cut_top(5.0);
    let toggles = a.cut_top(26.0).columns(4, 4.0);
    let tspec = [
        ("Stabilize", clip.stabilize, Act::StudioStabilize),
        ("PiP V2", clip.pip.is_some(), Act::StudioTogglePip),
        ("Freeze", clip.freeze_sec > 0.1, Act::StudioFreeze),
        ("Chroma", clip.chroma.enabled, Act::StudioChromaToggle),
    ];
    for (r, (lbl, on, act)) in toggles.into_iter().zip(tspec) {
        ui.p.fill(r, 6.0, if on { c.accent } else { Color::WHITE.alpha(0.08) });
        ui.center(lbl, r, 10.0, 600, if on { c.on_accent } else { Color::WHITE.alpha(0.88) });
        ui.spot(r, lbl, 6.0, act);
    }
    a.cut_top(5.0);
    if clip.chroma.enabled {
        small_slider(ui, &mut a, "Key sim", &format!("{:.2}", clip.chroma.similarity), (clip.chroma.similarity - 0.05) / 0.55, Slide::StudioChromaSim);
        small_slider(ui, &mut a, "Key blend", &format!("{:.2}", clip.chroma.blend), clip.chroma.blend / 0.4, Slide::StudioChromaBlend);
    } else if let Some((px, py, pw)) = clip.pip {
        small_slider(ui, &mut a, "PiP X", &format!("{}%", (px * 100.0) as u32), px / 0.85, Slide::StudioPip(0));
        small_slider(ui, &mut a, "PiP Y", &format!("{}%", (py * 100.0) as u32), py / 0.85, Slide::StudioPip(1));
        small_slider(ui, &mut a, "PiP Size", &format!("{}%", (pw * 100.0) as u32), (pw - 0.12) / 0.65, Slide::StudioPip(2));
    } else {
        small_slider(ui, &mut a, "Crop T", &format!("{}%", (clip.crop.top * 100.0) as u32), clip.crop.top / 0.4, Slide::StudioCrop(0));
        small_slider(ui, &mut a, "Crop L", &format!("{}%", (clip.crop.left * 100.0) as u32), clip.crop.left / 0.4, Slide::StudioCrop(2));
    }
    let kf = a.cut_top(26.0).columns(2, 6.0);
    ui.button(kf[0], None, &format!("+ Keyframe ({})", clip.keyframes.len()), Kind::Normal, Act::StudioKeyframeAdd);
    ui.button(kf[1], None, "Clear KF", Kind::Quiet, Act::StudioKeyframeClear);
}

fn draw_tab_text(ui: &mut Ui, mut a: Rect) {
    let tl = &ui.st.studio;
    ui.field(a.cut_top(32.0), Field::StudioText, "Type title or subtitle…", Some(g::TEXT), 12.5);
    a.cut_top(6.0);
    let b = a.cut_top(28.0).columns(2, 6.0);
    ui.button(b[0], Some(g::ADD), "Title", Kind::Primary, Act::StudioAddText(false));
    ui.button(b[1], Some(g::ADD), "Caption", Kind::Normal, Act::StudioAddText(true));
    a.cut_top(6.0);
    let s = a.cut_top(26.0).columns(2, 6.0);
    ui.button(s[0], None, "Import .SRT", Kind::Normal, Act::StudioImportSrt);
    ui.button(s[1], None, "Export .SRT", Kind::Normal, Act::StudioExportSrt);
    a.cut_top(8.0);
    ui.text(&format!("Overlays ({})", tl.texts.len()), a.cut_top(18.0), 11.5, 600, Color::WHITE.alpha(0.55));
    for (i, t) in tl.texts.iter().take(5).enumerate() {
        let row = a.cut_top(28.0).inset(0.0, 1.5);
        ui.p.fill(row, 7.0, Color::WHITE.alpha(0.06));
        let mut q = row.inset(8.0, 0.0);
        ui.icon_button(q.cut_right(22.0).center(20.0, 20.0), g::CLOSE, "Delete", Act::StudioDeleteText(i));
        ui.button(q.cut_right(44.0).center(42.0, 20.0), None, if t.bg_box { "Box" } else { "Plain" }, Kind::Quiet, Act::StudioTextBoxToggle(i));
        ui.text(&t.text, q, 11.5, 500, Color::WHITE.alpha(0.9));
    }
}

fn draw_tab_audio(ui: &mut Ui, mut a: Rect) {
    let tl = &ui.st.studio;
    let c = ui.c;
    small_slider(ui, &mut a, "Master orig", &format!("{}%", (tl.orig_volume * 100.0).round() as u32), tl.orig_volume / 1.5, Slide::StudioOrigVol);
    if let Some(clip) = tl.selected.and_then(|i| tl.clips.get(i)) {
        small_slider(ui, &mut a, "Clip vol", &format!("{}%", (clip.volume * 100.0).round() as u32), clip.volume / 1.5, Slide::StudioClipVol);
        small_slider(ui, &mut a, "Fade in", &format!("{:.1}s", clip.fade_in), clip.fade_in / 3.0, Slide::StudioFadeIn);
        small_slider(ui, &mut a, "Fade out", &format!("{:.1}s", clip.fade_out), clip.fade_out / 3.0, Slide::StudioFadeOut);
        let row = a.cut_top(26.0).columns(2, 6.0);
        ui.p.fill(row[0], 6.0, if clip.denoise { c.accent } else { Color::WHITE.alpha(0.08) });
        ui.center("Noise reduction", row[0], 10.5, 600, if clip.denoise { c.on_accent } else { Color::WHITE.alpha(0.85) });
        ui.spot(row[0], "Noise reduction", 6.0, Act::StudioDenoise);
        ui.p.fill(row[1], 6.0, if clip.mute_audio { c.bad } else { Color::WHITE.alpha(0.08) });
        ui.center(if clip.mute_audio { "Muted" } else { "Mute clip" }, row[1], 10.5, 600, Color::WHITE);
        ui.spot(row[1], "Mute clip", 6.0, Act::StudioMute);
        a.cut_top(6.0);
        ui.text("Audio FX", a.cut_top(16.0), 11.0, 600, Color::WHITE.alpha(0.55));
        for chunk in AudioFx::ALL.chunks(3) {
            let cells = a.cut_top(24.0).columns(3, 4.0);
            for (r, &fx) in cells.into_iter().zip(chunk) {
                let on = clip.audio_fx == fx;
                ui.p.fill(r, 6.0, if on { c.accent } else { Color::WHITE.alpha(0.07) });
                ui.center(fx.label(), r, 10.0, 600, if on { c.on_accent } else { Color::WHITE.alpha(0.85) });
                ui.spot(r, fx.label(), 6.0, Act::StudioAudioFx(fx));
            }
            a.cut_top(3.0);
        }
    }
    a.cut_top(4.0);
    let bg_vol = tl.selected_audio.and_then(|i| tl.audio_tracks.get(i)).or_else(|| tl.audio_tracks.first()).map_or(0.8, |x| x.volume);
    small_slider(ui, &mut a, "BGM vol", &format!("{}%", (bg_vol * 100.0).round() as u32), bg_vol / 1.5, Slide::StudioBgVol);
    ui.button(a.cut_top(28.0), Some(g::ADD), "Add soundtrack / SFX", Kind::Normal, Act::StudioAddAudio);
}

fn draw_tab_export(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let tl = &st.studio;
    ui.text("Project preset / Resolution & FPS", a.cut_top(18.0), 11.5, 600, Color::WHITE.alpha(0.55));
    a.cut_top(4.0);
    for chunk in ProjectPreset::ALL.chunks(3) {
        let cells = a.cut_top(30.0).columns(3, 5.0);
        for (r, &p) in cells.into_iter().zip(chunk) {
            let on = tl.preset == p;
            ui.p.fill(r, 7.0, if on { c.accent } else { Color::WHITE.alpha(0.08) });
            ui.center(p.label(), r, 11.0, 600, if on { c.on_accent } else { Color::WHITE.alpha(0.9) });
            ui.spot(r, p.label(), 7.0, Act::StudioPreset(p));
        }
        a.cut_top(5.0);
    }
    let (pw, ph, fps) = tl.preset.spec();
    a.cut_top(6.0);
    ui.text(&format!("Canvas: {pw} × {ph} @ {fps} fps"), a.cut_top(20.0), 12.0, 500, Color::WHITE.alpha(0.8));
    ui.text(&format!("Tracks: {} clips · {} audio · {} text · {} markers", tl.clips.len(), tl.audio_tracks.len(), tl.texts.len(), tl.markers.len()), a.cut_top(20.0), 11.5, 400, Color::WHITE.alpha(0.55));
    ui.text(&format!("Save to: {}", wind_cast_platform::record::output_dir(&st.cfg.recording).display()), a.cut_top(20.0), 11.0, 400, Color::WHITE.alpha(0.45));
    a.cut_top(10.0);
    ui.button(a.cut_top(34.0), Some(g::DOWNLOAD), if tl.exporting { "Exporting…" } else { "Render & Export" }, if tl.clips.is_empty() || tl.exporting { Kind::Quiet } else { Kind::Primary }, if tl.exporting { Act::None } else { Act::StudioExport });
}

fn draw_stage(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let tl = &st.studio;
    let total = tl.total_duration();
    ui.p.fill(r, 14.0, rgb(0x06070a));
    ui.p.stroke(r, 14.0, 1.0, Color::WHITE.alpha(0.08));
    let mut inner = r.inset(14.0, 12.0);
    let mut transport = inner.cut_bottom(38.0);
    inner.cut_bottom(8.0);

    // Live frame viewport
    let (pw, ph, _) = tl.preset.spec();
    let aspect = pw as f32 / ph.max(1) as f32;
    let max_h = inner.h.max(80.0);
    let mut vw = max_h * aspect;
    let mut vh = max_h;
    if vw > inner.w {
        vw = inner.w;
        vh = (vw / aspect).max(60.0);
    }
    let vp = inner.center(vw, vh);
    ui.p.fill(vp, 8.0, rgb(0x10131c));
    if let Some((_, bmp)) = &st.studio_frame {
        ui.p.image(bmp, vp, 8.0, 1.0);
    } else if let Some((idx, _)) = tl.clip_at(tl.playhead).or_else(|| tl.selected.map(|i| (i, 0.0))) {
        if let Some(clip) = tl.clips.get(idx) {
            ui.p.fill_gradient(vp, 8.0, &[(0.0, c.accent.alpha(0.24)), (1.0, rgb(0x141824))], false);
            ui.center(&clip.name, rect(vp.x + 12.0, vp.cy() - 22.0, vp.w - 24.0, 22.0), 15.0, 600, Color::WHITE);
            ui.center(
                &format!("{} → {}  ·  {}×{}  ·  {}", fmt_time(clip.start_sec), fmt_time(clip.end_sec), clip.src_w, clip.src_h, clip.effect.label()),
                rect(vp.x + 12.0, vp.cy() + 2.0, vp.w - 24.0, 18.0),
                11.5,
                400,
                Color::WHITE.alpha(0.68),
            );
        }
    } else {
        ui.center("Import a video or click Last Rec to begin editing", vp, 13.5, 500, Color::WHITE.alpha(0.45));
    }

    // Live PiP preview badge if any V2 clip is active
    for clip in tl.clips.iter().filter(|cl| cl.track == 1 && tl.playhead >= cl.timeline_pos && tl.playhead <= cl.timeline_end()) {
        if let Some((px, py, pwid)) = clip.pip {
            let pr = rect(vp.x + vp.w * px, vp.y + vp.h * py, vp.w * pwid, vp.w * pwid * 0.5625);
            ui.p.fill(pr, 6.0, c.accent.alpha(0.32));
            ui.p.stroke(pr, 6.0, 1.5, c.accent);
            ui.center(&format!("PiP: {}", clip.name), pr, 10.5, 600, Color::WHITE);
        }
    }

    // Live Text / Caption overlay preview
    for t in tl.texts.iter().filter(|t| tl.playhead >= t.start_sec && tl.playhead <= t.end_sec) {
        let ty = vp.y + vp.h * t.y_frac.clamp(0.08, 0.92);
        let box_r = rect(vp.x + 24.0, ty - 16.0, vp.w - 48.0, 32.0);
        if t.bg_box {
            ui.p.fill(box_r.center((ui.p.measure(&t.text, 15.0, 600) + 20.0).min(box_r.w), 28.0), 6.0, Color::BLACK.alpha(0.6));
        }
        ui.center(&t.text, box_r, if t.is_caption { 14.0 } else { 19.0 }, 600, Color::WHITE);
    }

    ui.p.stroke(vp, 8.0, 1.0, Color::WHITE.alpha(0.14));

    // Transport controls
    ui.icon_button(transport.cut_left(32.0).center(30.0, 30.0), g::PREV, "Prev marker", Act::StudioMarkerJump(false));
    ui.button(transport.cut_left(44.0).center(40.0, 32.0), Some(if tl.playing { g::PAUSE } else { g::PLAY }), "", Kind::Primary, Act::StudioPlayPause).label = "Play / Pause".into();
    ui.icon_button(transport.cut_left(32.0).center(30.0, 30.0), g::NEXT, "Next marker", Act::StudioMarkerJump(true));
    transport.cut_left(8.0);
    ui.text(&format!("{} / {}", fmt_time(tl.playhead), fmt_time(total)), transport.cut_left(110.0), 12.5, 600, Color::WHITE.alpha(0.92));

    let ff_w = ui.p.measure("Fullscreen play", 13.0, 600) + 46.0;
    ui.button(transport.cut_right(ff_w).center(ff_w, 30.0), Some(g::SCREEN), "Fullscreen play", Kind::Normal, Act::StudioPlayExternal(true));
    transport.cut_right(8.0);

    // Clip quick status badge
    if let Some(sel) = tl.selected.and_then(|i| tl.clips.get(i)) {
        let mut tags = vec![format!("{}×", sel.speed)];
        if sel.rotate_deg != 0 {
            tags.push(format!("{}°", sel.rotate_deg));
        }
        if sel.flip_h {
            tags.push("Flip".into());
        }
        if sel.stabilize {
            tags.push("Stab".into());
        }
        if sel.chroma.enabled {
            tags.push("Key".into());
        }
        if sel.freeze_sec > 0.1 {
            tags.push("Freeze".into());
        }
        ui.right(&tags.join(" · "), transport, 11.5, 600, c.accent);
    }
}

fn draw_toolbar(ui: &mut Ui, mut r: Rect) {
    let tl = &ui.st.studio;
    let c = ui.c;
    // Edit modes on left
    let modes: Vec<(String, bool, Act)> = EditMode::ALL.iter().map(|&m| (m.label().into(), tl.edit_mode == m, Act::StudioEditMode(m))).collect();
    ui.segments(r.cut_left(468.0).center(468.0, 30.0), &modes);
    r.cut_left(10.0);

    let has = tl.selected.is_some();
    let btns: [(Option<char>, &str, Act); 8] = [
        (Some(g::EDIT), "Split", Act::StudioSplit),
        (Some(g::COPY), "Copy", Act::StudioCopy),
        (Some(g::PASTE), "Paste", Act::StudioPaste),
        (None, "Dup", Act::StudioDuplicate),
        (None, "Speed", Act::StudioSpeed),
        (Some(g::REFRESH), "90°", Act::StudioRotate),
        (None, "Flip", Act::StudioFlip),
        (None, "Layer", Act::StudioToggleLayer),
    ];
    for (gl, lbl, act) in btns {
        let w = ui.p.measure(lbl, 12.0, 600) + if gl.is_some() { 38.0 } else { 22.0 };
        if r.w < w + 260.0 {
            break;
        }
        ui.button(r.cut_left(w).center(w, 30.0), gl, lbl, if has { Kind::Normal } else { Kind::Quiet }, if has { act } else { Act::None });
        r.cut_left(4.0);
    }

    // Right side: Del, Ripple Del, Marker, Snap, Zoom
    ui.button(r.cut_right(32.0).center(30.0, 30.0), None, "+", Kind::Normal, Act::StudioZoom(1.25)).label = "Zoom in".into();
    r.cut_right(3.0);
    ui.center(&format!("{:.0}%", tl.zoom * 100.0), r.cut_right(40.0), 11.0, 600, Color::WHITE.alpha(0.7));
    r.cut_right(3.0);
    ui.button(r.cut_right(32.0).center(30.0, 30.0), None, "−", Kind::Normal, Act::StudioZoom(0.8)).label = "Zoom out".into();
    r.cut_right(6.0);
    let snap_r = r.cut_right(54.0).center(54.0, 30.0);
    ui.p.fill(snap_r, 8.0, if tl.snap { c.accent } else { Color::WHITE.alpha(0.08) });
    ui.center("Snap", snap_r, 11.0, 600, if tl.snap { c.on_accent } else { Color::WHITE.alpha(0.8) });
    ui.spot(snap_r, "Toggle magnetic snap", 8.0, Act::StudioSnapToggle);
    r.cut_right(6.0);
    ui.button(r.cut_right(62.0).center(62.0, 30.0), None, "+ Mark", Kind::Normal, Act::StudioMarkerAdd);
    r.cut_right(5.0);
    ui.button(r.cut_right(76.0).center(76.0, 30.0), Some(g::DELETE), "RipDel", if has { Kind::Normal } else { Kind::Quiet }, if has { Act::StudioDelete(true) } else { Act::None });
    r.cut_right(4.0);
    ui.button(r.cut_right(58.0).center(58.0, 30.0), None, "Del", if has { Kind::Normal } else { Kind::Quiet }, if has { Act::StudioDelete(false) } else { Act::None });
}

fn draw_timeline(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let tl = &st.studio;
    let total = tl.total_duration().max(10.0);
    ui.p.fill(r, 14.0, rgb(0x11141d));
    ui.p.stroke(r, 14.0, 1.0, Color::WHITE.alpha(0.08));
    let mut a = r.inset(12.0, 10.0);
    let (pps, _, _) = track_geometry(st, ui.p.area().w, ui.p.area().h);

    // Ruler + markers
    let mut ruler = a.cut_top(24.0);
    ruler.cut_left(LABEL_W);
    let rw = ruler.w.max(40.0);
    let vis_sec = (rw / pps).max(1.0) as f64;
    let step_s = if vis_sec > 60.0 { 10.0 } else if vis_sec > 24.0 { 4.0 } else if vis_sec > 10.0 { 2.0 } else { 1.0 };
    let mut t = 0.0;
    while t <= vis_sec {
        let tx = ruler.x + t as f32 * pps;
        if tx <= ruler.right() {
            ui.p.line(tx, ruler.bottom() - 6.0, tx, ruler.bottom(), 1.0, Color::WHITE.alpha(0.28));
            ui.text(&fmt_time(t), rect(tx + 3.0, ruler.y, 42.0, 16.0), 10.0, 400, Color::WHITE.alpha(0.48));
        }
        t += step_s;
    }
    let scrub_steps = 24;
    let sw = rw / scrub_steps as f32;
    for i in 0..scrub_steps {
        let frac = (i as f64 + 0.0) / scrub_steps as f64;
        ui.spot(rect(ruler.x + i as f32 * sw, ruler.y, sw, ruler.h), "Scrub playhead", 2.0, Act::StudioScrub(vis_sec * frac));
    }
    for m in &tl.markers {
        let mx = ruler.x + m.time_sec as f32 * pps;
        if mx >= ruler.x && mx <= ruler.right() {
            ui.p.fill(rect(mx - 4.0, ruler.y + 1.0, 8.0, 10.0), 2.0, rgb(0xfacc15));
            ui.p.line(mx, ruler.y + 11.0, mx, r.bottom() - 10.0, 1.0, rgb(0xfacc15).alpha(0.35));
        }
    }
    a.cut_top(6.0);

    // Track V2 (PiP / Overlay)
    draw_video_track(ui, a.cut_top(46.0), "V2 PiP", 1, pps, vis_sec);
    a.cut_top(6.0);

    // Track V1 (Base video)
    draw_video_track(ui, a.cut_top(58.0), "V1 VID", 0, pps, vis_sec);
    a.cut_top(6.0);

    // Track TXT (Titles / Captions)
    let mut trow = a.cut_top(34.0);
    ui.text("TEXT", trow.cut_left(LABEL_W), 10.5, 600, Color::WHITE.alpha(0.55));
    ui.p.fill(trow, 8.0, Color::WHITE.alpha(0.04));
    for tx in &tl.texts {
        let x0 = trow.x + tx.start_sec as f32 * pps;
        let x1 = trow.x + tx.end_sec as f32 * pps;
        if x1 > trow.x && x0 < trow.right() {
            let br = rect(x0.max(trow.x), trow.y + 3.0, (x1 - x0).max(24.0).min(trow.right() - x0.max(trow.x)), trow.h - 6.0);
            ui.p.fill(br, 6.0, rgb(0xa78bfa).alpha(0.32));
            ui.p.stroke(br, 6.0, 1.0, rgb(0xa78bfa).alpha(0.7));
            ui.text(&tx.text, br.inset(6.0, 0.0), 10.5, 600, Color::WHITE);
        }
    }
    a.cut_top(6.0);

    // Track A1/A2 (Audio / Music)
    let mut arow = a.cut_top(46.0);
    ui.text("AUDIO", arow.cut_left(LABEL_W), 10.5, 600, Color::WHITE.alpha(0.55));
    ui.p.fill(arow, 8.0, Color::WHITE.alpha(0.04));
    if tl.audio_tracks.is_empty() {
        ui.center("No soundtrack — click Music / SFX in Media tab", arow, 11.0, 400, Color::WHITE.alpha(0.35));
    } else {
        for (i, bg) in tl.audio_tracks.iter().enumerate() {
            let ax = arow.x + bg.start_sec as f32 * pps;
            let aw = (arow.right() - ax).max(60.0);
            let sel = tl.selected_audio == Some(i);
            let br = rect(ax.max(arow.x), arow.y + 4.0, aw.min(arow.right() - ax.max(arow.x)), arow.h - 8.0);
            ui.p.fill(br, 7.0, c.good.alpha(if sel { 0.34 } else { 0.22 }));
            ui.p.stroke(br, 7.0, if sel { 1.6 } else { 1.0 }, c.good.alpha(0.7));
            let mut bi = br.inset(8.0, 0.0);
            ui.icon_button(bi.cut_right(22.0).center(20.0, 20.0), g::CLOSE, "Remove audio", Act::StudioRemoveAudio(i));
            ui.text(&format!("♪ {} ({}%)", bg.name, (bg.volume * 100.0).round() as u32), bi, 11.0, 600, Color::WHITE);
            ui.spot(br, &bg.name, 7.0, Act::StudioSelectAudio(i));
        }
    }

    // Magnetic snap guide line
    if let Some(gs) = tl.snap_guide {
        let sx = ruler.x + gs as f32 * pps;
        if sx >= ruler.x && sx <= ruler.right() {
            ui.p.line(sx, ruler.y, sx, arow.bottom(), 1.5, rgb(0x38bdf8));
        }
    }

    // Red playhead needle
    let _ = total;
    let px = ruler.x + tl.playhead as f32 * pps;
    if px >= ruler.x && px <= ruler.right() {
        ui.p.line(px, ruler.y, px, arow.bottom(), 2.0, c.bad);
        ui.p.circle(px, ruler.y + 5.0, 4.5, c.bad);
    }
}

fn draw_video_track(ui: &mut Ui, mut row: Rect, label: &str, track_id: u8, pps: f32, _vis_sec: f64) {
    let (st, c) = (ui.st, ui.c);
    let tl = &st.studio;
    ui.text(label, row.cut_left(LABEL_W), 10.5, 600, Color::WHITE.alpha(0.55));
    ui.p.fill(row, 8.0, Color::WHITE.alpha(0.04));
    let mut any = false;
    for (i, clip) in tl.clips.iter().enumerate().filter(|(_, cl)| cl.track == track_id) {
        any = true;
        let x0 = row.x + clip.timeline_pos as f32 * pps;
        let cw = (clip.effective_len() as f32 * pps).max(32.0);
        if x0 + cw < row.x || x0 > row.right() {
            continue;
        }
        let cr = rect(x0.max(row.x), row.y + 3.0, cw.min(row.right() - x0.max(row.x)), row.h - 6.0);
        let sel = tl.selected == Some(i);
        let tint = if track_id == 1 { rgb(0x2dd4bf) } else { c.accent };
        ui.p.fill(cr, 7.0, tint.alpha(if sel { 0.38 } else { 0.18 }));
        ui.p.stroke(cr, 7.0, if sel { 1.8 } else { 1.0 }, if sel { tint } else { tint.alpha(0.45) });

        // Left & right draggable trim handles
        let lh = rect(cr.x, cr.y, 9.0, cr.h);
        let rh = rect(cr.right() - 9.0, cr.y, 9.0, cr.h);
        ui.p.fill(rect(cr.x + 2.0, cr.cy() - 9.0, 3.0, 18.0), 1.5, Color::WHITE.alpha(if sel { 0.9 } else { 0.35 }));
        ui.p.fill(rect(cr.right() - 5.0, cr.cy() - 9.0, 3.0, 18.0), 1.5, Color::WHITE.alpha(if sel { 0.9 } else { 0.35 }));

        if cr.w > 54.0 {
            let tag = if clip.transition != Transition::None { format!("{} · {}", clip.name, clip.transition.label()) } else { clip.name.clone() };
            ui.text(&tag, rect(cr.x + 12.0, cr.y + 6.0, cr.w - 24.0, 16.0), 11.0, 600, Color::WHITE);
            ui.text(&format!("{}{}", fmt_time(clip.effective_len()), if clip.freeze_sec > 0.1 { " +FRZ" } else { "" }), rect(cr.x + 12.0, cr.y + 24.0, cr.w - 24.0, 14.0), 10.0, 400, Color::WHITE.alpha(0.65));
        }
        // Body drag/select spot first, then handles on top so edge hits grab trim handles.
        ui.spot(cr.inset(9.0, 0.0), &clip.name, 6.0, Act::StudioSelect(i));
        ui.spot(lh, "Trim start handle", 4.0, Act::StudioTrimStart(-0.25));
        ui.spot(rh, "Trim end handle", 4.0, Act::StudioTrimEnd(0.25));
    }
    if !any {
        ui.center(if track_id == 1 { "Drag clips here for PiP / Green screen overlay" } else { "Import video clips to start" }, row, 10.5, 400, Color::WHITE.alpha(0.32));
    }
}

fn draw_shortcuts_bar(ui: &mut Ui, r: Rect) {
    ui.text(
        "Space Play/Pause · S Split · Del / Shift+Del Ripple · Drag clip/handles Trim & Layer · Ctrl+Z/Y Undo/Redo · Ctrl+C/V/D Copy/Paste/Dup · M Marker · F Fullscreen play · +/- Zoom · Esc Close",
        r.inset(4.0, 0.0),
        10.5,
        400,
        Color::WHITE.alpha(0.45),
    );
}
