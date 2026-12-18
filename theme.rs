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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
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
    };
    let (bg, card, ink, mute, line) = if dark {
        (
            rgb(18, 16, 28),
            rgb(30, 27, 45),
            rgb(236, 232, 248),
            rgb(160, 150, 190),
            rgb(54, 48, 78),
        )
    } else {
        (
            rgb(247, 246, 250),
            rgb(255, 255, 255),
            rgb(40, 30, 58),
            rgb(108, 96, 134),
            rgb(227, 220, 240),
        )
    };
    let header = if dark {
        mix(bg, base, 28)
    } else {
        mix(ink, base, 22)
    };
    let accent_soft = mix(
        base,
        if dark {
            rgb(220, 215, 240)
        } else {
            rgb(255, 255, 255)
        },
        if dark { 38 } else { 55 },
    );
    let tint = mix(
        base,
        if dark { bg } else { rgb(255, 255, 255) },
        if dark { 72 } else { 86 },
    );
    Tokens {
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
        header_text: if dark {
            rgb(240, 236, 250)
        } else {
            rgb(55, 35, 80)
        },
        success: if dark {
            rgb(76, 205, 135)
        } else {
            rgb(28, 132, 80)
        },
        warning: rgb(226, 150, 30),
        error: rgb(222, 58, 58),
        info: base,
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
