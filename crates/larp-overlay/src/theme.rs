//! The launcher's colours (`launcher/src/theme.css`), handed over at the
//! game's start in `LARP_OVERLAY_THEME`.

/// A display colour, as the launcher's CSS has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub const fn hex(v: u32) -> Self {
        Self([(v >> 16) as u8, (v >> 8) as u8, v as u8])
    }

    /// This colour moved by `t` (0 to 1) towards `to`.
    pub fn mix(self, to: Rgb, t: f32) -> Self {
        Self(std::array::from_fn(|i| {
            let (a, b) = (f32::from(self.0[i]), f32::from(to.0[i]));
            (a + (b - a) * t).round().clamp(0.0, 255.0) as u8
        }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// A panel's background.
    pub bg: Rgb,
    /// Cards and bars on it.
    pub panel: Rgb,
    /// Controls, and the selected row.
    pub surface: Rgb,
    pub hover: Rgb,
    pub line: Rgb,
    pub line_strong: Rgb,
    pub fg: Rgb,
    pub muted: Rgb,
    /// Tertiary captions and inactive glyphs.
    pub subtle: Rgb,
    pub accent: Rgb,
    /// Text on the accent.
    pub on_accent: Rgb,
    pub ok: Rgb,
    pub warn: Rgb,
    /// Text on the warning colour.
    pub on_warn: Rgb,
    pub danger: Rgb,
}

impl Theme {
    /// As more of the scene shows through, move secondary ink towards
    /// the theme's foreground (darker in the light theme). Keep captions distinct.
    pub fn for_opacity(self, percent: u32) -> Self {
        let amount = (80 - percent.clamp(40, 80)) as f32 / 40.0;
        Self {
            muted: self.muted.mix(self.fg, amount * 0.8),
            subtle: self.subtle.mix(self.fg, amount * 0.6),
            ..self
        }
    }

    pub const DARK: Self = Self {
        bg: Rgb::hex(0x0e0b15),
        panel: Rgb::hex(0x15111e),
        surface: Rgb::hex(0x1e1929),
        hover: Rgb::hex(0x292237),
        line: Rgb::hex(0x2e273d),
        line_strong: Rgb::hex(0x4b4160),
        fg: Rgb::hex(0xf6f1ea),
        muted: Rgb::hex(0xaea5b8),
        subtle: Rgb::hex(0x7d738c),
        accent: Rgb::hex(0xf99258),
        on_accent: Rgb::hex(0x1a0b06),
        ok: Rgb::hex(0x5fd39a),
        warn: Rgb::hex(0xffd166),
        on_warn: Rgb::hex(0x1a1200),
        danger: Rgb::hex(0xf0506e),
    };

    pub const LIGHT: Self = Self {
        bg: Rgb::hex(0xf8f5f0),
        panel: Rgb::hex(0xfffdf9),
        surface: Rgb::hex(0xf0ebe4),
        hover: Rgb::hex(0xe6dfd6),
        line: Rgb::hex(0xdfd7cc),
        line_strong: Rgb::hex(0xb6aaa0),
        fg: Rgb::hex(0x1c1626),
        muted: Rgb::hex(0x5a5163),
        subtle: Rgb::hex(0x867c8c),
        accent: Rgb::hex(0xb84e1c),
        on_accent: Rgb::hex(0xffffff),
        ok: Rgb::hex(0x2f6b4a),
        warn: Rgb::hex(0x7d5610),
        on_warn: Rgb::hex(0xffffff),
        danger: Rgb::hex(0xa8174a),
    };

    /// The launcher sends the name of its theme.
    pub fn named(name: &str) -> Self {
        if name == "light" { Self::LIGHT } else { Self::DARK }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEMES: [&str; 2] = ["dark", "light"];

    impl Rgb {
        fn parse(value: &str) -> Option<Self> {
            let hex = value.strip_prefix('#').unwrap_or(value);
            if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            u32::from_str_radix(hex, 16).ok().map(Self::hex)
        }

        fn luminance(self) -> f64 {
            let [r, g, b] = self.0.map(|channel| {
                let c = f64::from(channel) / 255.0;
                if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        }

        fn contrast(self, other: Self) -> f64 {
            let (a, b) = (self.luminance(), other.luminance());
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        }
    }

    #[test]
    fn secondary_ink_gains_contrast_only_below_default_opacity() {
        for name in THEMES {
            let base = Theme::named(name);
            for percent in [80, 90, 100] {
                assert_eq!(base.for_opacity(percent), base, "{name} {percent}");
            }
            let mut previous = base;
            for percent in [70, 60, 50, 40] {
                let t = base.for_opacity(percent);
                assert_eq!(Theme { muted: base.muted, subtle: base.subtle, ..t }, base);
                for bg in [base.bg, base.panel, base.surface] {
                    assert!(t.muted.contrast(bg) > previous.muted.contrast(bg), "{name} {percent}");
                    assert!(t.subtle.contrast(bg) > previous.subtle.contrast(bg), "{name} {percent}");
                    assert!(t.fg.contrast(bg) > t.muted.contrast(bg));
                    assert!(t.muted.contrast(bg) > t.subtle.contrast(bg));
                }
                previous = t;
            }
            assert_eq!(base.for_opacity(0), previous);
        }
    }

    #[test]
    fn translucent_surfaces_keep_premultiplied_edges_and_solid_ink_in_both_themes() {
        use crate::{Canvas, Point, Rect, Size, text::{Face, TextStyle}};
        for name in THEMES {
            let t = Theme::named(name);
            for (opacity, alpha) in [(40, 102), (80, 204), (100, 255)] {
                let mut c = Canvas::panel(Size::new(144.0, 64.0), 1.0, t.bg, opacity);
                c.surface(Rect::new(12.0, 12.0, 56.0, 40.0), 4.0, t.panel);
                c.surface(Rect::new(76.0, 12.0, 56.0, 40.0), 4.0, t.surface);
                c.text(Point::new(19.0, 39.0), "60", TextStyle::new(Face::Bold, 24.0), t.fg);
                c.circle(Point::new(100.0, 32.0), 6.0, t.accent);
                c.outline(Rect::new(0.0, 0.0, 144.0, 64.0), 10.0, 1.0, t.line);
                let p = c.finish(10.0);
                let at = |x: usize, y: usize| (p.pixels[y * 144 + x], p.alpha[y * 144 + x]);
                for (x, colour) in [(6, t.bg), (61, t.panel), (118, t.surface)] {
                    let rgb = colour.0.map(|v| ((u16::from(v) * u16::from(alpha) + 127) / 255) as u8);
                    assert_eq!(at(x, 32), (rgb, alpha), "{name} {opacity}");
                }
                assert_eq!(at(100, 32), (t.accent.0, 255));
                assert_eq!(at(72, 0), (t.line.0, 255));
                assert_eq!(at(0, 0), ([0; 3], 0));
                assert!((0..10).any(|x| (1..255).contains(&at(x, 0).1)));
                assert!((15..50).any(|y| (18..55).any(|x| at(x, y) == (t.fg.0, 255))));
                assert!(p.pixels.iter().zip(&p.alpha).all(|(rgb, a)| rgb.iter().all(|v| v <= a)));
                for y in 0..10 {
                    for x in 0..10 {
                        assert_eq!(at(x, y), at(143 - x, 63 - y));
                    }
                }
            }
        }
    }

    #[test]
    fn text_has_contrast_on_its_surfaces() {
        for name in THEMES {
            let theme = Theme::named(name);
            assert!(theme.on_accent.contrast(theme.accent) >= 4.5, "{name}");
            assert!(theme.on_warn.contrast(theme.warn) >= 4.5, "{name}");
            for surface in [theme.bg, theme.panel, theme.surface, theme.hover] {
                assert!(theme.muted.contrast(surface) >= 4.5, "{name} on {surface:?}");
                assert!(theme.warn.contrast(surface) >= 4.5, "{name} warning on {surface:?}");
            }
        }
    }

    #[test]
    fn themes_match_the_launcher_css() {
        let css = include_str!("../../../launcher/src/theme.css");
        for name in THEMES {
            let (_, rule) = css.split_once(&format!(r#":root[data-theme="{name}"]"#)).unwrap();
            let body = rule.split_once('}').unwrap().0;
            let token = |key: &str| {
                let (_, value) = body.split_once(&format!("--{key}:")).unwrap_or_else(|| panic!("{name}: {key}"));
                Rgb::parse(value.split_once(';').unwrap().0.trim()).unwrap()
            };
            let t = Theme::named(name);
            let expected = Theme {
                bg: token("bg"),
                panel: token("bg-elevated"),
                surface: token("surface"),
                hover: token("surface-hover"),
                line: token("border"),
                line_strong: token("border-strong"),
                fg: token("fg"),
                muted: token("fg-muted"),
                subtle: token("fg-subtle"),
                accent: token("accent"),
                on_accent: token("accent-fg"),
                ok: token("ok"),
                warn: token("warn"),
                on_warn: t.on_warn,
                danger: token("danger"),
            };
            assert_eq!(t, expected, "{name}");
        }
    }
}
