//! Render styles: colors, widths, markers, labels.
//!
//! Colors are `#rrggbb` or `#rrggbbaa` (CSS-style hex). A style can
//! come from CLI flags, a `--style` JSON file, or the MCP `style`
//! object; all three merge onto the same defaults. Invalid colors
//! are rejected with a clear error — never silently defaulted.

use serde::Deserialize;

/// A parsed RGBA color (0–255 per channel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// Parse `#rrggbb` or `#rrggbbaa` (case-insensitive, `#` required).
    pub fn parse(s: &str) -> Result<Self, String> {
        let hex = s
            .strip_prefix('#')
            .ok_or_else(|| format!("color {s:?} must start with '#'"))?;
        let (r, g, b, a) = match hex.len() {
            6 => (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
                Ok(0xff),
            ),
            8 => (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
                u8::from_str_radix(&hex[6..8], 16),
            ),
            _ => {
                return Err(format!("color {s:?} must be #rrggbb or #rrggbbaa"));
            }
        };
        let (r, g, b, a) = (r, g, b, a);
        let r = r.map_err(|_| format!("color {s:?} has a bad hex digit"))?;
        let g = g.map_err(|_| format!("color {s:?} has a bad hex digit"))?;
        let b = b.map_err(|_| format!("color {s:?} has a bad hex digit"))?;
        let a = a.map_err(|_| format!("color {s:?} has a bad hex digit"))?;
        Ok(Color { r, g, b, a })
    }

    /// `#rrggbb` (alpha dropped) for SVG attributes.
    pub fn to_hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Opacity 0.0–1.0 for SVG attributes.
    pub fn opacity(&self) -> f64 {
        self.a as f64 / 255.0
    }

    /// tiny-skia color (premultiplied by tiny-skia itself).
    pub fn to_skia(&self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba8(self.r, self.g, self.b, self.a)
    }
}

/// Everything needed to render one map.
#[derive(Debug, Clone)]
pub struct Style {
    pub background: Color,
    pub fill: Color,
    pub stroke: Color,
    pub stroke_width: f32,
    pub point_radius: f32,
    pub point_fill: Color,
    /// Feature property key used for SVG labels (`name` by default).
    /// `None` disables labels.
    pub label_key: Option<String>,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            background: Color::parse("#f4f1ea").unwrap(),
            fill: Color::parse("#4a90d9").unwrap(),
            stroke: Color::parse("#1f4e79").unwrap(),
            stroke_width: 1.5,
            point_radius: 5.0,
            point_fill: Color::parse("#d94a4a").unwrap(),
            label_key: Some("name".to_string()),
        }
    }
}

/// Partial style from JSON (CLI `--style` file or MCP `style` object).
/// Every field is optional; set fields override the defaults.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StylePatch {
    pub background: Option<String>,
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub stroke_width: Option<f32>,
    pub point_radius: Option<f32>,
    pub point_fill: Option<String>,
    /// `null` disables labels; a string names the property key.
    pub label_key: Option<Option<String>>,
}

impl Style {
    /// Apply a JSON patch onto this style.
    pub fn apply_patch(&mut self, patch: StylePatch) -> Result<(), String> {
        if let Some(s) = patch.background {
            self.background = Color::parse(&s)?;
        }
        if let Some(s) = patch.fill {
            self.fill = Color::parse(&s)?;
        }
        if let Some(s) = patch.stroke {
            self.stroke = Color::parse(&s)?;
        }
        if let Some(w) = patch.stroke_width {
            if !(0.0..=50.0).contains(&w) || !w.is_finite() {
                return Err(format!("stroke_width {w} out of range [0, 50]"));
            }
            self.stroke_width = w;
        }
        if let Some(r) = patch.point_radius {
            if !(0.0..=100.0).contains(&r) || !r.is_finite() {
                return Err(format!("point_radius {r} out of range [0, 100]"));
            }
            self.point_radius = r;
        }
        if let Some(s) = patch.point_fill {
            self.point_fill = Color::parse(&s)?;
        }
        if let Some(k) = patch.label_key {
            self.label_key = k;
        }
        Ok(())
    }
}

/// The built-in named styles (for `list_styles`).
pub fn named_styles() -> Vec<(&'static str, &'static str)> {
    vec![
        ("default", "Light paper background, blue fills, red points."),
        ("dark", "Dark background, light fills — for dark UIs."),
        ("mono", "Black on white — for print and fax-era aesthetics."),
    ]
}

/// Resolve a named style into a [`Style`].
pub fn named_style(name: &str) -> Result<Style, String> {
    let mut s = Style::default();
    match name.to_ascii_lowercase().as_str() {
        "default" => Ok(s),
        "dark" => {
            s.background = Color::parse("#1a1d23").unwrap();
            s.fill = Color::parse("#6ea8fe").unwrap();
            s.stroke = Color::parse("#c8d6ff").unwrap();
            s.point_fill = Color::parse("#ff7b7b").unwrap();
            Ok(s)
        }
        "mono" => {
            s.background = Color::parse("#ffffff").unwrap();
            s.fill = Color::parse("#cccccc").unwrap();
            s.stroke = Color::parse("#000000").unwrap();
            s.point_fill = Color::parse("#000000").unwrap();
            Ok(s)
        }
        other => Err(format!(
            "unknown style {other:?} (want default, dark, or mono)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_parse() {
        assert_eq!(
            Color::parse("#ff0000").unwrap(),
            Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255
            }
        );
        assert_eq!(
            Color::parse("#FF000080").unwrap(),
            Color {
                r: 255,
                g: 0,
                b: 0,
                a: 128
            }
        );
        assert!(Color::parse("ff0000").is_err());
        assert!(Color::parse("#fff").is_err());
        assert!(Color::parse("#gggggg").is_err());
    }

    #[test]
    fn patch_applies() {
        let mut s = Style::default();
        s.apply_patch(StylePatch {
            fill: Some("#00ff00".to_string()),
            stroke_width: Some(3.0),
            label_key: Some(None),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(s.fill, Color::parse("#00ff00").unwrap());
        assert_eq!(s.stroke_width, 3.0);
        assert_eq!(s.label_key, None);
    }

    #[test]
    fn patch_rejects_bad() {
        let mut s = Style::default();
        assert!(s
            .apply_patch(StylePatch {
                fill: Some("red".to_string()),
                ..Default::default()
            })
            .is_err());
        assert!(s
            .apply_patch(StylePatch {
                stroke_width: Some(999.0),
                ..Default::default()
            })
            .is_err());
    }

    #[test]
    fn named_styles_resolve() {
        assert!(named_style("default").is_ok());
        assert!(named_style("dark").is_ok());
        assert!(named_style("mono").is_ok());
        assert!(named_style("neon").is_err());
    }
}
