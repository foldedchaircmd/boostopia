//! Pure theme tokens shared by the native UI and future renderers.
//! Values are design RGB colors in 0x00BBGGRR Win32 order.

pub const LIGHT: u32 = 0x00FFFFFF;
pub const DARK: u32 = 0x00101018;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Light = 0,
    Dark = 1,
    FollowSystem = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    Discord = 0,
    GitHub = 1,
    Reddit = 2,
    Monochrome = 3,
    Ocean = 4,
    Custom = 5,
    /// Reisen "Lunar Phantom": crimson accent on near-black violet-tinted surfaces.
    Reisen = 6,
    /// Seasonal Redline palette using the selected local-calendar or manual edition.
    Seasonal = 7,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metrics {
    pub space_xs: i32,
    pub space_sm: i32,
    pub space_md: i32,
    pub space_lg: i32,
    pub space_xl: i32,
    pub radius_sm: i32,
    pub radius_md: i32,
    pub radius_lg: i32,
    pub control_height_sm: i32,
    pub control_height_md: i32,
    pub control_height_lg: i32,
    pub font_tiny: i32,
    pub font_small: i32,
    pub font_body: i32,
    pub font_heading: i32,
    pub font_display: i32,
}

impl Metrics {
    pub const DEFAULT: Self = Self {
        space_xs: 4,
        space_sm: 8,
        space_md: 12,
        space_lg: 16,
        space_xl: 24,
        radius_sm: 6,
        radius_md: 10,
        radius_lg: 14,
        control_height_sm: 28,
        control_height_md: 36,
        control_height_lg: 42,
        font_tiny: 11,
        font_small: 12,
        font_body: 14,
        font_heading: 20,
        font_display: 30,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
    pub metrics: Metrics,
    pub bg: u32,
    pub card: u32,
    pub ink: u32,
    pub mute: u32,
    pub line: u32,
    pub header: u32,
    pub accent: u32,
    pub accent_text: u32,
    pub accent_soft: u32,
    pub tint: u32,
    pub header_text: u32,
    pub success: u32,
    pub warning: u32,
    pub error: u32,
    pub info: u32,
    pub surface_alt: u32,
    pub surface_raised: u32,
    pub surface_hover: u32,
    pub border_subtle: u32,
    pub border_focus: u32,
}

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | g << 8 | b << 16
}
fn rgb8(v: u32) -> (u32, u32, u32) {
    (v & 255, (v >> 8) & 255, (v >> 16) & 255)
}
fn mix(a: u32, b: u32, pct: u32) -> u32 {
    let (ar, ag, ab) = rgb8(a);
    let (br, bg, bb) = rgb8(b);
    rgb(
        (ar * (100 - pct) + br * pct) / 100,
        (ag * (100 - pct) + bg * pct) / 100,
        (ab * (100 - pct) + bb * pct) / 100,
    )
}

pub fn parse_hex(input: &str) -> Option<u32> {
    let s = input.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(s, 16).ok()?;
    Some(rgb((n >> 16) & 255, (n >> 8) & 255, n & 255))
}

fn contrast_text(c: u32) -> u32 {
    let (r, g, b) = rgb8(c);
    if 299 * r + 587 * g + 114 * b >= 150_000 {
        rgb(24, 20, 30)
    } else {
        rgb(255, 255, 255)
    }
}

pub fn hex_rgb(c: u32) -> String {
    format!(
        "#{:02X}{:02X}{:02X}",
        c & 255,
        (c >> 8) & 255,
        (c >> 16) & 255
    )
}

pub fn spacing(v: i32, compact: bool) -> i32 {
    if compact {
        (v * 3 / 4).max(1)
    } else {
        v
    }
}

pub fn tokens(mode: Mode, accent: Accent, custom: u32, system_dark: bool) -> Tokens {
    let dark = match mode {
        Mode::Light => false,
        Mode::Dark => true,
        Mode::FollowSystem => system_dark,
    };
    let base = match accent {
        Accent::Discord => rgb(88, 101, 242),
        Accent::GitHub => rgb(46, 160, 67),
        Accent::Reddit => rgb(255, 69, 0),
        Accent::Monochrome => rgb(80, 80, 88),
        Accent::Ocean => rgb(30, 110, 200),
        Accent::Custom => custom,
        Accent::Reisen => rgb(239, 64, 59),
        Accent::Seasonal => custom,
    };

    // Keep existing palettes intact; the near-black violet surfaces belong to Reisen only.
    let (bg, card, surface_alt, surface_raised, surface_hover, ink, mute, line) = if dark {
        if matches!(accent, Accent::Reisen | Accent::Seasonal) {
            (
                rgb(17, 17, 19),
                rgb(25, 26, 28),
                rgb(34, 35, 38),
                rgb(43, 44, 48),
                rgb(55, 56, 61),
                rgb(243, 240, 232),
                rgb(170, 167, 158),
                rgb(55, 56, 61),
            )
        } else {
            (
                mix(rgb(10, 15, 25), base, 3),
                mix(rgb(17, 25, 39), base, 4),
                mix(rgb(22, 32, 48), base, 5),
                mix(rgb(28, 40, 59), base, 7),
                mix(rgb(34, 48, 69), base, 9),
                rgb(237, 243, 250),
                rgb(145, 161, 181),
                mix(rgb(42, 57, 76), base, 14),
            )
        }
    } else {
        (
            mix(rgb(246, 248, 252), base, 2),
            mix(rgb(255, 255, 255), base, 1),
            mix(rgb(239, 243, 248), base, 2),
            mix(rgb(231, 237, 245), base, 3),
            mix(rgb(224, 232, 242), base, 5),
            rgb(29, 41, 57),
            rgb(99, 115, 135),
            mix(rgb(216, 225, 236), base, 6),
        )
    };
    let header = if dark {
        if matches!(accent, Accent::Reisen | Accent::Seasonal) { rgb(21, 22, 25) } else { mix(rgb(12, 19, 31), base, 3) }
    } else { mix(rgb(250, 251, 253), base, 1) };
    let accent_soft = mix(
        base,
        if dark { rgb(230, 236, 246) } else { rgb(255, 255, 255) },
        if dark { 78 } else { 86 },
    );
    let tint = mix(
        base,
        if dark { bg } else { rgb(255, 255, 255) },
        if dark { 84 } else { 91 },
    );
    let border_subtle = if dark {
        if matches!(accent, Accent::Reisen | Accent::Seasonal) { rgb(55, 56, 61) } else { mix(rgb(31, 44, 62), base, 18) }
    } else { mix(rgb(228, 234, 242), base, 6) };
    let border_focus = mix(
        base,
        if dark { rgb(225, 233, 245) } else { rgb(255, 255, 255) },
        if dark { 30 } else { 48 },
    );

    Tokens {
        metrics: Metrics::DEFAULT,
        bg,
        card,
        ink,
        mute,
        line,
        header,
        accent: base,
        accent_text: contrast_text(base),
        accent_soft,
        tint,
        header_text: if dark { rgb(242, 246, 252) } else { rgb(31, 43, 59) },
        success: if dark { rgb(74, 201, 135) } else { rgb(25, 133, 83) },
        warning: if dark { rgb(244, 181, 72) } else { rgb(178, 111, 15) },
        error: if dark { rgb(239, 98, 105) } else { rgb(190, 49, 58) },
        info: base,
        surface_alt,
        surface_raised,
        surface_hover,
        border_subtle,
        border_focus,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_css_hex() {
        assert_eq!(parse_hex("#1E6EC8"), Some(rgb(30, 110, 200)));
        assert_eq!(hex_rgb(rgb(30, 110, 200)), "#1E6EC8");
    }
    #[test]
    fn rejects_bad_hex() {
        assert!(parse_hex("#12345").is_none());
        assert!(parse_hex("##123456").is_none());
        assert!(parse_hex("###123456").is_none());
        assert!(parse_hex("potato!").is_none());
    }
    #[test]
    fn modes_keep_semantic_colors_distinct() {
        let t = tokens(Mode::Dark, Accent::Ocean, 0, false);
        assert_ne!(t.success, t.error);
        assert_ne!(t.warning, t.info);
        assert_ne!(t.surface_alt, t.surface_raised);
        assert!(t.metrics.control_height_md > t.metrics.control_height_sm);
        assert!(t.metrics.radius_lg > t.metrics.radius_sm);
    }
    #[test]
    fn redline_dark_surfaces_match_v74_palette() {
        let ocean = tokens(Mode::Dark, Accent::Ocean, 0, false);
        let reisen = tokens(Mode::Dark, Accent::Reisen, 0, false);
        assert_eq!(ocean.bg, mix(rgb(10, 15, 25), rgb(30, 110, 200), 3));
        assert_eq!(ocean.card, mix(rgb(17, 25, 39), rgb(30, 110, 200), 4));
        assert_eq!(ocean.header, mix(rgb(12, 19, 31), rgb(30, 110, 200), 3));
        assert_eq!(reisen.bg, rgb(17, 17, 19));
        assert_eq!(reisen.card, rgb(25, 26, 28));
        assert_eq!(reisen.header, rgb(21, 22, 25));
        assert_eq!(reisen.accent, rgb(239, 64, 59));
    }

    #[test]
    fn accent_palettes_tint_surfaces_as_a_coherent_family() {
        let ocean = tokens(Mode::Dark, Accent::Ocean, 0, false);
        let github = tokens(Mode::Dark, Accent::GitHub, 0, false);
        assert_ne!(ocean.bg, github.bg);
        assert_ne!(ocean.card, github.card);
        assert_ne!(ocean.header, github.header);
        assert_ne!(ocean.border_subtle, github.border_subtle);
        assert_eq!(ocean.ink, github.ink);
        assert_eq!(ocean.mute, github.mute);
    }

    #[test]
    fn compact_spacing_is_smaller_but_nonzero() {
        assert_eq!(spacing(40, false), 40);
        assert_eq!(spacing(40, true), 30);
        assert_eq!(spacing(1, true), 1);
    }
    #[test]
    fn accent_text_contrasts_with_custom_accent() {
        assert_eq!(
            tokens(Mode::Light, Accent::Custom, rgb(250, 240, 80), false).accent_text,
            rgb(24, 20, 30)
        );
        assert_eq!(
            tokens(Mode::Dark, Accent::Custom, rgb(30, 40, 70), false).accent_text,
            rgb(255, 255, 255)
        );
    }
}
