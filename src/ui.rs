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
pub const CARD: u32 = 0xFF00_0008;
pub const WHITE: u32 = rgb(255, 255, 255);
pub const HAT: u32 = rgb(239, 64, 59);
pub const HAT_T: u32 = rgb(243, 240, 232);
pub const AMBER: u32 = rgb(226, 150, 30);
pub const OK: u32 = 0xFF00_000E;
pub const ACCENT_TEXT: u32 = 0xFF00_0009;
pub const SURFACE_ALT: u32 = 0xFF00_000A;
pub const SURFACE_RAISED: u32 = 0xFF00_000B;
pub const SURFACE_HOVER: u32 = 0xFF00_000C;
pub const BORDER_SUBTLE: u32 = 0xFF00_000D;
pub const BORDER_FOCUS: u32 = 0xFF00_000F;
#[allow(dead_code)] // Used by semantic status components as page migrations land.
pub const WARN: u32 = 0xFF00_0010;
#[allow(dead_code)]
pub const ERROR: u32 = 0xFF00_0011;
#[allow(dead_code)]
pub const INFO: u32 = 0xFF00_0012;
// bg, card, ink, mute, line, header, accent, accent light, tint, header text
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
    let (accent, custom) = match s.accent.min(7) {
        0 => (Accent::Discord, s.custom_accent),
        1 => (Accent::GitHub, s.custom_accent),
        2 => (Accent::Reddit, s.custom_accent),
        3 => (Accent::Monochrome, s.custom_accent),
        4 => (Accent::Ocean, s.custom_accent),
        6 => (Accent::Reisen, s.custom_accent),
        7 => (Accent::Seasonal, seasonal_accent(s.season_override)),
        _ => (Accent::Custom, s.custom_accent),
    };
    s.resolved_theme = theme::tokens(mode, accent, custom, s.system_dark);
}
/// Resolve seasonal editions from the local Windows calendar without network access.
fn seasonal_accent(override_season: u8) -> u32 {
    let season = if override_season != 0 {
        override_season
    } else {
        let mut local: windows_sys::Win32::System::Time::SYSTEMTIME = unsafe { mem::zeroed() };
        unsafe { windows_sys::Win32::System::Time::GetLocalTime(&mut local); }
        let month = local.wMonth as i32;
        let day = local.wDay as i32;
        if month == 12 && (1..=26).contains(&day) {
            2 // Christmas
        } else {
            // Match the prototype's local-calendar rules. US Thanksgiving is the fourth
            // Thursday of November; Canada's is the second Monday of October.
            let region = st().season_region.min(1);
            let holiday_month = if region == 1 { 10 } else { 11 };
            let weekday = if region == 1 { 1 } else { 4 }; // Sunday=0, Monday=1, Thursday=4
            let nth = if region == 1 { 2 } else { 4 };
            let window = if region == 1 { (-3, 1) } else { (-6, 3) };
            let mut harvest = false;
            if month == holiday_month {
                let first_weekday = (local.wDayOfWeek as i32 - (day - 1)).rem_euclid(7);
                let holiday_day = 1 + (weekday - first_weekday).rem_euclid(7) + 7 * (nth - 1);
                let offset = day - holiday_day;
                harvest = offset >= window.0 && offset <= window.1;
            }
            if harvest {
                4 // Thanksgiving / harvest
            } else if (month == 10 && (1..=31).contains(&day)) || (month == 11 && day == 1) {
                3 // Halloween, unless Thanksgiving takes priority
            } else {
                1 // Redline
            }
        }
    };
    let css = match season {
        2 => "#315644",
        3 => "#E17A35",
        4 => "#C8793C",
        _ => "#EF403B",
    };
    theme::parse_hex(css).unwrap_or(rgb(239, 64, 59))
}

pub fn design_tokens() -> theme::Tokens {
    st().resolved_theme
}
pub fn gap(v: i32) -> i32 {
    theme::spacing(v, st().density == 1)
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
    s.mx >= x && s.mx < x + wd && s.my >= y && s.my < y + ht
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
/// Rounded panels use full rectangular hit targets so visible corners remain clickable.
pub fn hit_slant(x: i32, y: i32, w: i32, h: i32, _cut: i32, a: Act) {
    hit(x, y, w, h, a);
}
pub fn hot_slant(x: i32, y: i32, w: i32, h: i32, _cut: i32) -> bool {
    hot(x, y, w, h)
}
pub fn hit_at(x: i32, y: i32) -> i32 {
    for (i, h) in st().hits.iter().enumerate().rev() {
        if x >= h.0 && x < h.0 + h.2 && y >= h.1 && y < h.1 + h.3 {
            return i as i32;
        }
    }
    -1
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
fn artwork_file_stamp(path: &str) -> u128 {
    let Ok(meta) = std::fs::metadata(path) else { return 0; };
    if !meta.is_file() || meta.len() == 0 { return 0; }
    let modified = meta.modified().ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos()).unwrap_or(0);
    ((meta.len() as u128) << 64) ^ modified
}

pub fn clear_artwork_cache_entry(key: u64) {
    if let Some(entry) = st().artwork_cache.remove(&key) {
        if entry.bitmap != 0 {
            unsafe { DeleteObject(entry.bitmap as HGDIOBJ); }
        }
    }
}

unsafe fn load_artwork_bitmap(dc: HDC, path: &str) -> Option<(HBITMAP, i32, i32, bool)> {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if ext == "bmp" {
        let path_w = w(path);
        let bitmap = LoadImageW(0, path_w.as_ptr(), 0, 0, 0, 0x0010 | 0x2000) as HBITMAP;
        if bitmap == 0 { return None; }
        let mut info: BITMAP = mem::zeroed();
        if GetObjectW(bitmap as HGDIOBJ, mem::size_of::<BITMAP>() as i32,
            &mut info as *mut BITMAP as *mut core::ffi::c_void) == 0
            || info.bmWidth <= 0 || info.bmHeight <= 0 {
            DeleteObject(bitmap as HGDIOBJ);
            return None;
        }
        return Some((bitmap, info.bmWidth, info.bmHeight, false));
    }
    if !matches!(ext.as_str(), "jpg" | "jpeg" | "png") { return None; }

    let decoded = crate::wic::decode_file(path)?;
    let mut bmi: BITMAPINFO = mem::zeroed();
    bmi.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = decoded.width;
    bmi.bmiHeader.biHeight = -decoded.height;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    bmi.bmiHeader.biSizeImage = decoded.pixels.len().min(u32::MAX as usize) as u32;
    let mut bits: *mut core::ffi::c_void = ptr::null_mut();
    let bitmap = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, 0, 0);
    if bitmap == 0 || bits.is_null() {
        if bitmap != 0 { DeleteObject(bitmap as HGDIOBJ); }
        return None;
    }
    ptr::copy_nonoverlapping(decoded.pixels.as_ptr(), bits as *mut u8, decoded.pixels.len());
    Some((bitmap, decoded.width, decoded.height, true))
}

/// Draw a manually selected BMP or automatically resolved local Steam JPEG/PNG.
/// Cache identity includes path + file metadata; a replaced source invalidates the old HBITMAP.
pub unsafe fn draw_bitmap(dc: HDC, key: u64, path: &str, x: i32, y: i32, width: i32, height: i32) -> bool {
    if width <= 0 || height <= 0 || path.is_empty() { return false; }
    let stamp = artwork_file_stamp(path);
    let stale = st().artwork_cache.get(&key)
        .map(|e| e.path != path || e.stamp != stamp)
        .unwrap_or(false);
    if stale { clear_artwork_cache_entry(key); }

    if !st().artwork_cache.contains_key(&key) {
        let loaded = if stamp != 0 { load_artwork_bitmap(dc, path) } else { None };
        let entry = match loaded {
            Some((bitmap, width, height, alpha)) => ArtworkCacheEntry {
                path: path.to_string(), stamp, bitmap: bitmap as isize,
                width, height, premultiplied_alpha: alpha,
            },
            None => ArtworkCacheEntry {
                path: path.to_string(), stamp, bitmap: 0,
                width: 0, height: 0, premultiplied_alpha: false,
            },
        };
        st().artwork_cache.insert(key, entry);
    }

    let (bitmap, sw, sh, alpha) = match st().artwork_cache.get(&key) {
        Some(e) if e.bitmap != 0 && e.width > 0 && e.height > 0 =>
            (e.bitmap as HBITMAP, e.width, e.height, e.premultiplied_alpha),
        _ => return false,
    };
    let memory_dc = CreateCompatibleDC(dc);
    if memory_dc == 0 { return false; }
    let old = SelectObject(memory_dc, bitmap as HGDIOBJ);
    if old == 0 || old == (-1isize) as HGDIOBJ { DeleteDC(memory_dc); return false; }

    let dx = d(rx(x));
    let dy = d(y);
    let dw = d(rw(width)).max(1);
    let dh = d(height).max(1);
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
    let ok = if alpha {
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct BlendFunction { blend_op: u8, blend_flags: u8, source_alpha: u8, alpha_format: u8 }
        #[link(name = "msimg32")]
        unsafe extern "system" {
            fn AlphaBlend(
                hdc_dest: HDC, x_dest: i32, y_dest: i32, w_dest: i32, h_dest: i32,
                hdc_src: HDC, x_src: i32, y_src: i32, w_src: i32, h_src: i32,
                blend: BlendFunction,
            ) -> i32;
        }
        AlphaBlend(dc, dx, dy, dw, dh, memory_dc, sx, sy, source_w, source_h,
            BlendFunction { blend_op: 0, blend_flags: 0, source_alpha: 255, alpha_format: 1 }) != 0
    } else {
        StretchBlt(dc, dx, dy, dw, dh, memory_dc, sx, sy, source_w, source_h, SRCCOPY) != 0
    };
    RestoreDC(dc, saved);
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
    // Panels, chips and inputs share calm rounded geometry for a more polished native feel.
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
    let cut = (ht / 4).clamp(4, 8);
    let h = hot_slant(x, y, wd, ht, cut);
    let (fill, line, tc) = match k {
        K::Fill => (if h { HAIR } else { HAIR_D }, None, ACCENT_TEXT),
        K::Soft => (if h { HAIR_T } else { CARD }, Some(HAIR), PLUM),
        K::Danger => (if h { HAT_T } else { CARD }, Some(HAT), HAT),
        K::Hat => (if h { HAIR } else { HAIR_D }, None, ACCENT_TEXT),
        K::Ghost => (if h { HAIR_D } else { PLUM }, Some(HAIR), WHITE),
    };
    slant_panel(dc, x, y, wd, ht, cut, Some(fill), line);
    if h { accent_strip(dc, x + 6, y + 2, 18, 2, 5, HAT_T); }
    dt(dc, x + 4, y, wd - 8, ht, label, tc, F_BOLD, 5);
    hit_slant(x, y, wd, ht, cut, a);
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

// ---- Lunar Phantom drawing primitives -------------------------------------------------------
// All primitives take design coordinates and go through rx()/rw()/d(), exactly like rrect(),
// so drawn shapes and the hit regions registered by hit()/hit_slant() stay aligned.
// Secondary and moon accents follow the selected theme instead of staying purple.
pub const VIOLET: u32 = HAIR;
pub const MOON: u32 = MUTE;

/// Filled/outlined polygon in design coordinates (x goes through the legacy canvas mapping).
pub unsafe fn poly(dc: HDC, pts: &[(i32, i32)], fill: Option<u32>, line: Option<u32>) {
    if pts.len() < 3 {
        return;
    }
    let v: Vec<POINT> = pts.iter().map(|&(x, y)| POINT { x: d(rx(x)), y: d(y) }).collect();
    let saved = SaveDC(dc);
    if saved == 0 { return; }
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
    Polygon(dc, v.as_ptr(), v.len() as i32);
    RestoreDC(dc, saved);
}

/// Persona-style clipped panel with the asymmetric corners used by Redline v7.4.
pub unsafe fn slant_panel(dc: HDC, x: i32, y: i32, wd: i32, ht: i32, cut: i32, fill: Option<u32>, line: Option<u32>) {
    if wd <= 0 || ht <= 0 { return; }
    let c = cut.clamp(0, (wd.min(ht) / 3).max(0));
    poly(dc, &[
        (x, y),
        (x + wd - c, y),
        (x + wd, y + c),
        (x + wd, y + ht),
        (x + c, y + ht),
        (x, y + ht - c),
    ], fill, line);
}

/// Diagonal accent strip (parallelogram) leaning right by `lean` pixels.
pub unsafe fn accent_strip(dc: HDC, x: i32, y: i32, wd: i32, ht: i32, lean: i32, c: u32) {
    poly(dc, &[(x + lean, y), (x + wd + lean, y), (x + wd, y + ht), (x, y + ht)], Some(c), None);
}

/// Layered Persona-style frame: dark outer plate, crimson edge, inner plate.
pub unsafe fn layered_frame(dc: HDC, x: i32, y: i32, wd: i32, ht: i32, cut: i32, active: bool) {
    slant_panel(dc, x, y, wd, ht, cut, Some(if active { HAIR_D } else { BORDER_SUBTLE }), None);
    slant_panel(dc, x + 2, y + 2, wd - 4, ht - 4, (cut - 2).max(0), Some(CARD), None);
}

/// Crescent: a disc with a second background-colored disc offset over it.
pub unsafe fn crescent(dc: HDC, cx: i32, cy: i32, r: i32, c: u32, bg: u32) {
    let saved = SaveDC(dc);
    if saved == 0 { return; }
    for (dx, color) in [(0, c), (r * 2 / 5, bg)] {
        SetDCBrushColor(dc, col(color, false));
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(NULL_PEN));
        Ellipse(dc, d(rx(cx - r + dx)), d(cy - r), d(rx(cx + r + dx)) + 1, d(cy + r) + 1);
    }
    RestoreDC(dc, saved);
}

/// Segmented meter for real telemetry. None means unavailable, never an invented zero.
pub unsafe fn hud_meter(dc: HDC, x: i32, y: i32, wd: i32, pct: Option<f64>) {
    if wd <= 0 { return; }
    let h = 7;
    rrect(dc, x, y, wd, h, 4, Some(BORDER_SUBTLE), None);
    let Some(value) = pct else { return; };
    let fill_w = ((wd as f64 * (value.clamp(0.0, 100.0) / 100.0)).round() as i32).clamp(0, wd);
    if fill_w <= 0 { return; }
    let tone = if value >= 90.0 { HAT } else if value >= 75.0 { AMBER } else { VIOLET };
    rrect(dc, x, y, fill_w, h, 4, Some(tone), None);
}

/// Thin HUD corner brackets.
pub unsafe fn hud_corners(dc: HDC, x: i32, y: i32, wd: i32, ht: i32, c: u32) {
    let n = 14;
    fillr(dc, x, y, n, 2, c);
    fillr(dc, x, y, 2, n, c);
    fillr(dc, x + wd - n, y + ht - 2, n, 2, c);
    fillr(dc, x + wd - 2, y + ht - n, 2, n, c);
}

pub unsafe fn card(dc: HDC, x: i32, y: i32, wd: i32, ht: i32) {
    let cut = (ht / 4).clamp(4, 10);
    slant_panel(dc, x, y, wd, ht, cut, Some(CARD), Some(BORDER_SUBTLE));
    // Crimson tick on the top edge gives every panel the same Persona-style anchor.
    accent_strip(dc, x + cut + 2, y, 30_i32.min(wd / 3), 3, 6, HAIR_D);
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
    let cut = (ht / 4).clamp(4, 10);
    if hot_slant(CX, y, CW, ht, cut) {
        slant_panel(dc, CX, y, CW, ht, cut, Some(HAIR_T), Some(HAIR_D));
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
    hit_slant(CX, y, CW, ht, cut, a);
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


unsafe fn nav_pen(color: u32) -> HPEN {
    // Geometric pens give consistent thickness with rounded caps and joins at Windows DPI scales.
    let brush = LOGBRUSH { lbStyle: 0, lbColor: col(color, false), lbHatch: 0 };
    ExtCreatePen(0x0001_0000, d(2).max(1) as u32, &brush, 0, ptr::null())
}

unsafe fn nav_poly<const N: usize>(dc: HDC, x: i32, y: i32, points: [(i32, i32); N], color: u32) {
    if N < 2 { return; }
    let pts: [POINT; N] = std::array::from_fn(|i| POINT {
        x: d(x + points[i].0),
        y: d(y + points[i].1),
    });
    let pen = nav_pen(color);
    if pen == 0 { return; }
    let old = SelectObject(dc, pen);
    Polyline(dc, pts.as_ptr(), N as i32);
    SelectObject(dc, old);
    DeleteObject(pen);
}

unsafe fn nav_circle(dc: HDC, x: i32, y: i32, radius: i32, color: u32) {
    let pen = nav_pen(color);
    if pen == 0 { return; }
    let old_pen = SelectObject(dc, pen);
    let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
    Ellipse(dc, d(x), d(y), d(x + radius * 2), d(y + radius * 2));
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
    DeleteObject(pen);
}

/// Small native vector glyphs for the fixed navigation rail; each shape remains page-specific.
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

/// Draw Reisen only in the Overview hero; sidebar and app icon use the lunar brand mark.
pub unsafe fn draw_mascot(dc: HDC, x: i32, y: i32, size: i32) {
    let icon = st().icon;
    if icon == 0 || size <= 0 { return; }
    DrawIconEx(dc, d(rx(x)), d(y), icon, d(size), d(size), 0, 0, 3);
}

fn page_copy(page: usize) -> (&'static str, &'static str, &'static str) {
    match page {
        0 => ("01 / COMMAND", "Gaming system at a glance · live local telemetry and session status.", "COMMAND CENTER"),
        1 => ("02 / PROFILES", "Your registered game library, artwork, launch paths and per-game behavior.", "GAME ARCHIVE"),
        2 => ("03 / BENCHMARKS", "Session telemetry, lag incidents and measured performance comparisons.", "FIELD DATA"),
        3 => ("04 / MAINTENANCE", "Disk cleanup and automatic maintenance controls, with explicit opt-in.", "SYSTEM CARE"),
        4 => ("05 / TWEAKS", "Reversible performance changes. Every owned change is journaled for exact undo.", "LAB"),
        5 => ("06 / STARTUP", "Windows startup inventory and reversible enable/disable controls.", "BOOT SEQUENCE"),
        6 => ("07 / DIAGNOSTICS", "Windows crash and hardware evidence. Local inspection only.", "DIAGNOSTIC FILES"),
        7 => ("08 / HARDWARE", "System facts, health checks and hardware inventory.", "SYSTEM INDEX"),
        8 => ("09 / JOURNAL", "Change history, conflicts, and exact restoration controls.", "TRUST / RECOVERY"),
        9 => ("10 / SETTINGS", "Application behavior, safety preferences and local controls.", "CONFIGURATION"),
        10 => ("11 / APPEARANCE", "Redline identity, seasonal editions, typography and motion preferences.", "VISUAL SYSTEM"),
        _ => ("00 / SETUP", "A short guide to your local gaming workspace.", "INITIALIZATION"),
    }
}

/// Draw the original application mascot resource without allocating or downloading imagery.
pub unsafe fn draw_mascot(dc: HDC, x: i32, y: i32, size: i32) {
    let module = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null());
    let icon = LoadIconW(module, 102 as *const u16);
    if icon != 0 {
        DrawIconEx(dc, d(rx(x)), d(y), icon, d(size), d(size), 0, 0, 3);
    } else {
        crescent(dc, x + size / 2, y + size / 2, size / 3, HAT, BG);
    }
}

unsafe fn draw_halftone(dc: HDC, x: i32, y: i32, cols: i32, rows: i32, step: i32, color: u32) {
    for row in 0..rows {
        for column in 0..cols {
            let px = x + column * step;
            let py = y + row * step;
            fillr(dc, px, py, 2, 2, color);
        }
    }
}

/// The two prototype drawers are rendered inside the native client area.
/// Every action uses the existing native dispatch path.
unsafe fn draw_drawer(dc: HDC) {
    let s = st();
    if s.drawer == 0 { return; }
    let l = s.layout;
    // Register the click-away target before registering drawer controls.
    hit(0, 0, l.client_w, l.client_h, Act::DrawerClose);
    fillr(dc, 0, 0, l.client_w, l.client_h, BG);

    let compact = l.client_w < 780;
    let w = if compact { (l.client_w - 20).max(260) } else { 380.min(l.client_w - 40) };
    let x = if s.drawer == 1 { 20 } else { l.client_w - w - 20 };
    let y = 12;
    let h = l.client_h - 24;
    slant_panel(dc, x, y, w, h, 22, Some(CARD), Some(BORDER_SUBTLE));
    accent_strip(dc, x + 18, y + 1, 64, 4, 8, HAT);

    button(dc, x + w - 62, y + 17, 42, 30, "X", K::Soft, Act::DrawerClose);
    if s.drawer == 1 {
        dt(dc, x + 22, y + 18, w - 92, 18, "BOOSTOPIA / SYSTEM INDEX", HAT, F_TINY, 4);
        dt(dc, x + 22, y + 44, w - 48, 32, "UTILITIES", WHITE, F_TITLE, 4);
        dt(dc, x + 22, y + 78, w - 48, 22, "LOCAL TOOLS / EXISTING NATIVE PAGES", MUTE, F_TINY, 4);

        let entries: [(usize, &str, &str); 7] = [
            (3, "MAINTENANCE", "Cleanup inventory and Auto-Clean"),
            (5, "STARTUP MANAGER", "Inspect real Windows startup entries"),
            (7, "HARDWARE OVERVIEW", "System facts and health checks"),
            (8, "JOURNAL & SAFETY", "Review changes and restoration"),
            (6, "CRASH CENTER", "Windows crash and dump evidence"),
            (9, "INTERFACE SETTINGS", "Application behavior and safety"),
            (10, "APPEARANCE & MASCOT", "Redline and seasonal editions"),
        ];
        let mut ey = y + 116;
        let eh = if l.client_h < 620 { 48 } else { 58 };
        for (page, title, detail) in entries {
            slant_panel(dc, x + 16, ey, w - 32, eh - 5, 10,
                Some(if s.page == page { SURFACE_RAISED } else { BG }),
                Some(if s.page == page { HAT } else { BORDER_SUBTLE }));
            dt(dc, x + 30, ey + 5, w - 82, 20, title,
                if s.page == page { WHITE } else { PLUM }, F_BOLD, 4);
            dt(dc, x + 30, ey + 26, w - 86, eh - 30, detail, MUTE, F_TINY, 4);
            dt(dc, x + w - 56, ey + 7, 24, 24, "›", HAT, F_TITLE, 5);
            hit(x + 16, ey, w - 32, eh - 5, Act::DrawerPage(page));
            ey += eh;
        }
        dt(dc, x + 22, y + h - 42, w - 44, 20,
            "ALL DESTINATIONS USE THE SAME NATIVE APP ENGINE", MUTE, F_TINY, 4);
    } else {
        dt(dc, x + 22, y + 18, w - 92, 18, "SESSION / RAPID CONTROLS", HAT, F_TINY, 4);
        dt(dc, x + 22, y + 44, w - 48, 32, "QUICK ACCESS", WHITE, F_TITLE, 4);
        dt(dc, x + 22, y + 80, w - 48, 18,
            if s.boosted { "SESSION STATUS / ACTIVE" } else { "SESSION STATUS / IDLE" },
            MUTE, F_TINY, 4);

        let card_y = y + 112;
        slant_panel(dc, x + 16, card_y, w - 32, 116, 16, Some(BG), Some(BORDER_SUBTLE));
        dt(dc, x + 30, card_y + 10, w - 60, 18,
            if s.boosted { "LIVE SESSION" } else { "NO GAME RUNNING" },
            if s.boosted { OK } else { HAT }, F_TINY, 4);
        dt(dc, x + 30, card_y + 34, w - 60, 28,
            if s.boosted { s.gname.as_str() } else { "Monitoring starts when a registered game launches." },
            WHITE, F_BOLD, 4);
        dt(dc, x + 30, card_y + 70, w - 60, 18,
            &format!("CPU {}  /  RAM {}", s.cpu_txt(), s.ram_txt()),
            MUTE, F_TINY, 4);
        dt(dc, x + 30, card_y + 92, w - 60, 16,
            if s.gamepad_connected { "XINPUT / CONTROLLER READY" } else { "LOCAL ONLY / NO UPLOAD" },
            MUTE, F_TINY, 4);

        let mut ay = card_y + 130;
        button(dc, x + 18, ay, w - 36, 38,
            if s.boosted { "RESTORE NORMAL" } else { "BOOST NOW" },
            K::Fill, if s.boosted { Act::Restore } else { Act::Boost });
        ay += 46;
        button(dc, x + 18, ay, w - 36, 34, "MARK LAG", K::Soft, Act::MarkLag);
        ay += 42;
        let half = (w - 42) / 2;
        button(dc, x + 18, ay, half, 34, "BENCHMARKS", K::Soft, Act::DrawerPage(2));
        button(dc, x + 24 + half, ay, half, 34, "VIEW JOURNAL", K::Soft, Act::DrawerPage(8));
        ay += 42;
        button(dc, x + 18, ay, w - 36, 34, "OPEN UTILITIES", K::Soft, Act::Utilities);
        if s.boosted && opt(O_CLOSEB) {
            ay += 40;
            button(dc, x + 18, ay, w - 36, 32, "CLOSE BROWSERS POLITELY", K::Soft, Act::CloseBrowsers);
        }
        dt(dc, x + 22, y + h - 42, w - 44, 20,
            "ACTIONS USE JOURNAL-AWARE NATIVE HANDLERS", MUTE, F_TINY, 4);
    }
}

pub unsafe fn draw_all(dc: HDC) {
    refresh_theme();
    let s = st();
    let l = s.layout;
    s.content_transform = false;
    s.clip = None;
    fillr(dc, 0, 0, l.client_w, l.client_h, BG);

    // Low-cost halftone and angled plates: the graphic identity remains visible without
    // a continuously running particle layer or expensive per-frame compositing.
    draw_halftone(dc, (l.client_w - 210).max(0), 100, 9, 5, 18, BORDER_SUBTLE);
    poly(dc, &[
        (l.client_w - 160, 88), (l.client_w - 80, 88),
        (l.client_w - 160, 202), (l.client_w - 240, 202),
    ], Some(SURFACE_ALT), None);
    fillr(dc, 0, 0, l.client_w, 3, HAT);

    // Redline's compact, single-row application header.
    fillr(dc, 0, 0, l.client_w, HEADER_H, CARD);
    fillr(dc, 0, HEADER_H - 1, l.client_w, 1, BORDER_SUBTLE);
    crescent(dc, 44, 38, 20, HAT, CARD);
    let narrow = l.client_w < 960;
    if l.client_w >= 620 {
        dt(dc, 80, 18, if narrow { 122 } else { 145 }, 25, "BOOSTOPIA", WHITE, F_TITLE, 4);
        if !narrow {
            dt(dc, 82, 45, 138, 16, "LUNAR PERFORMANCE", MUTE, F_TINY, 4);
        }
    } else {
        dt(dc, 82, 25, 45, 23, "B", WHITE, F_TITLE, 4);
    }
    fillr(dc, if l.client_w < 780 { 140 } else { 236 }, 18, 2, 42, HAT);

    let utility_w = if l.client_w < 780 { 32 } else if narrow { 66 } else { 84 };
    let quick_w = if l.client_w < 780 { 32 } else if narrow { 68 } else { 96 };
    let right_pad = if l.client_w < 780 { 10 } else { 22 };
    let utility_x = l.client_w - right_pad - quick_w - 8 - utility_w;
    let quick_x = l.client_w - right_pad - quick_w;
    if l.client_w >= 1160 {
        dt(dc, utility_x - 132, 29, 118, 18, "LOCAL / PRIVATE", MUTE, F_TINY, 2 | 4);
    }
    button(dc, utility_x, 23, utility_w, 32,
        if l.client_w < 780 { "≡" } else if narrow { "TOOLS" } else { "UTILITIES" },
        K::Soft, Act::Utilities);
    button(dc, quick_x, 23, quick_w, 32,
        if l.client_w < 780 { "···" } else if narrow { "QUICK" } else { "QUICK ACCESS" },
        K::Soft, Act::QuickAccess);

    let tabs = [
        ("OVERVIEW", "OV", 0usize),
        ("PROFILES", "PR", 1),
        ("TWEAKS", "TW", 4),
        ("BENCHMARKS", "BM", 2),
        ("SETTINGS", "ST", 9),
    ];
    let nav_left = if l.client_w < 780 { 148 } else { 252 };
    let nav_right = utility_x - 10;
    let nav_space = (nav_right - nav_left).max(5 * 26);
    let tab_gap = if l.client_w < 780 { 2 } else { 4 };
    let tab_w = ((nav_space - tab_gap * 4) / 5).max(24).min(if narrow { 104 } else { 152 });
    for (i, (label, short, page)) in tabs.iter().enumerate() {
        let x = nav_left + i as i32 * (tab_w + tab_gap);
        let active = !s.welcome && s.page == *page;
        let text = if l.client_w < 780 { *short } else if narrow {
            match *page { 0 => "HOME", 1 => "GAMES", 2 => "BENCH", 4 => "TWEAKS", _ => "SET" }
        } else { *label };
        button(dc, x, 23, tab_w, 32, text,
            if active { K::Fill } else { K::Soft }, Act::Tab(*page));
    }

    // Full page masthead follows the HTML design. It is present on every destination.
    let pg = if s.welcome { P_WELCOME } else { s.page };
    let (index, description, group) = page_copy(pg);
    let page_title = match pg {
        0 => "OVERVIEW", 1 => "PROFILES", 2 => "BENCHMARKS",
        3 => "MAINTENANCE", 4 => "TWEAKS", 5 => "STARTUP MANAGER",
        6 => "CRASH CENTER", 7 => "HARDWARE", 8 => "JOURNAL & SAFETY",
        9 => "SETTINGS", 10 => "APPEARANCE", _ => "WELCOME, OPERATOR",
    };
    let head_x = l.content_x + 10;
    dt(dc, head_x, 94, 78, 16, "REDLINE /", HAT, F_TINY, 4);
    dt(dc, head_x + 82, 94, 150, 16, index, HAT, F_NUM, 4);
    dt(dc, head_x - 1, 112, (l.content_w - 300).max(260), 43,
        page_title, WHITE, F_TITLE, 4);
    dt(dc, head_x, 161, (l.content_w - 320).max(180), 25, description, MUTE, F_SMALL, 4);
    dt(dc, l.client_w - 286, 116, 250, 18, group, HAT, F_TINY, 2 | 4);
    dt(dc, l.client_w - 286, 140, 250, 18, "LOCAL SYSTEM / NATIVE RENDERER", MUTE, F_TINY, 2 | 4);
    fillr(dc, l.content_x + 10, 198, (l.content_w - 20).max(1), 1, BORDER_SUBTLE);
    accent_strip(dc, l.content_x + 10, 197, 64, 3, 8, HAT);

    // Render the existing native destination components with their original state and actions.
    let saved = SaveDC(dc);
    if saved == 0 { return; }
    IntersectClipRect(dc, d(l.content_x), d(l.content_y),
        d(l.content_x + l.content_w), d(l.content_bottom));
    s.clip = Some((l.content_y, l.content_bottom));
    s.content_transform = true;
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

    // A larger, layered Phantom cut crosses the workspace during navigation; actual page layout
    // and page selection are no longer represented by the animation alone.
    if s.nav_transition_started != 0 && !s.reduced_motion {
        let elapsed = windows_sys::Win32::System::SystemInformation::GetTickCount64()
            .saturating_sub(s.nav_transition_started);
        let duration = boostopia::core::presentation::transition_ms(s.motion_style, false);
        if duration > 0 && elapsed < duration {
            let p = elapsed as f32 / duration as f32;
            let span = l.content_w + 310;
            let offset = (span as f32 * p) as i32;
            let x = l.content_x + l.content_w + 150 - offset;
            let top = l.content_y + 4;
            let bottom = l.content_bottom - 4;
            poly(dc, &[(x - 72, top), (x + 150, top), (x + 82, bottom), (x - 140, bottom)], Some(HAIR_D), None);
            poly(dc, &[(x + 112, top), (x + 132, top), (x + 64, bottom), (x + 44, bottom)], Some(HAT_T), None);
            poly(dc, &[(x - 18, top), (x - 2, top), (x - 70, bottom), (x - 86, bottom)], Some(HAT), None);
        }
    }

    // Scroll indicator remains tied to the same clipping rectangle as page hit-testing.
    let view = (l.content_bottom - l.content_y).max(1);
    if s.content_h > view {
        let thumb = (view * view / s.content_h).max(24);
        let max_scroll = s.content_h - view;
        let bar_x = (l.content_x + l.content_w + 4).min(l.client_w - 6);
        fillr(dc, bar_x, l.content_y, 3, view, BORDER_SUBTLE);
        fillr(dc, bar_x, l.content_y + s.scroll[pg] * (view - thumb) / max_scroll.max(1), 3, thumb, HAT);
    }

    // Fixed bottom dock retains live session state and prototype A/B/X/Y semantics.
    fillr(dc, 0, l.footer_y, l.client_w, l.client_h - l.footer_y, CARD);
    fillr(dc, 0, l.footer_y, l.client_w, 1, BORDER_SUBTLE);
    accent_strip(dc, 18, l.footer_y, 54, 3, 8, HAT);
    let dock_y = l.footer_y + 5;
    let dock_h = (l.client_h - l.footer_y - 10).max(40);
    let (x_label, x_action) = page_x_action(s.page, s.boosted, s.welcome);
    let (y_label, y_action) = page_y_action(s.page);
    let status_w = if l.client_w < 780 { 84 } else if l.client_w < 900 { 126 } else { 180 };
    slant_panel(dc, 16, dock_y + 4, status_w, dock_h - 8, 8, Some(SURFACE_ALT), Some(BORDER_SUBTLE));
    rrect(dc, 27, dock_y + 12, 8, 8, 4, Some(if s.boosted { OK } else { HAT }), None);
    dt(dc, 42, dock_y + 2, status_w - 48, 17,
        if s.boosted { "LIVE SESSION" } else { "READY / IDLE" }, PLUM, F_SMALL, 4);
    dt(dc, 42, dock_y + 18, status_w - 48, 14,
        if s.gamepad_connected { "CONTROLLER" } else { "LOCAL ONLY" }, MUTE, F_TINY, 4);

    let action_w = if l.client_w < 780 { 92 } else if l.client_w < 900 { 120 } else { 154 };
    let action_x = l.client_w - action_w - 16;
    let hint_area_x = 16 + status_w + 16;
    let hint_area_w = (action_x - hint_area_x - 8).max(16);
    let hint_step = (hint_area_w / 4).clamp(34, 106);
    let hint_group_x = hint_area_x + (hint_area_w - hint_step * 4).max(0) / 2;
    let hints = [
        ("A", "SELECT", Act::ActivateFocused),
        ("B", "BACK", Act::Back),
        ("X", x_label, x_action),
        ("Y", y_label, y_action),
    ];
    for (i, (key, label, action)) in hints.iter().enumerate() {
        let x = hint_group_x + i as i32 * hint_step;
        rrect(dc, x, dock_y + (dock_h - 20) / 2, 20, 20, 10,
            Some(if *key == "X" { HAT } else { SURFACE_RAISED }), None);
        dt(dc, x, dock_y + (dock_h - 20) / 2, 20, 20, key, WHITE, F_TINY, 5);
        dt(dc, x + 23, dock_y, (hint_step - 24).max(1), dock_h, label, MUTE, F_TINY, 4);
        if *key != "A" { hit(x, dock_y, (hint_step - 3).max(18), dock_h, *action); }
    }
    button(dc, action_x, dock_y + (dock_h - 32) / 2, action_w, 32,
        x_label, if s.boosted && s.page == 0 { K::Hat } else { K::Fill }, x_action);

    // Focus remains visible on mouse, keyboard and controller targets.
    if let Some((fx, fy)) = s.focus_point {
        if let Some(index) = s.hits.iter().rposition(|h|
            fx >= h.0 && fx < h.0 + h.2 && fy >= h.1 && fy < h.1 + h.3) {
            s.hot = index as i32;
            let h = s.hits[index];
            rrect(dc, h.0, h.1, h.2, h.3, 4, None, Some(BORDER_FOCUS));
        } else { s.hot = -1; }
    }

    // Drawer is painted last and its actions therefore sit above the page and dock hit targets.
    draw_drawer(dc);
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

/// (Re)creates fonts + mascot icon for the current DPI and size preset; destroys the old ones.
pub unsafe fn refresh_layout(hw: HWND) {
    let s = st();
    let mut rc: RECT = mem::zeroed();
    GetClientRect(hw, &mut rc);
    let scale = s.dpi.max(1);
    let w = (rc.right.max(1) * 96 / scale).max(1);
    let h = (rc.bottom.max(1) * 96 / scale).max(1);
    s.layout = boostopia::core::shell::Layout::new(w, h, s.nav_compact_user);
    let nav_max = boostopia::core::shell::nav_scroll_max(s.layout, 0);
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
    let (body_face, heading_face, display_face) = match s.font_style {
        1 => ("Bahnschrift", "Bahnschrift SemiBold", "Bahnschrift SemiCondensed"),
        2 => ("Consolas", "Consolas", "Consolas"),
        3 => ("Georgia", "Georgia", "Georgia"),
        _ => ("Segoe UI", "Segoe UI Semibold", "Bahnschrift SemiCondensed"),
    };
    s.fonts = [
        font(metrics.font_body, 400, body_face),
        font(metrics.font_small, 400, body_face),
        font(metrics.font_body, 600, heading_face),
        font(metrics.font_heading, 650, heading_face),
        font(metrics.font_display, 650, display_face),
        font(17, 600, heading_face),
        font(metrics.font_tiny, 400, body_face),
    ];
    if s.brand_icon != 0 {
        DestroyIcon(s.brand_icon);
    }
    s.brand_icon = LoadImageW(
        windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null()),
        101 as *const u16,
        1,
        d(48),
        d(48),
        0,
    );
    if s.icon != 0 {
        DestroyIcon(s.icon);
    }
    s.icon = LoadImageW(
        windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null()),
        102 as *const u16,
        1,
        d(160),
        d(160),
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
        (36, col(PLUM, true)),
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
