//! 32 curated themes (including 7 dual-color duo gradients), surface shapes, and corner styles
//! ported cleanly from `canraenn9/solis` with zero OS dependencies.
use crate::color::{rgb, Color, Palette};
use serde::{Deserialize, Serialize};

macro_rules! solis_enum {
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

solis_enum!(
    /// 32 themes inspired by Solis (first is `Auto`, following Wind-cast wallpaper/system).
    SolisTheme {
        Auto "Auto",
        Wallpaper "Wallpaper",
        WallpaperLight "Wallpaper Light",
        Glass "Glass",
        GlassLight "Glass Light",
        Graphite "Graphite",
        Black "Black",
        Midnight "Midnight",
        Forest "Forest",
        Plum "Plum",
        Coffee "Coffee",
        Cherry "Cherry",
        Paper "Paper",
        Cloud "Cloud",
        Mint "Mint",
        Lavender "Lavender",
        Peach "Peach",
        Rose "Rose",
        Petrol "Petrol",
        Olive "Olive",
        Amber "Amber",
        Steel "Steel",
        Sand "Sand",
        Sky "Sky",
        Lemon "Lemon",
        // 7 Dual-color duo gradient themes
        Sunset "Sunset",
        Aurora "Aurora",
        Lagoon "Lagoon",
        Neon "Neon",
        Berry "Berry",
        Candy "Candy",
        Lemonade "Lemonade",
    }
);

solis_enum!(
    /// Background surface mode for the bar.
    SurfaceShape {
        Islands "Islands",
        Strip "Strip",
        Bare "Bare",
        Classic "Classic",
    }
);

solis_enum!(
    /// Corner roundness preset across bar islands and panels.
    CornerShape {
        Soft "Soft",
        Round "Round",
        Sharp "Sharp",
    }
);

impl CornerShape {
    /// Adjust a base radius cleanly to match the chosen corner shape.
    pub fn apply(self, base: f32) -> f32 {
        match self {
            CornerShape::Soft => base,
            CornerShape::Round => base * 1.32,
            CornerShape::Sharp => (base * 0.25).min(6.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeSpec {
    pub dark: bool,
    pub board: Color,
    pub panel: Color,
    pub accent: Color,
    /// Optional second gradient tone for duo themes `(panel2, accent2)`.
    pub duo: Option<(Color, Color)>,
}

impl SolisTheme {
    pub fn spec(self) -> Option<ThemeSpec> {
        let d = |board, panel, accent| ThemeSpec { dark: true, board: rgb(board), panel: rgb(panel), accent: rgb(accent), duo: None };
        let l = |board, panel, accent| ThemeSpec { dark: false, board: rgb(board), panel: rgb(panel), accent: rgb(accent), duo: None };
        let duo = |mut s: ThemeSpec, p2, a2| {
            s.duo = Some((rgb(p2), rgb(a2)));
            s
        };
        Some(match self {
            SolisTheme::Auto | SolisTheme::Wallpaper | SolisTheme::WallpaperLight | SolisTheme::Glass | SolisTheme::GlassLight => return None,
            SolisTheme::Graphite => d(0x111215, 0x1b1c20, 0xe4e6ec),
            SolisTheme::Black => d(0x000000, 0x050507, 0xffffff),
            SolisTheme::Midnight => d(0x0a1020, 0x131b30, 0x8ab4ff),
            SolisTheme::Forest => d(0x0b1410, 0x14211b, 0x7fdcab),
            SolisTheme::Plum => d(0x150d1b, 0x20162a, 0xd6a8ff),
            SolisTheme::Coffee => d(0x16100c, 0x231a14, 0xf2b98c),
            SolisTheme::Cherry => d(0x190c10, 0x27141a, 0xff9fb2),
            SolisTheme::Paper => l(0xefeae0, 0xfbf8f2, 0xa8502c),
            SolisTheme::Cloud => l(0xe6eaf2, 0xf8faff, 0x2a62e0),
            SolisTheme::Mint => l(0xdcebe3, 0xf3faf6, 0x0f7550),
            SolisTheme::Lavender => l(0xe6def3, 0xf8f4fe, 0x7246c8),
            SolisTheme::Peach => l(0xf5e0d2, 0xfff6f0, 0xb84a20),
            SolisTheme::Rose => l(0xf5dde3, 0xfff4f6, 0xb8325a),
            SolisTheme::Petrol => d(0x081517, 0x0f2225, 0x6fdbe0),
            SolisTheme::Olive => d(0x12140b, 0x1d2013, 0xcfd97a),
            SolisTheme::Amber => d(0x171207, 0x251d0e, 0xf6c65a),
            SolisTheme::Steel => d(0x10151b, 0x1a222b, 0xa9c7e6),
            SolisTheme::Sand => l(0xece3d3, 0xfaf5ea, 0x7d5a10),
            SolisTheme::Sky => l(0xd9e9f5, 0xf2f9ff, 0x0b6799),
            SolisTheme::Lemon => l(0xf2ecc4, 0xfffceb, 0x6f5b00),
            SolisTheme::Sunset => duo(d(0x1c0e1c, 0x341632, 0xffb27a), 0x3a2010, 0xff9fcf),
            SolisTheme::Aurora => duo(d(0x09161f, 0x0b2b33, 0x7fe3c4), 0x28194a, 0xb9a6ff),
            SolisTheme::Lagoon => duo(d(0x08142a, 0x10234c, 0x8ab4ff), 0x0a3634, 0x6fdbc8),
            SolisTheme::Neon => duo(d(0x120a22, 0x32104a, 0xff8fd0), 0x092c44, 0x6fe0f0),
            SolisTheme::Berry => duo(d(0x180a14, 0x3a1226, 0xff9fb2), 0x1f1a4a, 0xc3b0ff),
            SolisTheme::Candy => duo(l(0xf1e6f4, 0xffe6f1, 0xb4307c), 0xe2eeff, 0x2a62e0),
            SolisTheme::Lemonade => duo(l(0xeaf0d6, 0xfff6cf, 0x7a5600), 0xdcf5e4, 0x1c6e38),
        })
    }

    /// Build a complete `Palette` applying this Solis theme and tint strength.
    pub fn apply(self, mut base: Palette, tint: f32) -> Palette {
        let Some(s) = self.spec() else { return base };
        let strength = tint.clamp(0.3, 0.95);
        base = Palette::new(s.dark, s.accent, strength);
        let top = s.panel.alpha((strength * 0.92).clamp(0.32, 0.95));
        let bot = s.duo.map_or(s.board, |d| d.0).alpha((strength * 0.96).clamp(0.38, 0.98));
        base.tint = (top, bot);
        base.solid = s.panel;
        if let Some((_, a2)) = s.duo {
            base.rim = s.accent.mix(a2, 0.5).alpha(if s.dark { 0.34 } else { 0.28 });
        }
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_all_32_solis_themes_and_7_duo_themes() {
        assert_eq!(SolisTheme::ALL.len(), 32);
        let duo_count = SolisTheme::ALL.iter().filter(|t| t.spec().is_some_and(|s| s.duo.is_some())).count();
        assert_eq!(duo_count, 7);
    }

    #[test]
    fn corner_shapes_scale_radii() {
        assert_eq!(CornerShape::Soft.apply(20.0), 20.0);
        assert!(CornerShape::Round.apply(20.0) > 20.0);
        assert!(CornerShape::Sharp.apply(20.0) <= 6.0);
    }
}
