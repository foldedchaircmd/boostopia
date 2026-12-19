//! Owner-drawn UI: one window, no child controls. Drawing primitives, header, sidebar, scrolling.
use crate::app::*;
use crate::win::w;
use boostopia::core::shell;
use boostopia::core::theme::{self, Accent, Mode};
use std::{mem, ptr};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}
pub const BG: u32 = 0xFF00_0000;
pub const PLUM: u32 = 0xFF00_0001;
pub const HAIR: u32 = 0xFF00_0002;
pub const HAIR_D: u32 = 0xFF00_0003;
pub const HAIR_T: u32 = 0xFF00_0004;
pub const MUTE: u32 = 0xFF00_0005;
pub const LINE: u32 = 0xFF00_0006;
pub const SOFT: u32 = 0xFF00_0007;
pub const CARD: u32 = 0xFF00_0008;
pub const WHITE: u32 = rgb(255, 255, 255);
pub const HAT: u32 = rgb(222, 58, 58);
pub const HAT_T: u32 = rgb(253, 231, 231);
pub const AMBER: u32 = rgb(226, 150, 30);
pub const OK: u32 = 0xFF00_000E;
pub const ACCENT_TEXT: u32 = 0xFF00_0009;
pub const SURFACE_ALT: u32 = 0xFF00_000A;
pub const SURFACE_RAISED: u32 = 0xFF00_000B;
pub const SURFACE_HOVER: u32 = 0xFF00_000C;
pub const BORDER_SUBTLE: u32 = 0xFF00_000D;
pub const BORDER_FOCUS: u32 = 0xFF00_000F;
pub const WARN: u32 = 0xFF00_0010;
pub const ERROR: u32 = 0xFF00_0011;
pub const INFO: u32 = 0xFF00_0012;
// bg, card, ink, mute, line, header, accent, accent light, tint, header text
pub const THEMES: [(&str, [u32; 10]); 5] = [
    (
        "Lavender",
        [
            rgb(244, 240, 251),
            WHITE,
            rgb(40, 30, 58),
            rgb(108, 96, 134),
            rgb(227, 220, 240),
            rgb(40, 28, 64),
            rgb(116, 76, 190),
            rgb(167, 128, 232),
            rgb(238, 231, 251),
            rgb(206, 192, 236),
        ],
    ),
    (
        "Midnight",
        [
            rgb(18, 16, 28),
            rgb(30, 27, 45),
            rgb(236, 232, 248),
            rgb(160, 150, 190),
            rgb(54, 48, 78),
            rgb(10, 8, 20),
            rgb(132, 96, 228),
            rgb(170, 140, 244),
            rgb(44, 38, 68),
            rgb(190, 176, 232),
        ],
    ),
    (
        "Mint",
        [
            rgb(239, 248, 245),
            WHITE,
            rgb(16, 48, 43),
            rgb(82, 116, 108),
            rgb(207, 231, 223),
            rgb(14, 58, 52),
            rgb(20, 132, 108),
            rgb(78, 190, 160),
            rgb(223, 243, 236),
            rgb(176, 226, 210),
        ],
    ),
    (
        "Santa",
        [
            rgb(252, 244, 244),
            WHITE,
            rgb(62, 24, 30),
            rgb(140, 92, 98),
            rgb(240, 218, 220),
            rgb(88, 20, 34),
            rgb(190, 44, 58),
            rgb(232, 112, 114),
            rgb(252, 230, 230),
            rgb(246, 198, 200),
        ],
    ),
    (
        "Ocean",
        [
            rgb(238, 245, 252),
            WHITE,
            rgb(18, 36, 60),
            rgb(84, 106, 136),
            rgb(212, 226, 242),
            rgb(14, 40, 72),
            rgb(30, 110, 200),
            rgb(96, 166, 236),
            rgb(224, 236, 250),
            rgb(176, 206, 240),
        ],
    ),
];
pub fn col(c: u32, text: bool) -> u32 {
    if c >> 24 != 0xFF {
        return c;
    }
    let t = st().resolved_theme;
    match c & 0xFF {
        0 => t.bg,
        1 => if text { t.ink } else { t.header },
        2 => t.accent_soft,
        3 => t.accent,
        4 => t.tint,
        5 => t.mute,
        6 => t.line,
        7 => t.header_text,
        9 => t.accent_text,
        10 => t.surface_alt,
        11 => t.surface_raised,
        12 => t.surface_hover,
        13 => t.border_subtle,
        14 => t.success,
        15 => t.border_focus,
        16 => t.warning,
        17 => t.error,
        18 => t.info,
        _ => t.card,
    }
}
pub fn refresh_theme() {
    let s = st();
    let mode = match s.theme_mode.min(2) {
        1 => Mode::Dark,
        2 => Mode::FollowSystem,
        _ => Mode::Light,
    };
    let accent = match s.accent.min(5) {
        0 => Accent::Discord,
        1 => Accent::GitHub,
        2 => Accent::Reddit,
        3 => Accent::Monochrome,
        4 => Accent::Ocean,
        _ => Accent::Custom,
    };
    s.resolved_theme = theme::tokens(mode, accent, s.custom_accent, s.system_dark);
}
pub fn design_tokens() -> theme::Tokens {
    st().resolved_theme
}
pub fn gap(v: i32) -> i32 {
    theme::spacing(v, st().density == 1)
}
pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    let f = |s: u32| (((a >> s) & 255) * (100 - t) + ((b >> s) & 255) * t) / 100;
    rgb(f(0), f(8), f(16))
}
pub const F_BODY: usize = 0;
pub const F_SMALL: usize = 1;
pub const F_BOLD: usize = 2;
pub const F_TITLE: usize = 3;
pub const F_NUM: usize = 4;
pub const F_MID: usize = 5;
pub const F_TINY: usize = 6;
#[derive(Clone, Copy, PartialEq)]
pub enum K {
    Fill,
    Soft,
    Danger,
    Hat,
    Ghost,
}

pub fn d(v: i32) -> i32 {
    (v * st().dpi + 48) / 96
}
#[inline]
fn rx(x: i32) -> i32 {
    let s = st();
    if s.content_transform { s.layout.map_content_x(x) } else { x }
}
#[inline]
fn rw(width: i32) -> i32 {
    let s = st();
    if s.content_transform { s.layout.map_content_w(width) } else { width }
}
pub fn hot(x: i32, y: i32, wd: i32, ht: i32) -> bool {
    let s = st();
    let (x, wd) = if s.content_transform { (s.layout.map_content_x(x), s.layout.map_content_w(wd)) } else { (x, wd) };
    s.mx >= x
        && s.mx < x + wd
        && s.my >= y
        && s.my < y + ht
        && s.clip.map(|c| s.my >= c.0 && s.my < c.1).unwrap_or(true)
}
pub fn hit(x: i32, y: i32, wd: i32, ht: i32, a: Act) {
    let s = st();
    let (x, wd) = if s.content_transform { (s.layout.map_content_x(x), s.layout.map_content_w(wd)) } else { (x, wd) };
    let (mut y0, mut y1) = (y, y + ht);
    if let Some((t, b)) = s.clip {
        y0 = y0.max(t);
        y1 = y1.min(b);
    }
    if y1 > y0 {
        s.hits.push((x, y0, wd, y1 - y0, a));
    }
}
pub fn hit_at(x: i32, y: i32) -> i32 {
    for (i, h) in st().hits.iter().enumerate().rev() {
        if x >= h.0 && x < h.0 + h.2 && y >= h.1 && y < h.1 + h.3 {
            return i as i32;
        }
    }
    -1
}
pub fn level(p: u32) -> u32 {
    if p < 75 {
        HAIR_D
    } else if p < 88 {
        AMBER
    } else {
        HAT
    }
}

pub unsafe fn fillr(dc: HDC, x: i32, y: i32, wd: i32, ht: i32, c: u32) {
    SetDCBrushColor(dc, col(c, false));
    let (x, wd) = (rx(x), rw(wd));
    let r = RECT {
        left: d(x),
        top: d(y),
        right: d(x + wd),
        bottom: d(y + ht),
    };
    FillRect(dc, &r, GetStockObject(DC_BRUSH));
}

/// Draw a locally stored BMP cover, cropped to fill its destination rectangle.
/// Returns false when the file cannot be loaded so callers can draw a safe generated fallback.
pub unsafe fn draw_bitmap(dc: HDC, key: u64, path: &str, x: i32, y: i32, width: i32, height: i32) -> bool {
    if width <= 0 || height <= 0 {
        return false;
    }
    let bitmap = if let Some(cached) = st().artwork_cache.get(&key).copied() {
        if cached == 0 {
            return false;
        }
        cached as HBITMAP
    } else {
        let path_w = w(path);
        let loaded = LoadImageW(
            0,
            path_w.as_ptr(),
            0,
            0,
            0,
            0x0010 | 0x2000, // LR_LOADFROMFILE | LR_CREATEDIBSECTION
        ) as HBITMAP;
        if loaded == 0 {
            st().artwork_cache.insert(key, 0);
            return false;
        }
        st().artwork_cache.insert(key, loaded as isize);
        loaded
    };
    let memory_dc = CreateCompatibleDC(dc);
    if memory_dc == 0 {
        return false;
    }
    let old = SelectObject(memory_dc, bitmap as HGDIOBJ);
    let mut info: BITMAP = mem::zeroed();
    let object_size = GetObjectW(
        bitmap as HGDIOBJ,
        mem::size_of::<BITMAP>() as i32,
        &mut info as *mut BITMAP as *mut core::ffi::c_void,
    );
    let mut ok = false;
    if object_size != 0 && info.bmWidth > 0 && info.bmHeight > 0 {
        let dx = d(rx(x));
        let dy = d(y);
        let dw = d(rw(width)).max(1);
        let dh = d(height).max(1);
        let sw = info.bmWidth;
        let sh = info.bmHeight;
        let target_ratio = dw as f64 / dh as f64;
        let source_ratio = sw as f64 / sh as f64;
        let (sx, sy, source_w, source_h) = if source_ratio > target_ratio {
            let crop_w = ((sh as f64 * target_ratio).round() as i32).clamp(1, sw);
            ((sw - crop_w) / 2, 0, crop_w, sh)
        } else {
            let crop_h = ((sw as f64 / target_ratio).round() as i32).clamp(1, sh);
            (0, (sh - crop_h) / 2, sw, crop_h)
        };
        let saved = SaveDC(dc);
        if saved == 0 {
            SelectObject(memory_dc, old);
            DeleteDC(memory_dc);
            return false;
        }
        IntersectClipRect(dc, dx, dy, dx + dw, dy + dh);
        ok = StretchBlt(
            dc,
            dx,
            dy,
            dw,
            dh,
            memory_dc,
            sx,
            sy,
            source_w,
            source_h,
            SRCCOPY,
        ) != 0;
        RestoreDC(dc, saved);
    }
    SelectObject(memory_dc, old);
    DeleteDC(memory_dc);
    ok
}

pub unsafe fn rrect(
    dc: HDC,
    x: i32,
    y: i32,
    wd: i32,
    ht: i32,
    rad: i32,
    fill: Option<u32>,
    line: Option<u32>,
) {
    let (x, wd) = (rx(x), rw(wd));
    match fill {
        Some(c) => {
            SetDCBrushColor(dc, col(c, false));
            SelectObject(dc, GetStockObject(DC_BRUSH));
        }
        None => {
            SelectObject(dc, GetStockObject(NULL_BRUSH));
        }
    }
    match line {
        Some(c) => {
            SetDCPenColor(dc, col(c, false));
            SelectObject(dc, GetStockObject(DC_PEN));
        }
        None => {
            SelectObject(dc, GetStockObject(NULL_PEN));
        }
    }
    RoundRect(
        dc,
        d(x),
        d(y),
        d(x + wd) + 1,
        d(y + ht) + 1,
        d(rad) * 2,
        d(rad) * 2,
    );
}
/// fl: 0 left, 1 centre, 2 right, +4 vertically centred. Single line with ellipsis.
pub unsafe fn dt(dc: HDC, x: i32, y: i32, wd: i32, ht: i32, s: &str, c: u32, f: usize, fl: u32) {
    let (x, wd) = (rx(x), rw(wd));
    if s.is_empty() || wd <= 0 {
        return;
    }
    SelectObject(dc, st().fonts[f]);
    SetTextColor(dc, col(c, true));
    let v = w(s);
    let mut r = RECT {
        left: d(x),
        top: d(y),
        right: d(x + wd),
        bottom: d(y + ht),
    };
    DrawTextW(
        dc,
        v.as_ptr(),
        v.len() as i32 - 1,
        &mut r,
        fl | 0x20 | 0x800 | 0x8000,
    );
}
/// Word-wrapped text; returns height used (design px).
pub unsafe fn para(dc: HDC, x: i32, y: i32, wd: i32, s: &str, c: u32, f: usize) -> i32 {
    let (x, wd) = (rx(x), rw(wd));
    if s.is_empty() {
        return 0;
    }
    SelectObject(dc, st().fonts[f]);
    SetTextColor(dc, col(c, true));
    let v = w(s);
    let mut r = RECT {
        left: d(x),
        top: d(y),
        right: d(x + wd),
        bottom: d(y) + 4000,
    };
    DrawTextW(
        dc,
        v.as_ptr(),
        v.len() as i32 - 1,
        &mut r,
        0x10 | 0x400 | 0x800,
    );
    let h = (r.bottom - r.top) * 96 / st().dpi.max(1);
    DrawTextW(dc, v.as_ptr(), v.len() as i32 - 1, &mut r, 0x10 | 0x800);
    h
}
pub unsafe fn button(dc: HDC, x: i32, y: i32, wd: i32, ht: i32, label: &str, k: K, a: Act) {
    let h = hot(x, y, wd, ht);
    let (fill, line, tc) = match k {
        K::Fill => (if h { HAIR } else { HAIR_D }, None, ACCENT_TEXT),
        K::Soft => (if h { HAIR_T } else { CARD }, Some(HAIR), PLUM),
        K::Danger => (if h { HAT_T } else { CARD }, Some(HAT), HAT),
        K::Hat => (if h { rgb(240, 84, 84) } else { HAT }, None, WHITE),
        K::Ghost => (if h { HAIR_D } else { PLUM }, Some(HAIR), WHITE),
    };
    rrect(dc, x, y, wd, ht, design_tokens().metrics.radius_md, Some(fill), line);
    dt(dc, x + 4, y, wd - 8, ht, label, tc, F_BOLD, 5);
    hit(x, y, wd, ht, a);
}
pub unsafe fn toggle(dc: HDC, x: i32, y: i32, on: bool) {
    rrect(
        dc,
        x,
        y,
        38,
        22,
        11,
        Some(if on { HAIR_D } else { LINE }),
        None,
    );
    rrect(
        dc,
        if on { x + 18 } else { x + 2 },
        y + 2,
        18,
        18,
        9,
        Some(WHITE),
        None,
    );
}
pub unsafe fn card(dc: HDC, x: i32, y: i32, wd: i32, ht: i32) {
    let m = design_tokens().metrics;
    rrect(dc, x, y, wd, ht, m.radius_lg, Some(CARD), Some(BORDER_SUBTLE));
}
pub unsafe fn badge(dc: HDC, x: i32, y: i32, s: &str, c: u32) -> i32 {
    let wd = 12 + s.chars().count() as i32 * 6;
    rrect(dc, x, y, wd, 18, 9, None, Some(c));
    dt(dc, x, y, wd, 18, s, c, F_TINY, 5);
    wd + 6
}
/// Toggle row card: returns next y.
pub unsafe fn trow(dc: HDC, y: i32, on: bool, title: &str, desc: &str, a: Act) -> i32 {
    let ht = gap(48);
    card(dc, CX, y, CW, ht);
    if hot(CX, y, CW, ht) {
        rrect(dc, CX, y, CW, ht, 10, Some(HAIR_T), Some(LINE));
    }
    toggle(dc, CX + 12, y + gap(13), on);
    dt(
        dc,
        CX + 64,
        y + gap(4),
        CW - 76,
        gap(22),
        title,
        PLUM,
        F_BOLD,
        4,
    );
    dt(
        dc,
        CX + 64,
        y + gap(25),
        CW - 76,
        gap(18),
        desc,
        MUTE,
        F_SMALL,
        4,
    );
    hit(CX, y, CW, ht, a);
    y + gap(54)
}
pub unsafe fn stepper(dc: HDC, x: i32, y: i32, text: &str, minus: Act, plus: Act) {
    button(dc, x, y, 28, 28, "−", K::Soft, minus);
    dt(dc, x + 30, y, 76, 28, text, PLUM, F_BOLD, 5);
    button(dc, x + 108, y, 28, 28, "+", K::Soft, plus);
}
pub unsafe fn chips(
    dc: HDC,
    x: i32,
    y: i32,
    wd: i32,
    labels: &[&str],
    sel: usize,
    act: impl Fn(usize) -> Act,
) {
    for (i, l) in labels.iter().enumerate() {
        button(
            dc,
            x + i as i32 * (wd + 6),
            y,
            wd,
            28,
            l,
            if i == sel { K::Fill } else { K::Soft },
            act(i),
        );
    }
}
pub unsafe fn section(dc: HDC, y: i32, t: &str) -> i32 {
    dt(dc, CX + 4, y, CW, gap(24), t, PLUM, F_MID, 4);
    y + gap(28)
}
pub unsafe fn spark(
    dc: HDC,
    x: i32,
    y: i32,
    wd: i32,
    ht: i32,
    vals: &[Option<f64>],
    maxv: f64,
    c: u32,
) {
    rrect(dc, x, y, wd, ht, 6, Some(BG), Some(LINE));
    let pts: Vec<POINT> = vals
        .iter()
        .enumerate()
        .filter_map(|(i, v)| {
            v.map(|v| POINT {
                x: d(rx(x + 4 + (i as i32 * (wd - 8)) / (vals.len().max(2) as i32 - 1))),
                y: d(y + ht - 4 - ((v / maxv.max(1e-9)).clamp(0.0, 1.0) * (ht - 8) as f64) as i32),
            })
        })
        .collect();
    if pts.len() >= 2 {
        let pen = CreatePen(0, d(2).max(1), col(c, false));
        let old = SelectObject(dc, pen);
        Polyline(dc, pts.as_ptr(), pts.len() as i32);
        SelectObject(dc, old);
        DeleteObject(pen);
    }
}


unsafe fn nav_poly<const N: usize>(dc: HDC, x: i32, y: i32, points: [(i32, i32); N], color: u32) {
    if N < 2 { return; }
    let pts: [POINT; N] = std::array::from_fn(|i| POINT {
        x: d(x + points[i].0),
        y: d(y + points[i].1),
    });
    let pen = CreatePen(0, d(2).max(1), col(color, false));
    if pen == 0 { return; }
    let old = SelectObject(dc, pen);
    Polyline(dc, pts.as_ptr(), N as i32);
    SelectObject(dc, old);
    DeleteObject(pen);
}

unsafe fn nav_circle(dc: HDC, x: i32, y: i32, radius: i32, color: u32) {
    let pen = CreatePen(0, d(2).max(1), col(color, false));
    if pen == 0 { return; }
    let old_pen = SelectObject(dc, pen);
    let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
    Ellipse(dc, d(x), d(y), d(x + radius * 2), d(y + radius * 2));
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
    DeleteObject(pen);
}

/// Small native vector glyphs for the fixed navigation rail.
unsafe fn draw_nav_icon(dc: HDC, page: usize, x: i32, y: i32, color: u32) {
    match page {
        // Overview — home / system hub.
        0 => {
            nav_poly(dc, x, y, [(3, 11), (12, 3), (21, 11), (21, 21), (3, 21), (3, 11)], color);
            nav_poly(dc, x, y, [(9, 21), (9, 14), (15, 14), (15, 21)], color);
        }
        // Game Library — controller.
        1 => {
            nav_poly(dc, x, y, [(3, 9), (5, 6), (19, 6), (21, 9), (22, 16), (18, 20), (14, 17), (10, 17), (6, 20), (2, 16), (3, 9)], color);
            nav_poly(dc, x, y, [(6, 11), (10, 11)], color);
            nav_poly(dc, x, y, [(8, 9), (8, 13)], color);
            nav_circle(dc, x + 15, y + 9, 1, color);
            nav_circle(dc, x + 18, y + 12, 1, color);
        }
        // Live Session — monitor with a live trace.
        2 => {
            nav_poly(dc, x, y, [(3, 4), (21, 4), (21, 17), (3, 17), (3, 4)], color);
            nav_poly(dc, x, y, [(7, 21), (17, 21)], color);
            nav_poly(dc, x, y, [(12, 17), (12, 21)], color);
            nav_poly(dc, x, y, [(5, 11), (8, 11), (10, 7), (13, 14), (16, 9), (19, 9)], color);
        }
        // Diagnostics — magnifier and finding marker.
        6 => {
            nav_circle(dc, x + 3, y + 2, 7, color);
            nav_poly(dc, x, y, [(15, 16), (21, 22)], color);
            nav_poly(dc, x, y, [(8, 11), (10, 13), (14, 8)], color);
        }
        // Tweaks — adjustable sliders.
        4 => {
            nav_poly(dc, x, y, [(3, 6), (21, 6)], color);
            nav_poly(dc, x, y, [(3, 12), (21, 12)], color);
            nav_poly(dc, x, y, [(3, 18), (21, 18)], color);
            nav_circle(dc, x + 6, y + 3, 3, color);
            nav_circle(dc, x + 14, y + 9, 3, color);
            nav_circle(dc, x + 9, y + 15, 3, color);
        }
        // Maintenance — wrench.
        3 => {
            nav_poly(dc, x, y, [(5, 4), (9, 8), (7, 11), (4, 8), (3, 5), (5, 4)], color);
            nav_poly(dc, x, y, [(8, 10), (18, 20), (21, 17), (11, 7)], color);
            nav_circle(dc, x + 16, y + 15, 2, color);
        }
        // PC & Hardware — processor.
        7 => {
            nav_poly(dc, x, y, [(6, 6), (18, 6), (18, 18), (6, 18), (6, 6)], color);
            nav_poly(dc, x, y, [(9, 9), (15, 9), (15, 15), (9, 15), (9, 9)], color);
            nav_poly(dc, x, y, [(9, 2), (9, 6)], color);
            nav_poly(dc, x, y, [(15, 2), (15, 6)], color);
            nav_poly(dc, x, y, [(9, 18), (9, 22)], color);
            nav_poly(dc, x, y, [(15, 18), (15, 22)], color);
            nav_poly(dc, x, y, [(2, 9), (6, 9)], color);
            nav_poly(dc, x, y, [(2, 15), (6, 15)], color);
            nav_poly(dc, x, y, [(18, 9), (22, 9)], color);
            nav_poly(dc, x, y, [(18, 15), (22, 15)], color);
        }
        // Startup & Apps — launch arrow.
        5 => {
            nav_poly(dc, x, y, [(4, 19), (7, 11), (15, 3), (20, 2), (19, 7), (11, 15), (4, 19)], color);
            nav_poly(dc, x, y, [(7, 17), (5, 21), (10, 19)], color);
            nav_circle(dc, x + 12, y + 6, 2, color);
        }
        // Change Journal — document and entries.
        8 => {
            nav_poly(dc, x, y, [(5, 3), (15, 3), (20, 8), (20, 21), (5, 21), (5, 3)], color);
            nav_poly(dc, x, y, [(15, 3), (15, 8), (20, 8)], color);
            nav_poly(dc, x, y, [(8, 12), (17, 12)], color);
            nav_poly(dc, x, y, [(8, 16), (17, 16)], color);
        }
        // Settings — gear-like ring with hub.
        9 => {
            nav_circle(dc, x + 6, y + 6, 6, color);
            nav_circle(dc, x + 10, y + 10, 2, color);
            nav_poly(dc, x, y, [(12, 1), (12, 5)], color);
            nav_poly(dc, x, y, [(12, 19), (12, 23)], color);
            nav_poly(dc, x, y, [(1, 12), (5, 12)], color);
            nav_poly(dc, x, y, [(19, 12), (23, 12)], color);
        }
        // Appearance — palette.
        10 => {
            nav_circle(dc, x + 2, y + 2, 9, color);
            nav_circle(dc, x + 6, y + 6, 1, color);
            nav_circle(dc, x + 11, y + 5, 1, color);
            nav_circle(dc, x + 13, y + 10, 1, color);
            nav_poly(dc, x, y, [(16, 14), (19, 14), (21, 12)], color);
        }
        _ => nav_circle(dc, x + 6, y + 6, 6, color),
    }
}

pub unsafe fn draw_all(dc: HDC) {
    refresh_theme();
    let s = st();
    s.content_transform = false;
    s.clip = None;
    let l = s.layout;
    fillr(dc, 0, 0, l.client_w, l.client_h, BG);

    // Persistent application shell: compact header + fixed icon rail.
    fillr(dc, 0, 0, l.sidebar_w, l.client_h, SURFACE_ALT);
    fillr(dc, l.sidebar_w, 0, l.client_w - l.sidebar_w, HEAD, CARD);
    fillr(dc, l.sidebar_w, HEAD - 1, l.client_w - l.sidebar_w, 1, BORDER_SUBTLE);
    fillr(dc, l.sidebar_w - 1, 0, 1, l.client_h, BORDER_SUBTLE);

    // Use the application mark in the rail. The optional mascot remains user-controlled.
    if cfg(3) == 1 && s.icon != 0 {
        DrawIconEx(dc, d(14), d(8), s.icon, d(40), d(40), 0, 0, 3);
    } else {
        rrect(dc, 14, 8, 40, 40, 12, Some(HAIR_D), None);
        dt(dc, 14, 8, 40, 40, "B", WHITE, F_TITLE, 5);
    }

    let page_title = if s.welcome {
        "Welcome to Boostopia"
    } else {
        shell::nav_item_for_page(s.page).map(|item| item.label).unwrap_or("Overview")
    };
    let now = windows_sys::Win32::System::SystemInformation::GetTickCount64();
    let msg_on = now < s.msg_until;
    let subtitle = if msg_on {
        s.msg.clone()
    } else if s.boosted {
        format!("LIVE SESSION  ·  {}  ·  CPU {}  ·  RAM {}", s.gname, s.cpu_txt(), s.ram_txt())
    } else {
        match s.page {
            0 => "System overview and optimization status".to_string(),
            1 => "Your installed games and per-game optimization profiles".to_string(),
            2 => "Live performance telemetry and session markers".to_string(),
            3 => "Review cleanup operations and their impact".to_string(),
            4 => "Review available system tweaks and safeguards".to_string(),
            5 => "Manage applications that start with Windows".to_string(),
            6 => "Crash evidence and diagnostic findings".to_string(),
            7 => "Hardware inventory and system information".to_string(),
            8 => "A record of changes and restoration history".to_string(),
            9 => "Application behavior and safety preferences".to_string(),
            10 => "Themes, density and visual preferences".to_string(),
            _ => "Set up your local gaming optimization workspace".to_string(),
        }
    };
    let title_x = l.content_x;
    let subtitle_w = if s.boosted {
        l.client_w - title_x - 430
    } else {
        l.client_w - title_x - 190
    };
    dt(dc, title_x, 6, 460, 27, page_title, PLUM, F_TITLE, 4);
    dt(dc, title_x, 32, subtitle_w.max(100), 17, &subtitle, MUTE, F_SMALL, 4);

    if s.boosted {
        let mut right = l.client_w - 12;
        button(dc, right - 126, 10, 114, 36, "Restore", K::Hat, Act::Restore);
        right -= 134;
        if s.browsers_open && opt(O_CLOSEB) {
            button(dc, right - 132, 10, 124, 36, "Close browsers", K::Soft, Act::CloseBrowsers);
            right -= 142;
        }
        button(dc, right - 94, 10, 86, 36, "Mark lag", K::Ghost, Act::MarkLag);
    } else {
        button(dc, l.client_w - 146, 10, 132, 36, "Boost now", K::Fill, Act::Boost);
    }

    // Draw the icon rail without group headings or permanent text labels.
    let nav_saved = SaveDC(dc);
    IntersectClipRect(dc, d(0), d(l.nav_top), d(l.sidebar_w), d(l.nav_bottom));
    s.clip = Some((l.nav_top, l.nav_bottom));
    let mut y = l.nav_top - s.nav_scroll;
    let mut group_index = 0u8;
    let mut tooltip: Option<(&'static str, i32)> = None;

    for group in shell::NavGroup::ORDER {
        if group_index > 0 {
            let divider_y = y + shell::NAV_GAP_H / 2;
            fillr(dc, 22, divider_y, l.sidebar_w - 44, 1, BORDER_SUBTLE);
            y += shell::NAV_GAP_H;
        }
        y += shell::NAV_GROUP_H;

        for item in shell::NAV_ITEMS.iter().filter(|item| item.group == group) {
            let row_y = y;
            let row_x = (l.sidebar_w - 52) / 2;
            let row_w = 52;
            let row_h = 44;
            let active = s.page == item.page_id && !s.welcome;
            let hovered = hot(row_x, row_y, row_w, row_h);

            if active {
                rrect(dc, row_x, row_y, row_w, row_h, 12, Some(HAIR_T), Some(BORDER_SUBTLE));
                fillr(dc, 0, row_y + 11, 3, 22, HAIR_D);
            } else if hovered {
                rrect(dc, row_x, row_y, row_w, row_h, 12, Some(SURFACE_HOVER), None);
            }

            draw_nav_icon(
                dc,
                item.page_id,
                (l.sidebar_w - 24) / 2,
                row_y + 10,
                if active { HAIR_D } else { MUTE },
            );
            hit(row_x, row_y, row_w, row_h, Act::Tab(item.page_id));
            if hovered {
                tooltip = Some((item.label, row_y + 7));
            }
            y += shell::NAV_ITEM_H;
        }
        group_index = group_index.saturating_add(1);
    }

    s.clip = None;
    RestoreDC(dc, nav_saved);
    let nav_max = shell::nav_scroll_max(l, 0);
    s.nav_scroll = s.nav_scroll.clamp(0, nav_max);
    if nav_max > 0 {
        let track = (l.nav_bottom - l.nav_top).max(1);
        let thumb = (track * track / (track + nav_max)).max(22);
        let top = l.nav_top + s.nav_scroll * (track - thumb).max(0) / nav_max;
        fillr(dc, l.sidebar_w - 4, l.nav_top, 2, track, BORDER_SUBTLE);
        fillr(dc, l.sidebar_w - 4, top, 2, thumb, HAIR_D);
    }

    // A small pinned account/mode marker replaces the old two-line text footer.
    rrect(dc, 25, l.footer_y + 3, 18, 18, 9, Some(if s.elevated { OK } else { SURFACE_RAISED }), Some(BORDER_SUBTLE));
    dt(
        dc,
        8,
        l.footer_y + 22,
        l.sidebar_w - 16,
        14,
        if s.elevated { "ADMIN" } else { "LOCAL" },
        MUTE,
        F_TINY,
        5,
    );

    // Existing pages still render through the same owner-drawn dispatch and hit-test path.
    let saved = SaveDC(dc);
    IntersectClipRect(
        dc,
        d(l.content_x),
        d(l.content_y),
        d(l.content_x + l.content_w),
        d(l.content_bottom),
    );
    s.clip = Some((l.content_y, l.content_bottom));
    s.content_transform = true;
    let pg = if s.welcome { P_WELCOME } else { s.page };
    let y0 = CT - s.scroll[pg];
    let end = match pg {
        0 => crate::pages_a::home(dc, y0),
        1 => crate::pages_a::games(dc, y0),
        2 => crate::pages_a::blackbox(dc, y0),
        3 => crate::pages_b::clean(dc, y0),
        4 => crate::pages_b::tweaks(dc, y0),
        5 => crate::pages_b::startup(dc, y0),
        6 => crate::pages_c::crashes(dc, y0),
        7 => crate::pages_c::system(dc, y0),
        8 => crate::pages_c::safety(dc, y0),
        9 => crate::pages_c::options(dc, y0),
        10 => crate::pages_c::style(dc, y0),
        _ => crate::pages_c::welcome(dc, y0),
    };
    s.content_h = end - y0 + 12;
    s.content_transform = false;
    s.clip = None;
    RestoreDC(dc, saved);

    let view = (l.content_bottom - l.content_y).max(1);
    if s.content_h > view {
        let thumb = (view * view / s.content_h).max(24);
        let max_scroll = s.content_h - view;
        let bar_x = (l.content_x + l.content_w + 4).min(l.client_w - 6);
        fillr(dc, bar_x, l.content_y, 3, view, BORDER_SUBTLE);
        fillr(
            dc,
            bar_x,
            l.content_y + s.scroll[pg] * (view - thumb) / max_scroll.max(1),
            3,
            thumb,
            HAIR_D,
        );
    }

    // Native hover tooltip for the otherwise text-free navigation rail.
    if let Some((label, tip_y)) = tooltip {
        let tip_w = (label.chars().count() as i32 * 7 + 24).clamp(96, 180);
        let tip_y = tip_y.clamp(HEAD + 4, l.client_h - 38);
        rrect(
            dc,
            l.sidebar_w + 8,
            tip_y,
            tip_w,
            30,
            8,
            Some(SURFACE_RAISED),
            Some(BORDER_SUBTLE),
        );
        dt(dc, l.sidebar_w + 16, tip_y, tip_w - 16, 30, label, PLUM, F_SMALL, 4);
    }
}

pub fn clamp_scroll() {
    let s = st();
    let pg = if s.welcome { P_WELCOME } else { s.page };
    let maxs = (s.content_h - (s.layout.content_bottom - s.layout.content_y)).max(0);
    s.scroll[pg] = s.scroll[pg].clamp(0, maxs);
}

pub unsafe fn paint(hw: HWND) {
    let mut ps: PAINTSTRUCT = mem::zeroed();
    let hdc = BeginPaint(hw, &mut ps);
    let mut rc: RECT = mem::zeroed();
    GetClientRect(hw, &mut rc);
    let dc = CreateCompatibleDC(hdc);
    let bmp = CreateCompatibleBitmap(hdc, rc.right.max(1), rc.bottom.max(1));
    let old = SelectObject(dc, bmp);
    SetBkMode(dc, 1);
    st().hits.clear();
    draw_all(dc);
    BitBlt(hdc, 0, 0, rc.right, rc.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(hw, &ps);
    let _ = ptr::null::<u8>();
}

/// (Re)creates fonts + header icon for the current DPI and size preset; destroys the old ones.
pub unsafe fn refresh_layout(hw: HWND) {
    let s = st();
    let mut rc: RECT = mem::zeroed();
    GetClientRect(hw, &mut rc);
    let scale = s.dpi.max(1);
    let w = (rc.right.max(1) * 96 / scale).max(1);
    let h = (rc.bottom.max(1) * 96 / scale).max(1);
    s.layout = boostopia::core::shell::Layout::new(w, h, s.nav_compact_user);
    let nav_max = boostopia::core::shell::nav_scroll_max(s.layout, s.nav_collapsed);
    s.nav_scroll = s.nav_scroll.clamp(0, nav_max);
    s.hits.clear();
    clamp_scroll();
}

pub unsafe fn apply_size(_resize: bool) {
    let s = st();
    s.dpi = s.sys_dpi.max(96) * [100, 115, 130][cfg(2).min(2)] / 100;
    refresh_theme();
    let metrics = design_tokens().metrics;
    let font = |h: i32, wt: i32, face: &str| {
        CreateFontW(-d(h), 0, 0, 0, wt, 0, 0, 0, 1, 0, 0, 5, 0, w(face).as_ptr())
    };
    for f in s.fonts {
        if f != 0 {
            DeleteObject(f);
        }
    }
    s.fonts = [
        font(metrics.font_body, 400, "Segoe UI"),
        font(metrics.font_small, 400, "Segoe UI"),
        font(metrics.font_body, 600, "Segoe UI"),
        font(metrics.font_heading, 650, "Segoe UI Semibold"),
        font(metrics.font_display, 650, "Bahnschrift SemiCondensed"),
        font(17, 600, "Segoe UI Semibold"),
        font(metrics.font_tiny, 400, "Segoe UI"),
    ];
    if s.icon != 0 {
        DestroyIcon(s.icon);
    }
    s.icon = LoadImageW(
        windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null()),
        101 as *const u16,
        1,
        d(88),
        d(88),
        0,
    );
    refresh_layout(s.hwnd);
}
pub unsafe fn apply_caption() {
    refresh_theme();
    let hw = st().hwnd;
    let head = col(BG, false);
    for (a, v) in [
        (20u32, 1u32),
        (35, head),
        (36, rgb(240, 234, 252)),
        (34, head),
    ] {
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hw,
            a,
            &v as *const u32 as *const core::ffi::c_void,
            4,
        );
    }
}
