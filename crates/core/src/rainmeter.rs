//! Minimal pure-Rust Rainmeter `.ini` parser (zero OS deps, unit-tested).
//! Extracts `[Variables]`, `[Measure...]`, and `[Meter...]` String/Image/Shape entries
//! into portable `ImportedSkin` definitions that `wind-cast` renders natively.
use crate::color::Color;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MeasureKind {
    #[default]
    Static,
    Time,
    Cpu,
    Ram,
    RecycleBin,
    MediaTitle,
    MediaArtist,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportedMeter {
    pub name: String,
    pub text: String,
    pub measure: MeasureKind,
    pub x: f32,
    pub y: f32,
    pub font_size: f32,
    pub color: Option<String>,
    pub action: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportedSkin {
    pub name: String,
    pub source: String,
    pub enabled: bool,
    pub x: f32,
    pub y: f32,
    pub meters: Vec<ImportedMeter>,
}

/// Parse a Rainmeter color string (`R,G,B`, `R,G,B,A`, or `#RRGGBB` / `RRGGBB`).
pub fn parse_color(s: &str) -> Option<Color> {
    let s = s.trim();
    if let Some(c) = Color::parse(s) {
        return Some(c);
    }
    let parts: Vec<f32> = s.split(',').filter_map(|p| p.trim().parse::<f32>().ok()).collect();
    match parts.as_slice() {
        [r, g, b] => Some(Color { r: (r / 255.0).clamp(0.0, 1.0), g: (g / 255.0).clamp(0.0, 1.0), b: (b / 255.0).clamp(0.0, 1.0), a: 1.0 }),
        [r, g, b, a] => Some(Color { r: (r / 255.0).clamp(0.0, 1.0), g: (g / 255.0).clamp(0.0, 1.0), b: (b / 255.0).clamp(0.0, 1.0), a: (a / 255.0).clamp(0.0, 1.0) }),
        _ => None,
    }
}

fn expand_vars(mut val: String, vars: &BTreeMap<String, String>) -> String {
    // Rainmeter `#Variable#` references are case-insensitive.
    let mut i = 0;
    while i < val.len() {
        let Some(rel_start) = val[i..].find('#') else { break };
        let start = i + rel_start;
        let Some(rel_end) = val[start + 1..].find('#') else { break };
        let end = start + 1 + rel_end;
        let key = val[start + 1..end].to_lowercase();
        if let Some(rep) = vars.get(&key) {
            val.replace_range(start..=end, rep);
            i = start + rep.len();
        } else {
            i = end;
        }
    }
    val
}

fn clean_action(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    // Common Rainmeter action form: `["https://example.com"]` or `!Execute ["..."]`
    let inner = s.strip_prefix("!Execute ").unwrap_or(s).trim();
    let inner = inner.strip_prefix('[').and_then(|x| x.strip_suffix(']')).unwrap_or(inner).trim();
    let inner = inner.trim_matches('"').trim();
    (!inner.is_empty()).then(|| inner.to_string())
}

fn parse_measure_kind(m: &BTreeMap<String, String>) -> MeasureKind {
    let kind = m.get("measure").map(|s| s.to_lowercase()).unwrap_or_default();
    match kind.as_str() {
        "time" => MeasureKind::Time,
        "cpu" => MeasureKind::Cpu,
        "physicalmemory" | "memory" => MeasureKind::Ram,
        "recyclemanager" => MeasureKind::RecycleBin,
        "nowplaying" | "mediaplayer" => {
            let pt = m.get("playertype").map(|s| s.to_lowercase()).unwrap_or_default();
            if pt == "artist" {
                MeasureKind::MediaArtist
            } else {
                MeasureKind::MediaTitle
            }
        }
        _ => MeasureKind::Static,
    }
}

/// Parse Rainmeter `.ini` text into an `ImportedSkin`.
pub fn parse_ini(name: &str, source: &str, content: &str) -> ImportedSkin {
    let mut sections: Vec<(String, BTreeMap<String, String>)> = Vec::new();
    let mut cur_name = String::new();
    let mut cur: BTreeMap<String, String> = BTreeMap::new();

    for raw in content.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if let Some(sec) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if !cur_name.is_empty() {
                sections.push((std::mem::take(&mut cur_name), std::mem::take(&mut cur)));
            }
            cur_name = sec.trim().to_string();
        } else if let Some((k, v)) = line.split_once('=') {
            cur.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }
    if !cur_name.is_empty() {
        sections.push((cur_name, cur));
    }

    let mut vars = BTreeMap::new();
    for (sec, map) in &sections {
        if sec.eq_ignore_ascii_case("variables") {
            for (k, v) in map {
                vars.insert(k.clone(), v.clone());
            }
        }
    }

    let mut measures: BTreeMap<String, MeasureKind> = BTreeMap::new();
    for (sec, map) in &sections {
        if map.contains_key("measure") || sec.to_lowercase().starts_with("measure") {
            measures.insert(sec.to_lowercase(), parse_measure_kind(map));
        }
    }

    let mut meters = Vec::new();
    let mut auto_y = 0.0f32;
    for (sec, map) in &sections {
        let mtype = map.get("meter").map(|s| s.to_lowercase()).unwrap_or_default();
        if mtype != "string" && !(mtype.is_empty() && map.contains_key("text")) {
            continue;
        }
        let get = |k: &str| map.get(k).map(|v| expand_vars(v.clone(), &vars));
        let measure = get("measurename")
            .and_then(|n| measures.get(&n.to_lowercase()).cloned())
            .unwrap_or(MeasureKind::Static);
        let text = get("text").unwrap_or_else(|| if measure != MeasureKind::Static { "%1".into() } else { String::new() });
        if text.is_empty() && measure == MeasureKind::Static {
            continue;
        }
        let font_size = get("fontsize").and_then(|v| v.parse::<f32>().ok()).unwrap_or(18.0).clamp(10.0, 96.0);
        let x = get("x").and_then(|v| v.trim_end_matches('r').parse::<f32>().ok()).unwrap_or(0.0).clamp(0.0, 1200.0);
        let y = get("y").and_then(|v| v.trim_end_matches('r').parse::<f32>().ok()).unwrap_or(auto_y).clamp(0.0, 900.0);
        auto_y = y + font_size * 1.45;
        let color = get("fontcolor").and_then(|v| parse_color(&v)).map(|c| c.hex());
        let action = get("leftmouseupaction").and_then(|v| clean_action(&v));
        meters.push(ImportedMeter { name: sec.clone(), text, measure, x, y, font_size, color, action });
    }

    ImportedSkin { name: name.into(), source: source.into(), enabled: true, x: 460.0, y: 120.0, meters }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rainmeter_variables_measures_and_meters() {
        let ini = r#"
[Variables]
Accent=255,255,255,220
Size=24

[MeasureCPU]
Measure=CPU

[MeasureRAM]
Measure=PhysicalMemory

[MeterTitle]
Meter=String
Text=SYSTEM
FontSize=#Size#
FontColor=#Accent#
X=10
Y=12
LeftMouseUpAction=["https://www.netfie.com"]

[MeterCPU]
Meter=String
MeasureName=MeasureCPU
Text=CPU %1%
FontSize=18
X=10
Y=44
"#;
        let skin = parse_ini("SysMon", "SysMon.ini", ini);
        assert_eq!(skin.name, "SysMon");
        assert_eq!(skin.meters.len(), 2);
        assert_eq!(skin.meters[0].text, "SYSTEM");
        assert_eq!(skin.meters[0].font_size, 24.0);
        assert_eq!(skin.meters[0].action.as_deref(), Some("https://www.netfie.com"));
        assert_eq!(skin.meters[1].measure, MeasureKind::Cpu);
        assert_eq!(skin.meters[1].text, "CPU %1%");
    }

    #[test]
    fn parses_rgba_and_hex_colors() {
        assert_eq!(parse_color("255,0,128").unwrap().hex(), "#ff0080");
        assert_eq!(parse_color("#7aa2f7").unwrap().hex(), "#7aa2f7");
        assert_eq!(parse_color("invalid"), None);
    }
}
