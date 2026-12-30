//! Desktop widget skins inspired by minimal Rainmeter layouts:
//! - Top-left minimal web links
//! - Top-right oversized thin clock with large translucent AM/PM watermark & date
//! - Mid-left staggered octagon/hexagon thin-outline stat meters (R.Bin, RAM, CPU)
//! - Bottom-left minimal media player with circular controls & thin progress bar
//! - Bottom-right minimal folder dock
use crate::state::{Act, State, What};
use crate::ui::Ui;
use wind_cast_compose::{Align, TextStyle};
use wind_cast_core::color::{rgb, Color};
use wind_cast_core::config::{Clock, Island};
use wind_cast_core::date::{minutes, Date};
use wind_cast_core::i18n::{month, weekday_short};
use wind_cast_core::skins::{fmt_time, widget_rect, SkinLink, SkinPreset, SkinsConfig, WidgetKind};
use wind_cast_core::{rect, Rect};
use wind_cast_platform::media::Cmd;

struct SkinColors {
    fg: Color,
    dim: Color,
    watermark: Color,
    outline: Color,
    accent: Color,
    shadow: Color,
    plate: Option<(Color, Color)>, // (fill, rim)
}

fn colors(st: &State, cfg: &SkinsConfig) -> SkinColors {
    let op = cfg.opacity;
    let white = Color::WHITE;
    let sh = if cfg.shadow && cfg.preset != SkinPreset::FrostedGlass {
        Color::BLACK.alpha(0.58 * op)
    } else {
        Color::BLACK.alpha(0.0)
    };
    match cfg.preset {
        SkinPreset::MinimalBridge => SkinColors {
            fg: white.alpha(0.95 * op),
            dim: white.alpha(0.76 * op),
            watermark: white.alpha(0.20 * op),
            outline: white.alpha(0.84 * op),
            accent: white.alpha(0.98 * op),
            shadow: sh,
            plate: None,
        },
        SkinPreset::FrostedGlass => {
            let base = if st.pal.dark { rgb(0x10131a).alpha(0.46 * op) } else { white.alpha(0.50 * op) };
            let rim = if st.pal.dark { white.alpha(0.22 * op) } else { Color::BLACK.alpha(0.14 * op) };
            let fg = if st.pal.dark { white.alpha(0.95 * op) } else { rgb(0x14171f).alpha(0.95 * op) };
            SkinColors {
                fg,
                dim: fg.alpha(0.72 * op),
                watermark: fg.alpha(0.15 * op),
                outline: fg.alpha(0.70 * op),
                accent: st.accent.alpha(0.95 * op),
                shadow: Color::BLACK.alpha(0.0),
                plate: Some((base, rim)),
            }
        }
        SkinPreset::AccentWire => SkinColors {
            fg: white.alpha(0.96 * op),
            dim: white.alpha(0.78 * op),
            watermark: st.accent.alpha(0.24 * op),
            outline: white.alpha(0.45 * op),
            accent: st.accent.alpha(0.96 * op),
            shadow: sh,
            plate: Some((rgb(0x0b0e14).alpha(0.28 * op), st.accent.alpha(0.32 * op))),
        },
    }
}

fn draw_plate(ui: &mut Ui, r: Rect, rad: f32, sc: &SkinColors) {
    if let Some((fill, rim)) = sc.plate {
        ui.p.fill(r, rad, fill);
        ui.p.stroke(r, rad, 1.0, rim);
    }
}

/// Draw all enabled desktop widgets across a `(sw, sh)` logical canvas.
pub fn draw_all(ui: &mut Ui, sw: f32, sh: f32) {
    let cfg = ui.st.skins.clone();
    if !cfg.enabled {
        return;
    }
    for kind in WidgetKind::ALL {
        let p = cfg.placement(kind);
        if !p.enabled {
            continue;
        }
        let r = widget_rect(kind, p, sw, sh);
        draw_widget(ui, kind, r);
    }
    draw_imported(ui, &cfg);
}

/// Public entry for compact imported-only desktop layer rendering.
pub fn draw_imported_only(ui: &mut Ui) {
    let cfg = ui.st.skins.clone();
    draw_imported(ui, &cfg);
}

/// Render skins imported directly from Rainmeter `.ini` / `.rmskin` files.
fn draw_imported(ui: &mut Ui, cfg: &SkinsConfig) {
    use wind_cast_core::rainmeter::MeasureKind;
    let st = ui.st;
    let op = cfg.opacity;
    let shadow = if cfg.shadow { Color::BLACK.alpha(0.55 * op) } else { Color::BLACK.alpha(0.0) };
    let ram_pct = if st.stats.mem_total > 0 { (st.stats.mem_used as f32 / st.stats.mem_total as f32 * 100.0).round() as u32 } else { 0 };
    let cpu_pct = (st.stats.cpu * 100.0).round() as u32;
    let day = Date::of(st.now);
    let mins = minutes(st.now);
    let time_str = format!("{:02}:{:02}", mins / 60, mins % 60);

    for skin in cfg.imported.iter().filter(|s| s.enabled) {
        for m in &skin.meters {
            let val = match m.measure {
                MeasureKind::Static => String::new(),
                MeasureKind::Time => format!("{time_str} · {} {}", month(day.m), day.d),
                MeasureKind::Cpu => cpu_pct.to_string(),
                MeasureKind::Ram => ram_pct.to_string(),
                MeasureKind::RecycleBin => st.stats.recycle_bin.to_string(),
                MeasureKind::MediaTitle => st.track.as_ref().map_or("—".into(), |t| t.title.clone()),
                MeasureKind::MediaArtist => st.track.as_ref().map_or("—".into(), |t| t.artist.clone()),
            };
            let rendered = if m.measure == MeasureKind::Static {
                m.text.clone()
            } else if m.text.contains("%1") {
                m.text.replace("%1", &val)
            } else {
                val
            };
            let col = m.color.as_deref().and_then(Color::parse).unwrap_or(Color::WHITE).alpha(op);
            let w = (ui.p.measure(&rendered, m.font_size, 300) + 12.0).max(40.0);
            let r = rect(skin.x + m.x, skin.y + m.y, w, m.font_size * 1.4);
            if let Some(act) = &m.action {
                ui.spot(r, &rendered, 6.0, Act::Url(act.clone()));
            }
            ui.p.text_shadow(
                &rendered,
                r,
                TextStyle { size: m.font_size, weight: 300, align: Align::Left, color: col, wrap: false },
                shadow,
                (0.0, 1.2),
            );
        }
    }
}

/// Draw a single skin widget inside `r`.
pub fn draw_widget(ui: &mut Ui, kind: WidgetKind, r: Rect) {
    let cfg = ui.st.skins.clone();
    let sc = colors(ui.st, &cfg);
    match kind {
        WidgetKind::WebLinks => draw_links(ui, r, &cfg.web_links, &sc, Align::Left),
        WidgetKind::FolderDock => draw_links(ui, r, &cfg.folder_links, &sc, Align::Right),
        WidgetKind::WatermarkClock => draw_clock(ui, r, &sc),
        WidgetKind::PolyMeters => draw_meters(ui, r, &cfg, &sc),
        WidgetKind::MiniPlayer => draw_player(ui, r, &sc),
    }
}

fn draw_links(ui: &mut Ui, r: Rect, links: &[SkinLink], sc: &SkinColors, align: Align) {
    if links.is_empty() {
        return;
    }
    let scale = (r.h / 38.0).clamp(0.65, 1.6);
    let size = 18.5 * scale;
    let gap = 26.0 * scale;
    let widths: Vec<f32> = links.iter().map(|l| ui.p.measure(&l.label, size, 300) + 6.0 * scale).collect();
    let total = widths.iter().sum::<f32>() + gap * (links.len().saturating_sub(1)) as f32;
    if sc.plate.is_some() {
        let px = match align {
            Align::Right => r.right() - total - 24.0 * scale,
            Align::Center => r.cx() - total * 0.5 - 12.0 * scale,
            Align::Left => r.x,
        };
        draw_plate(ui, rect(px, r.y, total + 24.0 * scale, r.h), r.h * 0.5, sc);
    }
    let mut x = match align {
        Align::Left => r.x + if sc.plate.is_some() { 12.0 * scale } else { 0.0 },
        Align::Right => r.right() - total - if sc.plate.is_some() { 12.0 * scale } else { 0.0 },
        Align::Center => r.cx() - total * 0.5,
    };
    for (link, w) in links.iter().zip(widths) {
        let item = rect(x, r.y, w, r.h);
        ui.spot(item, &link.label, 6.0, Act::Url(link.target.clone()));
        ui.p.text_shadow(
            &link.label,
            item,
            TextStyle { size, weight: 300, align: Align::Center, color: sc.fg, wrap: false },
            sc.shadow,
            (0.0, 1.2),
        );
        x += w + gap;
    }
}

fn draw_clock(ui: &mut Ui, r: Rect, sc: &SkinColors) {
    let s = (r.w / 340.0).clamp(0.65, 1.6);
    draw_plate(ui, r, 18.0 * s, sc);
    let pad = if sc.plate.is_some() { 18.0 * s } else { 4.0 * s };
    let inner = r.inset(pad, pad * 0.6);

    let st = ui.st;
    let day = Date::of(st.now);
    let mins = minutes(st.now);
    let h24 = mins / 60;
    let m = mins % 60;
    let use_24 = match st.cfg.general.clock {
        Clock::Auto => st.look.h24,
        Clock::H24 => true,
        Clock::H12 => false,
    };
    let (time_txt, mark) = if use_24 {
        (format!("{h24:02}:{m:02}"), weekday_short(day.weekday()).to_uppercase())
    } else {
        let h12 = match h24 % 12 {
            0 => 12,
            h => h,
        };
        (format!("{h12:02}:{m:02}"), if h24 < 12 { "AM".into() } else { "PM".into() })
    };

    // Click clock area to open Home / Calendar.
    ui.spot(r, &time_txt, 14.0, Act::Toggle(What::Home));

    // Giant translucent AM/PM (or weekday) watermark centered behind the time digits.
    let mark_box = rect(inner.x, inner.y - 6.0 * s, inner.w - 18.0 * s, 108.0 * s);
    ui.p.text(
        &mark,
        mark_box,
        TextStyle { size: 102.0 * s, weight: 300, align: Align::Right, color: sc.watermark, wrap: false },
    );

    // Oversized crisp thin-weight digital clock centered over watermark.
    let time_box = rect(inner.x, inner.y + 8.0 * s, inner.w, 84.0 * s);
    ui.p.text_shadow(
        &time_txt,
        time_box,
        TextStyle { size: 74.0 * s, weight: 300, align: Align::Right, color: sc.fg, wrap: false },
        sc.shadow,
        (0.0, 2.0),
    );

    // Clean formatted date underneath: e.g. "September 15'".
    let date_txt = format!("{} {:02}'", month(day.m), day.d);
    let date_box = rect(inner.x, inner.y + 98.0 * s, inner.w, 42.0 * s);
    ui.p.text_shadow(
        &date_txt,
        date_box,
        TextStyle { size: 28.0 * s, weight: 300, align: Align::Right, color: sc.dim, wrap: false },
        sc.shadow,
        (0.0, 1.5),
    );
}

fn draw_meters(ui: &mut Ui, r: Rect, cfg: &SkinsConfig, sc: &SkinColors) {
    let s = (r.w / 220.0).clamp(0.65, 1.6);
    draw_plate(ui, r, 20.0 * s, sc);
    let st = ui.st;
    let sides = cfg.polygon_sides as usize;
    let rot = if sides == 8 { -67.5 } else { -90.0 };
    let rad = 28.0 * s;

    let ram_frac = if st.stats.mem_total > 0 { st.stats.mem_used as f32 / st.stats.mem_total as f32 } else { 0.0 };
    let cpu_frac = st.stats.cpu.clamp(0.0, 1.0);
    let bin = st.stats.recycle_bin;
    let bin_frac = (bin.min(100) as f32) / 100.0;

    let items: [(&str, String, f32, (f32, f32), (f32, f32), Act); 3] = [
        (
            "R.Bin",
            bin.to_string(),
            bin_frac,
            (r.x + 48.0 * s, r.y + 46.0 * s),
            (r.x + 76.0 * s, r.y + 12.0 * s),
            Act::Url("shell:RecycleBinFolder".into()),
        ),
        (
            "RAM",
            format!("{}%", (ram_frac * 100.0).round() as u32),
            ram_frac,
            (r.x + 132.0 * s, r.y + 128.0 * s),
            (r.x + 160.0 * s, r.y + 94.0 * s),
            Act::Toggle(What::Widget(Island::Memory)),
        ),
        (
            "CPU",
            format!("{}%", (cpu_frac * 100.0).round() as u32),
            cpu_frac,
            (r.x + 48.0 * s, r.y + 210.0 * s),
            (r.x + 74.0 * s, r.y + 230.0 * s),
            Act::Toggle(What::Widget(Island::Cpu)),
        ),
    ];

    for (label, value, frac, (cx, cy), (lx, ly), act) in items {
        let hit = rect(cx - rad - 6.0 * s, cy - rad - 6.0 * s, (rad + 6.0 * s) * 2.0, (rad + 6.0 * s) * 2.0);
        ui.spot(hit, label, rad, act);
        // Subtle base wireframe + inner sheen fill + active perimeter meter stroke.
        ui.p.polygon(cx, cy, rad, sides, rot, 1.4 * s, sc.outline.alpha(sc.outline.a * 0.45), Some(Color::BLACK.alpha(0.14 * cfg.opacity)));
        ui.p.polygon_meter(cx, cy, rad, sides, rot, 2.2 * s, frac.max(0.02), sc.accent);
        ui.p.text_shadow(
            &value,
            rect(cx - rad, cy - 12.0 * s, rad * 2.0, 24.0 * s),
            TextStyle { size: 15.0 * s, weight: 400, align: Align::Center, color: sc.fg, wrap: false },
            sc.shadow,
            (0.0, 1.0),
        );
        ui.p.text_shadow(
            label,
            rect(lx, ly, 76.0 * s, 20.0 * s),
            TextStyle { size: 13.5 * s, weight: 300, align: Align::Left, color: sc.fg, wrap: false },
            sc.shadow,
            (0.0, 1.0),
        );
    }
}

fn draw_player(ui: &mut Ui, r: Rect, sc: &SkinColors) {
    let s = (r.w / 340.0).clamp(0.65, 1.6);
    draw_plate(ui, r, 18.0 * s, sc);
    let pad = if sc.plate.is_some() { 16.0 * s } else { 2.0 * s };
    let inner = r.inset(pad, pad * 0.5);

    let (title, playing, pos, dur) = match &ui.st.track {
        Some(t) => {
            let full = if t.artist.is_empty() {
                t.title.to_uppercase()
            } else {
                format!("{}-{}", t.artist.to_uppercase(), t.title.to_uppercase())
            };
            (full, t.playing, t.now().max(0.0), t.duration.max(0.0))
        }
        None => ("NO MEDIA PLAYING".into(), false, 0.0, 0.0),
    };

    // Track title line.
    ui.p.text_shadow(
        &title,
        rect(inner.x, inner.y + 4.0 * s, inner.w, 26.0 * s),
        TextStyle { size: 17.0 * s, weight: 300, align: Align::Center, color: sc.fg, wrap: false },
        sc.shadow,
        (0.0, 1.2),
    );

    // Circular media controls: Prev (small), Play/Pause (large), Next (small).
    let cy = inner.y + 56.0 * s;
    let cx = inner.cx();
    let r_big = 19.0 * s;
    let r_sm = 12.5 * s;
    let gap = 38.0 * s;

    let prev_r = rect(cx - gap - r_sm, cy - r_sm, r_sm * 2.0, r_sm * 2.0);
    ui.spot(prev_r, "Previous track", r_sm, Act::Media(Cmd::Prev));
    ui.p.stroke_circle(cx - gap, cy, r_sm, 1.5 * s, sc.outline);
    ui.p.arrow_glyph(cx - gap, cy, 11.0 * s, false, sc.fg);

    let play_r = rect(cx - r_big, cy - r_big, r_big * 2.0, r_big * 2.0);
    ui.spot(play_r, if playing { "Pause" } else { "Play" }, r_big, Act::Media(Cmd::Toggle));
    ui.p.stroke_circle(cx, cy, r_big, 1.7 * s, sc.accent);
    if playing {
        ui.p.pause_bars(cx, cy, 13.0 * s, sc.fg);
    } else {
        ui.p.triangle_play(cx, cy, 13.0 * s, sc.fg);
    }

    let next_r = rect(cx + gap - r_sm, cy - r_sm, r_sm * 2.0, r_sm * 2.0);
    ui.spot(next_r, "Next track", r_sm, Act::Media(Cmd::Next));
    ui.p.stroke_circle(cx + gap, cy, r_sm, 1.5 * s, sc.outline);
    ui.p.arrow_glyph(cx + gap, cy, 11.0 * s, true, sc.fg);

    // Progress bar + elapsed/total timestamps.
    let by = inner.bottom() - 16.0 * s;
    let tw = 48.0 * s;
    let cur_txt = fmt_time(pos);
    let tot_txt = fmt_time(dur);
    ui.p.text_shadow(
        &cur_txt,
        rect(inner.x, by - 9.0 * s, tw, 18.0 * s),
        TextStyle { size: 12.5 * s, weight: 400, align: Align::Left, color: sc.fg, wrap: false },
        sc.shadow,
        (0.0, 1.0),
    );
    ui.p.text_shadow(
        &tot_txt,
        rect(inner.right() - tw, by - 9.0 * s, tw, 18.0 * s),
        TextStyle { size: 12.5 * s, weight: 400, align: Align::Right, color: sc.fg, wrap: false },
        sc.shadow,
        (0.0, 1.0),
    );
    let bar_x1 = inner.x + tw + 10.0 * s;
    let bar_x2 = inner.right() - tw - 10.0 * s;
    let frac = if dur > 0.0 { (pos / dur).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let mid_x = bar_x1 + (bar_x2 - bar_x1) * frac;
    ui.p.line(bar_x1, by, bar_x2, by, 2.0 * s, sc.outline.alpha(sc.outline.a * 0.40));
    if frac > 0.005 {
        ui.p.line(bar_x1, by, mid_x, by, 2.4 * s, sc.accent);
    }
}

/// Visual edit-mode overlay: outline boxes, widget labels, and magnetic snap guide lines.
pub fn draw_edit_overlay(ui: &mut Ui, sw: f32, sh: f32, guides: (Option<f32>, Option<f32>)) {
    let accent = ui.st.accent;
    if let Some(gx) = guides.0 {
        ui.p.line(gx, 0.0, gx, sh, 1.5, accent.alpha(0.75));
    }
    if let Some(gy) = guides.1 {
        ui.p.line(0.0, gy, sw, gy, 1.5, accent.alpha(0.75));
    }
    for kind in WidgetKind::ALL {
        let pl = ui.st.skins.placement(kind);
        if !pl.enabled {
            continue;
        }
        let r = widget_rect(kind, pl, sw, sh);
        ui.p.fill(r, 12.0, accent.alpha(0.08));
        ui.p.stroke(r, 12.0, 1.5, accent.alpha(0.85));
        let label = match kind {
            WidgetKind::WebLinks => "Web links",
            WidgetKind::WatermarkClock => "Clock",
            WidgetKind::PolyMeters => "Meters",
            WidgetKind::MiniPlayer => "Player",
            WidgetKind::FolderDock => "Folder dock",
        };
        let pill_w = ui.p.measure(label, 11.0, 600) + 16.0;
        let badge = rect(r.x + 8.0, (r.y - 10.0).max(4.0), pill_w, 20.0);
        ui.p.fill(badge, 10.0, accent.alpha(0.92));
        ui.p.text(label, badge, TextStyle { size: 11.0, weight: 600, align: Align::Center, color: rgb(0x101014), wrap: false });
    }
    // Bottom-center floating hint pill (keeps all corner widget boxes unobstructed).
    let hint = "Drag widgets to move · Snaps to edges & center · Close edit mode in Settings → Skins";
    let hw = ui.p.measure(hint, 12.5, 500) + 32.0;
    let hr = rect((sw - hw) * 0.5, sh - 52.0, hw, 32.0);
    ui.p.fill(hr, 16.0, rgb(0x10141c).alpha(0.82));
    ui.p.stroke(hr, 16.0, 1.0, accent.alpha(0.55));
    ui.p.text(hint, hr, TextStyle { size: 12.5, weight: 500, align: Align::Center, color: Color::WHITE.alpha(0.95), wrap: false });
}
