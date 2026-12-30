//! Real MLT Framework (v7) XML generator (`.mlt` format used by Shotcut & Kdenlive).
//! Pure Rust, zero OS dependencies. Produces deterministic frame-accurate XML for `melt.exe`.
use crate::editor::{AudioFx, Effect, MaskShape, MediaClip, Timeline};

fn xml_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn to_frames(sec: f64, fps: u32) -> i64 {
    ((sec.max(0.0) * fps as f64).round() as i64).max(0)
}

fn push_prop(buf: &mut String, name: &str, val: &str) {
    buf.push_str(&format!("      <property name=\"{}\">{}</property>\n", xml_esc(name), xml_esc(val)));
}

fn push_clip_filters(buf: &mut String, c: &MediaClip, master_orig_vol: f32, out_f: i64, fps: u32) {
    let mut fid = 0usize;
    let mut next_id = |prefix: &str| {
        fid += 1;
        format!("{prefix}_{}_{fid}", c.id)
    };
    if c.freeze_sec > 0.05 {
        let id = next_id("tpad");
        buf.push_str(&format!("    <filter id=\"{id}\">\n"));
        push_prop(buf, "mlt_service", "avfilter.tpad");
        push_prop(buf, "av.stop_mode", "clone");
        push_prop(buf, "av.stop_duration", &format!("{:.3}", c.freeze_sec));
        buf.push_str("    </filter>\n");
    }
    if !c.crop.is_default() {
        let cw = (1.0 - c.crop.left - c.crop.right).clamp(0.2, 1.0);
        let ch = (1.0 - c.crop.top - c.crop.bottom).clamp(0.2, 1.0);
        let id = next_id("crop");
        buf.push_str(&format!("    <filter id=\"{id}\">\n"));
        push_prop(buf, "mlt_service", "avfilter.crop");
        push_prop(buf, "av.w", &format!("iw*{cw:.3}"));
        push_prop(buf, "av.h", &format!("ih*{ch:.3}"));
        push_prop(buf, "av.x", &format!("iw*{:.3}", c.crop.left.clamp(0.0, 0.4)));
        push_prop(buf, "av.y", &format!("ih*{:.3}", c.crop.top.clamp(0.0, 0.4)));
        buf.push_str("    </filter>\n");
    }
    if c.rotate_deg != 0 {
        let id = next_id("rot");
        buf.push_str(&format!("    <filter id=\"{id}\">\n"));
        push_prop(buf, "mlt_service", "avfilter.rotate");
        push_prop(buf, "av.angle", &format!("{:.4}", (c.rotate_deg as f32).to_radians()));
        buf.push_str("    </filter>\n");
    }
    if c.flip_h {
        let id = next_id("flip");
        buf.push_str(&format!("    <filter id=\"{id}\">\n"));
        push_prop(buf, "mlt_service", "avfilter.hflip");
        buf.push_str("    </filter>\n");
    }
    if c.stabilize {
        let id = next_id("stab");
        buf.push_str(&format!("    <filter id=\"{id}\">\n"));
        push_prop(buf, "mlt_service", "avfilter.deshake");
        buf.push_str("    </filter>\n");
    }
    if !c.color.is_default() {
        let id = next_id("eq");
        buf.push_str(&format!("    <filter id=\"{id}\">\n"));
        push_prop(buf, "mlt_service", "avfilter.eq");
        push_prop(buf, "av.brightness", &format!("{:.3}", c.color.brightness.clamp(-0.5, 0.5)));
        push_prop(buf, "av.contrast", &format!("{:.3}", c.color.contrast.clamp(0.5, 2.0)));
        push_prop(buf, "av.saturation", &format!("{:.3}", c.color.saturation.clamp(0.0, 2.0)));
        push_prop(buf, "av.gamma", &format!("{:.3}", c.color.gamma.clamp(0.5, 2.0)));
        buf.push_str("    </filter>\n");
        if c.color.hue.abs() > 0.5 {
            let hid = next_id("hue");
            buf.push_str(&format!("    <filter id=\"{hid}\">\n"));
            push_prop(buf, "mlt_service", "avfilter.hue");
            push_prop(buf, "av.h", &format!("{:.1}", c.color.hue.clamp(-180.0, 180.0)));
            buf.push_str("    </filter>\n");
        }
    }
    match c.effect {
        Effect::None => {}
        Effect::Grayscale => {
            let id = next_id("fx");
            buf.push_str(&format!("    <filter id=\"{id}\">\n"));
            push_prop(buf, "mlt_service", "greyscale");
            buf.push_str("    </filter>\n");
        }
        Effect::Sepia => {
            let id = next_id("fx");
            buf.push_str(&format!("    <filter id=\"{id}\">\n"));
            push_prop(buf, "mlt_service", "sepia");
            buf.push_str("    </filter>\n");
        }
        Effect::Invert => {
            let id = next_id("fx");
            buf.push_str(&format!("    <filter id=\"{id}\">\n"));
            push_prop(buf, "mlt_service", "invert");
            buf.push_str("    </filter>\n");
        }
        Effect::Blur => {
            let id = next_id("fx");
            buf.push_str(&format!("    <filter id=\"{id}\">\n"));
            push_prop(buf, "mlt_service", "avfilter.gblur");
            push_prop(buf, "av.sigma", "4");
            buf.push_str("    </filter>\n");
        }
        Effect::Sharpen => {
            let id = next_id("fx");
            buf.push_str(&format!("    <filter id=\"{id}\">\n"));
            push_prop(buf, "mlt_service", "avfilter.unsharp");
            buf.push_str("    </filter>\n");
        }
        Effect::Vignette => {
            let id = next_id("fx");
            buf.push_str(&format!("    <filter id=\"{id}\">\n"));
            push_prop(buf, "mlt_service", "avfilter.vignette");
            buf.push_str("    </filter>\n");
        }
        Effect::Warm => {
            let id = next_id("fx");
            buf.push_str(&format!("    <filter id=\"{id}\">\n"));
            push_prop(buf, "mlt_service", "avfilter.colorbalance");
            push_prop(buf, "av.rs", "0.14");
            push_prop(buf, "av.gs", "0.04");
            push_prop(buf, "av.bs", "-0.12");
            buf.push_str("    </filter>\n");
        }
        Effect::Cool => {
            let id = next_id("fx");
            buf.push_str(&format!("    <filter id=\"{id}\">\n"));
            push_prop(buf, "mlt_service", "avfilter.colorbalance");
            push_prop(buf, "av.rs", "-0.10");
            push_prop(buf, "av.gs", "0.02");
            push_prop(buf, "av.bs", "0.14");
            buf.push_str("    </filter>\n");
        }
        Effect::Vintage => {
            let id = next_id("fx");
            buf.push_str(&format!("    <filter id=\"{id}\">\n"));
            push_prop(buf, "mlt_service", "avfilter.curves");
            push_prop(buf, "av.preset", "vintage");
            buf.push_str("    </filter>\n");
        }
    }
    if c.chroma.enabled {
        let hex = c.chroma.hex.trim_start_matches('#');
        let hex = if hex.len() == 6 { hex } else { "00ff00" };
        let id = next_id("chroma");
        buf.push_str(&format!("    <filter id=\"{id}\">\n"));
        push_prop(buf, "mlt_service", "avfilter.colorkey");
        push_prop(buf, "av.color", &format!("0x{hex}"));
        push_prop(buf, "av.similarity", &format!("{:.2}", c.chroma.similarity.clamp(0.05, 0.6)));
        push_prop(buf, "av.blend", &format!("{:.2}", c.chroma.blend.clamp(0.0, 0.4)));
        buf.push_str("    </filter>\n");
    }
    match c.mask {
        MaskShape::None => {}
        MaskShape::Letterbox => {
            for y in ["0", "ih*0.88"] {
                let id = next_id("mask");
                buf.push_str(&format!("    <filter id=\"{id}\">\n"));
                push_prop(buf, "mlt_service", "avfilter.drawbox");
                push_prop(buf, "av.x", "0");
                push_prop(buf, "av.y", y);
                push_prop(buf, "av.w", "iw");
                push_prop(buf, "av.h", "ih*0.12");
                push_prop(buf, "av.color", "black");
                push_prop(buf, "av.t", "fill");
                buf.push_str("    </filter>\n");
            }
        }
        MaskShape::Circle | MaskShape::Rounded => {
            let id = next_id("mask");
            buf.push_str(&format!("    <filter id=\"{id}\">\n"));
            push_prop(buf, "mlt_service", "avfilter.vignette");
            push_prop(buf, "av.angle", if c.mask == MaskShape::Circle { "1.1" } else { "0.65" });
            buf.push_str("    </filter>\n");
        }
    }
    // Fade in / out video opacity using MLT's native `brightness` filter.
    if c.fade_in > 0.05 {
        let fi = to_frames(c.fade_in as f64, fps).min(out_f / 2).max(1);
        let id = next_id("fin");
        buf.push_str(&format!("    <filter id=\"{id}\" in=\"0\" out=\"{fi}\">\n"));
        push_prop(buf, "mlt_service", "brightness");
        push_prop(buf, "level", &format!("0=0;{fi}=1"));
        buf.push_str("    </filter>\n");
    }
    if c.fade_out > 0.05 {
        let fo = to_frames(c.fade_out as f64, fps).min(out_f / 2).max(1);
        let st = (out_f - fo).max(0);
        let id = next_id("fout");
        buf.push_str(&format!("    <filter id=\"{id}\" in=\"{st}\" out=\"{out_f}\">\n"));
        push_prop(buf, "mlt_service", "brightness");
        push_prop(buf, "level", &format!("{st}=1;{out_f}=0"));
        buf.push_str("    </filter>\n");
    }
    // Audio volume / mute / denoise / FX.
    let eff_vol = if c.mute_audio || !c.has_audio { 0.0 } else { (master_orig_vol * c.volume).clamp(0.0, 2.0) };
    if (eff_vol - 1.0).abs() > 0.01 {
        let id = next_id("vol");
        buf.push_str(&format!("    <filter id=\"{id}\">\n"));
        push_prop(buf, "mlt_service", "volume");
        push_prop(buf, "level", &format!("{eff_vol:.2}"));
        buf.push_str("    </filter>\n");
    }
    if c.denoise && eff_vol > 0.01 {
        let id = next_id("dn");
        buf.push_str(&format!("    <filter id=\"{id}\">\n"));
        push_prop(buf, "mlt_service", "avfilter.afftdn");
        push_prop(buf, "av.nf", "-25");
        buf.push_str("    </filter>\n");
    }
    if eff_vol > 0.01 {
        let svc = match c.audio_fx {
            AudioFx::None => None,
            AudioFx::BassBoost => Some(("avfilter.bass", "av.g", "8")),
            AudioFx::Treble => Some(("avfilter.treble", "av.g", "6")),
            AudioFx::Echo => Some(("avfilter.aecho", "av.delays", "120")),
            AudioFx::Radio => Some(("avfilter.highpass", "av.f", "350")),
            AudioFx::Compress => Some(("avfilter.acompressor", "av.ratio", "4")),
        };
        if let Some((m, k, v)) = svc {
            let id = next_id("afx");
            buf.push_str(&format!("    <filter id=\"{id}\">\n"));
            push_prop(buf, "mlt_service", m);
            push_prop(buf, k, v);
            buf.push_str("    </filter>\n");
        }
    }
}

/// Generate a complete, Shotcut/Kdenlive-compatible MLT XML v7 document for `tl`.
pub fn generate_mlt_xml(tl: &Timeline) -> String {
    let (pw, ph, fps) = tl.preset.spec();
    let total_f = to_frames(tl.total_duration().max(1.0), fps).max(fps as i64);
    let mut xml = String::with_capacity(4096);
    xml.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    xml.push_str("<mlt LC_NUMERIC=\"C\" version=\"7.43.0\" title=\"Wind-cast Studio\" producer=\"main_tractor\">\n");
    xml.push_str(&format!(
        "  <profile description=\"Wind-cast Preset\" width=\"{pw}\" height=\"{ph}\" progressive=\"1\" sample_aspect_num=\"1\" sample_aspect_den=\"1\" display_aspect_num=\"{pw}\" display_aspect_den=\"{ph}\" frame_rate_num=\"{fps}\" frame_rate_den=\"1\" colorspace=\"709\"/>\n"
    ));

    // Background black producer.
    xml.push_str(&format!("  <producer id=\"black\" in=\"0\" out=\"{total_f}\">\n"));
    push_prop(&mut xml, "resource", "0");
    push_prop(&mut xml, "mlt_service", "color");
    push_prop(&mut xml, "aspect_ratio", "1");
    xml.push_str("  </producer>\n");

    // Producers for video clips (uses `timewarp:` when speed != 1.0).
    for c in &tl.clips {
        let sp = c.speed.clamp(0.25, 4.0);
        let in_f = to_frames(c.start_sec / sp as f64, fps);
        let out_f = to_frames(c.end_sec / sp as f64, fps).max(in_f + 1);
        xml.push_str(&format!("  <producer id=\"clip_{}\" in=\"{in_f}\" out=\"{out_f}\">\n", c.id));
        if (sp - 1.0).abs() > 0.02 {
            push_prop(&mut xml, "mlt_service", "timewarp");
            push_prop(&mut xml, "warp_speed", &format!("{sp:.3}"));
            push_prop(&mut xml, "warp_resource", &c.path);
            push_prop(&mut xml, "resource", &format!("{sp:.3}:{}", c.path));
        } else {
            push_prop(&mut xml, "resource", &c.path);
        }
        push_clip_filters(&mut xml, c, tl.orig_volume, out_f, fps);
        xml.push_str("  </producer>\n");
    }

    // Producers for audio/BGM tracks.
    for a in &tl.audio_tracks {
        xml.push_str(&format!("  <producer id=\"aud_{}\" in=\"0\" out=\"{total_f}\">\n", a.id));
        push_prop(&mut xml, "resource", &a.path);
        xml.push_str(&format!("    <filter id=\"avol_{}\">\n", a.id));
        push_prop(&mut xml, "mlt_service", "volume");
        push_prop(&mut xml, "level", &format!("{:.2}", a.volume.clamp(0.0, 2.0)));
        xml.push_str("    </filter>\n");
        if a.denoise {
            xml.push_str(&format!("    <filter id=\"adn_{}\">\n", a.id));
            push_prop(&mut xml, "mlt_service", "avfilter.afftdn");
            push_prop(&mut xml, "av.nf", "-25");
            xml.push_str("    </filter>\n");
        }
        xml.push_str("  </producer>\n");
    }

    // Helper to build a frame-accurate playlist with gaps.
    let write_playlist = |xml: &mut String, id: &str, mut items: Vec<(i64, i64, String, i64, i64)>| {
        items.sort_by_key(|x| x.0);
        xml.push_str(&format!("  <playlist id=\"{id}\">\n"));
        let mut cursor = 0i64;
        for (start, _end, prod_id, pin, pout) in items {
            if start > cursor {
                xml.push_str(&format!("    <blank length=\"{}\"/>\n", start - cursor));
                cursor = start;
            }
            let len = (pout - pin).max(1);
            xml.push_str(&format!("    <entry producer=\"{prod_id}\" in=\"{pin}\" out=\"{pout}\"/>\n"));
            cursor += len;
        }
        xml.push_str("  </playlist>\n");
    };

    let v1: Vec<_> = tl
        .clips
        .iter()
        .filter(|c| c.track == 0)
        .map(|c| {
            let sp = c.speed.clamp(0.25, 4.0) as f64;
            let st = to_frames(c.timeline_pos, fps);
            let pin = to_frames(c.start_sec / sp, fps);
            let pout = to_frames(c.end_sec / sp, fps).max(pin + 1);
            (st, st + (pout - pin), format!("clip_{}", c.id), pin, pout)
        })
        .collect();
    let v2: Vec<_> = tl
        .clips
        .iter()
        .filter(|c| c.track == 1)
        .map(|c| {
            let sp = c.speed.clamp(0.25, 4.0) as f64;
            let st = to_frames(c.timeline_pos, fps);
            let pin = to_frames(c.start_sec / sp, fps);
            let pout = to_frames(c.end_sec / sp, fps).max(pin + 1);
            (st, st + (pout - pin), format!("clip_{}", c.id), pin, pout)
        })
        .collect();
    let has_v2 = !v2.is_empty();
    let auds: Vec<_> = tl
        .audio_tracks
        .iter()
        .map(|a| {
            let st = to_frames(a.start_sec, fps);
            let pout = total_f.saturating_sub(st).max(1);
            (st, st + pout, format!("aud_{}", a.id), 0, pout)
        })
        .collect();

    xml.push_str("  <playlist id=\"bg_track\">\n");
    xml.push_str(&format!("    <entry producer=\"black\" in=\"0\" out=\"{total_f}\"/>\n"));
    xml.push_str("  </playlist>\n");
    write_playlist(&mut xml, "playlist_v1", v1);
    if has_v2 {
        write_playlist(&mut xml, "playlist_v2", v2);
    }
    if !auds.is_empty() {
        write_playlist(&mut xml, "playlist_a1", auds);
    }

    // Main multitrack tractor.
    xml.push_str(&format!("  <tractor id=\"main_tractor\" in=\"0\" out=\"{total_f}\">\n"));
    xml.push_str("    <multitrack>\n");
    xml.push_str("      <track producer=\"bg_track\"/>\n");
    xml.push_str("      <track producer=\"playlist_v1\"/>\n");
    if has_v2 {
        xml.push_str("      <track producer=\"playlist_v2\"/>\n");
    }
    if !tl.audio_tracks.is_empty() {
        xml.push_str("      <track producer=\"playlist_a1\" hide=\"video\"/>\n");
    }
    xml.push_str("    </multitrack>\n");

    // Mix audio tracks cleanly + composite V2 PiP over V1 using MLT `qtblend`.
    xml.push_str("    <transition id=\"mix_v1\">\n");
    push_prop(&mut xml, "mlt_service", "mix");
    push_prop(&mut xml, "a_track", "0");
    push_prop(&mut xml, "b_track", "1");
    push_prop(&mut xml, "always_active", "1");
    push_prop(&mut xml, "sum", "1");
    xml.push_str("    </transition>\n");
    xml.push_str("    <transition id=\"comp_v1\">\n");
    push_prop(&mut xml, "mlt_service", "qtblend");
    push_prop(&mut xml, "a_track", "0");
    push_prop(&mut xml, "b_track", "1");
    push_prop(&mut xml, "compositing", "0");
    push_prop(&mut xml, "distort", "0");
    push_prop(&mut xml, "always_active", "1");
    xml.push_str("    </transition>\n");

    if has_v2 {
        let pip = tl.clips.iter().find(|c| c.track == 1).and_then(|c| c.pip).unwrap_or((0.64, 0.06, 0.30));
        let px = (pip.0 * pw as f32).round() as i32;
        let py = (pip.1 * ph as f32).round() as i32;
        let qw = (pip.2 * pw as f32).round() as i32;
        let qh = ((pip.2 * pw as f32) * 0.5625).round() as i32;
        xml.push_str("    <transition id=\"comp_v2\">\n");
        push_prop(&mut xml, "mlt_service", "qtblend");
        push_prop(&mut xml, "a_track", "1");
        push_prop(&mut xml, "b_track", "2");
        push_prop(&mut xml, "rect", &format!("{px} {py} {qw} {qh} 1"));
        push_prop(&mut xml, "compositing", "0");
        push_prop(&mut xml, "always_active", "1");
        xml.push_str("    </transition>\n");
        xml.push_str("    <transition id=\"mix_v2\">\n");
        push_prop(&mut xml, "mlt_service", "mix");
        push_prop(&mut xml, "a_track", "1");
        push_prop(&mut xml, "b_track", "2");
        push_prop(&mut xml, "always_active", "1");
        push_prop(&mut xml, "sum", "1");
        xml.push_str("    </transition>\n");
    }
    if !tl.audio_tracks.is_empty() {
        let b_track = if has_v2 { 3 } else { 2 };
        xml.push_str("    <transition id=\"mix_a1\">\n");
        push_prop(&mut xml, "mlt_service", "mix");
        push_prop(&mut xml, "a_track", "1");
        push_prop(&mut xml, "b_track", &b_track.to_string());
        push_prop(&mut xml, "always_active", "1");
        push_prop(&mut xml, "sum", "1");
        xml.push_str("    </transition>\n");
    }

    // Text / Title / Caption overlays via native MLT `dynamictext`.
    for t in &tl.texts {
        let inf = to_frames(t.start_sec, fps);
        let outf = to_frames(t.end_sec, fps).max(inf + 1);
        let hex = t.color_hex.trim_start_matches('#');
        let col = if hex.len() == 6 { hex } else { "ffffff" };
        let valign = if t.y_frac > 0.65 { "bottom" } else if t.y_frac < 0.35 { "top" } else { "middle" };
        xml.push_str(&format!("    <filter id=\"txt_{}\" in=\"{inf}\" out=\"{outf}\">\n", t.id));
        push_prop(&mut xml, "mlt_service", "dynamictext");
        push_prop(&mut xml, "argument", &t.text);
        push_prop(&mut xml, "size", &t.size.clamp(16, 160).to_string());
        push_prop(&mut xml, "fgcolour", &format!("#ff{col}"));
        push_prop(&mut xml, "bgcolour", if t.bg_box { "#88000000" } else { "#00000000" });
        push_prop(&mut xml, "halign", "center");
        push_prop(&mut xml, "valign", valign);
        push_prop(&mut xml, "pad", "10");
        xml.push_str("    </filter>\n");
    }

    // Markers / Chapters metadata.
    if !tl.markers.is_empty() {
        for (i, m) in tl.markers.iter().enumerate() {
            let f = to_frames(m.time_sec, fps);
            push_prop(&mut xml, &format!("windcast:marker:{i}"), &format!("{f}:{}", m.label));
        }
    }

    xml.push_str("  </tractor>\n");
    xml.push_str("</mlt>\n");
    xml
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_shotcut_compatible_mlt_xml() {
        let mut tl = Timeline::default();
        tl.add_clip(r"C:\Videos\clip & 1.mp4".into(), "Clip <1>".into(), 5.0, true, 1920, 1080);
        tl.clips[0].speed = 1.5;
        tl.clips[0].effect = Effect::Warm;
        tl.clips[0].chroma.enabled = true;
        tl.clips[0].stabilize = true;
        tl.add_clip(r"C:\Videos\pip.mp4".into(), "PiP".into(), 3.0, false, 640, 360);
        tl.clips[1].track = 1;
        tl.clips[1].timeline_pos = 1.0;
        tl.clips[1].pip = Some((0.6, 0.06, 0.3));
        tl.add_text("Hello & Welcome".into(), false);
        tl.add_marker("Intro".into());
        tl.set_audio(r"C:\Music\bgm.mp3".into(), "BGM".into());
        let xml = generate_mlt_xml(&tl);
        assert!(xml.contains("<mlt LC_NUMERIC=\"C\""));
        assert!(xml.contains("clip &amp; 1.mp4"));
        assert!(xml.contains("timewarp"));
        assert!(xml.contains("avfilter.colorbalance"));
        assert!(xml.contains("avfilter.colorkey"));
        assert!(xml.contains("avfilter.deshake"));
        assert!(xml.contains("playlist_v2"));
        assert!(xml.contains("dynamictext"));
        assert!(xml.contains("Hello &amp; Welcome"));
        assert!(xml.contains("windcast:marker:0"));
        assert!(xml.contains("playlist_a1"));
    }
}
