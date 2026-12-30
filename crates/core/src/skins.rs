//! Desktop widget skins inspired by minimal Rainmeter layouts.
//! Pure data model, defaults, anchoring math, and TOML persistence (zero OS dependencies).
use crate::{rect, Rect};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SkinPreset {
    /// Clean thin typography, translucent AM/PM watermark, octagon wireframe meters.
    #[default]
    MinimalBridge,
    /// Soft frosted pill backplates behind each widget group.
    FrostedGlass,
    /// Crisp accent-tinted outlines with subtle dark veil.
    AccentWire,
}
impl SkinPreset {
    pub const ALL: &'static [SkinPreset] = &[SkinPreset::MinimalBridge, SkinPreset::FrostedGlass, SkinPreset::AccentWire];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    #[default]
    TopLeft,
    TopRight,
    MidLeft,
    MidRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WidgetKind {
    WebLinks,
    WatermarkClock,
    PolyMeters,
    MiniPlayer,
    FolderDock,
}
impl WidgetKind {
    pub const ALL: [WidgetKind; 5] = [
        WidgetKind::WebLinks,
        WidgetKind::WatermarkClock,
        WidgetKind::PolyMeters,
        WidgetKind::MiniPlayer,
        WidgetKind::FolderDock,
    ];
    /// Base logical bounding box `(w, h)` at `scale = 1.0`.
    pub fn base_size(self) -> (f32, f32) {
        match self {
            WidgetKind::WebLinks => (460.0, 38.0),
            WidgetKind::WatermarkClock => (340.0, 178.0),
            WidgetKind::PolyMeters => (220.0, 260.0),
            WidgetKind::MiniPlayer => (340.0, 118.0),
            WidgetKind::FolderDock => (490.0, 40.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SkinLink {
    pub label: String,
    pub target: String,
}
impl Default for SkinLink {
    fn default() -> Self {
        Self { label: String::new(), target: String::new() }
    }
}
impl SkinLink {
    pub fn new(label: &str, target: &str) -> Self {
        Self { label: label.into(), target: target.into() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetPlacement {
    pub enabled: bool,
    pub anchor: Anchor,
    /// Offset in logical pixels from the anchored corner/edge.
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
}
impl Default for WidgetPlacement {
    fn default() -> Self {
        Self { enabled: true, anchor: Anchor::TopLeft, dx: 0.0, dy: 0.0, scale: 1.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SkinsConfig {
    pub enabled: bool,
    pub preset: SkinPreset,
    /// Overall opacity of skin strokes & text (`0.25..=1.0`).
    pub opacity: f32,
    /// Subtle dark/light drop shadow behind text for legibility on any wallpaper.
    pub shadow: bool,
    /// Polygon sides for stat meters (8 = octagon, 6 = hexagon).
    pub polygon_sides: u8,
    pub web_links: Vec<SkinLink>,
    pub folder_links: Vec<SkinLink>,
    /// Skins imported directly from Rainmeter `.ini` / `.rmskin` files.
    pub imported: Vec<crate::rainmeter::ImportedSkin>,
    pub links: WidgetPlacement,
    pub clock: WidgetPlacement,
    pub meters: WidgetPlacement,
    pub player: WidgetPlacement,
    pub dock: WidgetPlacement,
}

impl Default for SkinsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            preset: SkinPreset::MinimalBridge,
            opacity: 0.94,
            shadow: true,
            polygon_sides: 8,
            web_links: vec![
                SkinLink::new("Facebook", "https://www.facebook.com"),
                SkinLink::new("Twitter", "https://x.com"),
                SkinLink::new("DeviantArt", "https://www.deviantart.com"),
                SkinLink::new("YouTube", "https://www.youtube.com"),
            ],
            folder_links: vec![
                SkinLink::new("Documents", "shell:Personal"),
                SkinLink::new("Videos", "shell:My Video"),
                SkinLink::new("Pictures", "shell:My Pictures"),
                SkinLink::new("Music", "shell:My Music"),
                SkinLink::new("Computer", "shell:MyComputerFolder"),
            ],
            imported: vec![],
            links: WidgetPlacement { enabled: true, anchor: Anchor::TopLeft, dx: 44.0, dy: 28.0, scale: 1.0 },
            clock: WidgetPlacement { enabled: true, anchor: Anchor::TopRight, dx: -44.0, dy: 26.0, scale: 1.0 },
            meters: WidgetPlacement { enabled: true, anchor: Anchor::MidLeft, dx: 36.0, dy: 20.0, scale: 1.0 },
            player: WidgetPlacement { enabled: true, anchor: Anchor::BottomLeft, dx: 44.0, dy: -66.0, scale: 1.0 },
            dock: WidgetPlacement { enabled: true, anchor: Anchor::BottomRight, dx: -44.0, dy: -64.0, scale: 1.0 },
        }
    }
}

impl SkinsConfig {
    pub fn placement(&self, k: WidgetKind) -> &WidgetPlacement {
        match k {
            WidgetKind::WebLinks => &self.links,
            WidgetKind::WatermarkClock => &self.clock,
            WidgetKind::PolyMeters => &self.meters,
            WidgetKind::MiniPlayer => &self.player,
            WidgetKind::FolderDock => &self.dock,
        }
    }
    pub fn placement_mut(&mut self, k: WidgetKind) -> &mut WidgetPlacement {
        match k {
            WidgetKind::WebLinks => &mut self.links,
            WidgetKind::WatermarkClock => &mut self.clock,
            WidgetKind::PolyMeters => &mut self.meters,
            WidgetKind::MiniPlayer => &mut self.player,
            WidgetKind::FolderDock => &mut self.dock,
        }
    }
    pub fn repair(&mut self) {
        self.opacity = self.opacity.clamp(0.25, 1.0);
        self.polygon_sides = self.polygon_sides.clamp(3, 12);
        for k in WidgetKind::ALL {
            let p = self.placement_mut(k);
            p.scale = p.scale.clamp(0.65, 1.6);
            if !p.dx.is_finite() {
                p.dx = 0.0;
            }
            if !p.dy.is_finite() {
                p.dy = 0.0;
            }
        }
        self.web_links.retain(|l| !l.label.trim().is_empty() && !l.target.trim().is_empty());
        self.folder_links.retain(|l| !l.label.trim().is_empty() && !l.target.trim().is_empty());
    }
    pub fn parse(text: &str) -> Self {
        let mut s: SkinsConfig = toml::from_str(text).unwrap_or_default();
        s.repair();
        s
    }
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(t) => Self::parse(&t),
            Err(_) => Self::default(),
        }
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).unwrap_or_default();
        crate::store::write_atomic(path, text.as_bytes())
    }
}

/// Compute screen-space logical rectangle for a widget on a `(sw, sh)` canvas.
pub fn widget_rect(kind: WidgetKind, p: &WidgetPlacement, sw: f32, sh: f32) -> Rect {
    let (bw, bh) = kind.base_size();
    let (w, h) = (bw * p.scale, bh * p.scale);
    let (x, y) = match p.anchor {
        Anchor::TopLeft => (p.dx, p.dy),
        Anchor::TopRight => (sw - w + p.dx, p.dy),
        Anchor::MidLeft => (p.dx, (sh - h) * 0.5 + p.dy),
        Anchor::MidRight => (sw - w + p.dx, (sh - h) * 0.5 + p.dy),
        Anchor::BottomLeft => (p.dx, sh - h + p.dy),
        Anchor::BottomRight => (sw - w + p.dx, sh - h + p.dy),
    };
    rect(x.clamp(4.0, (sw - w - 4.0).max(4.0)), y.clamp(4.0, (sh - h - 4.0).max(4.0)), w, h)
}

/// Format seconds as `MM:SS` (or `H:MM:SS` when >= 1 hour).
pub fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// Convert a dragged widget top-left `(rx, ry)` back into `(Anchor, dx, dy)` with soft magnetic
/// snapping to screen edges/margins and horizontal/vertical centerlines.
pub fn snap_widget(kind: WidgetKind, scale: f32, mut rx: f32, mut ry: f32, sw: f32, sh: f32) -> (Anchor, f32, f32, Option<f32>, Option<f32>) {
    let (bw, bh) = kind.base_size();
    let (w, h) = (bw * scale, bh * scale);
    let mut gx = None;
    let mut gy = None;
    const THRESH: f32 = 12.0;

    // Horizontal snap: nearest margin within THRESH, else centerline.
    let mut best_dx = THRESH + 1.0;
    for m in [24.0, 36.0, 44.0] {
        let dl = (rx - m).abs();
        if dl <= THRESH && dl < best_dx {
            best_dx = dl;
            gx = Some(m);
        }
        let dr = ((rx + w) - (sw - m)).abs();
        if dr <= THRESH && dr < best_dx {
            best_dx = dr;
            gx = Some(sw - m);
        }
    }
    if let Some(target) = gx {
        rx = if target < sw * 0.5 { target } else { target - w };
    } else if (rx + w * 0.5 - sw * 0.5).abs() <= THRESH {
        rx = (sw - w) * 0.5;
        gx = Some(sw * 0.5);
    }

    // Vertical snap: nearest margin within THRESH, else centerline.
    let mut best_dy = THRESH + 1.0;
    for m in [24.0, 32.0, 64.0] {
        let dt = (ry - m).abs();
        if dt <= THRESH && dt < best_dy {
            best_dy = dt;
            gy = Some(m);
        }
        let db = ((ry + h) - (sh - m)).abs();
        if db <= THRESH && db < best_dy {
            best_dy = db;
            gy = Some(sh - m);
        }
    }
    if let Some(target) = gy {
        ry = if target < sh * 0.5 { target } else { target - h };
    } else if (ry + h * 0.5 - sh * 0.5).abs() <= THRESH {
        ry = (sh - h) * 0.5;
        gy = Some(sh * 0.5);
    }

    rx = rx.clamp(4.0, (sw - w - 4.0).max(4.0));
    ry = ry.clamp(4.0, (sh - h - 4.0).max(4.0));

    let cx = rx + w * 0.5;
    let cy = ry + h * 0.5;
    let right = cx > sw * 0.5;
    let (anchor, dx, dy) = if cy < sh * 0.34 {
        if right {
            (Anchor::TopRight, (rx + w) - sw, ry)
        } else {
            (Anchor::TopLeft, rx, ry)
        }
    } else if cy > sh * 0.66 {
        if right {
            (Anchor::BottomRight, (rx + w) - sw, (ry + h) - sh)
        } else {
            (Anchor::BottomLeft, rx, (ry + h) - sh)
        }
    } else if right {
        (Anchor::MidRight, (rx + w) - sw, cy - sh * 0.5)
    } else {
        (Anchor::MidLeft, rx, cy - sh * 0.5)
    };
    (anchor, dx, dy, gx, gy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip_and_clamp() {
        let mut s = SkinsConfig::default();
        assert!(s.enabled);
        assert_eq!(s.polygon_sides, 8);
        assert_eq!(s.web_links.len(), 4);
        assert_eq!(s.folder_links.len(), 5);
        let text = toml::to_string_pretty(&s).unwrap();
        assert_eq!(SkinsConfig::parse(&text), s);
        s.opacity = 9.0;
        s.polygon_sides = 1;
        s.clock.scale = 5.0;
        s.repair();
        assert_eq!((s.opacity, s.polygon_sides, s.clock.scale), (1.0, 3, 1.6));
    }

    #[test]
    fn widget_rects_stay_on_screen() {
        let s = SkinsConfig::default();
        for k in WidgetKind::ALL {
            let r = widget_rect(k, s.placement(k), 1280.0, 720.0);
            assert!(r.x >= 4.0 && r.y >= 4.0 && r.right() <= 1280.0 && r.bottom() <= 720.0, "{k:?}: {r:?}");
        }
    }

    #[test]
    fn time_formatting() {
        assert_eq!(fmt_time(49.0), "00:49");
        assert_eq!(fmt_time(244.0), "04:04");
        assert_eq!(fmt_time(3665.0), "1:01:05");
    }

    #[test]
    fn snaps_to_margins_and_preserves_anchor() {
        let (a, dx, dy, gx, gy) = snap_widget(WidgetKind::WebLinks, 1.0, 41.0, 29.0, 1280.0, 720.0);
        assert_eq!((a, dx, dy, gx, gy), (Anchor::TopLeft, 44.0, 32.0, Some(44.0), Some(32.0)));
        let (a2, dx2, dy2, _, _) = snap_widget(WidgetKind::FolderDock, 1.0, 1280.0 - 490.0 - 42.0, 720.0 - 40.0 - 60.0, 1280.0, 720.0);
        assert_eq!((a2, dx2, dy2), (Anchor::BottomRight, -44.0, -64.0));
    }
}
