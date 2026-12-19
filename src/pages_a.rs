//! Home, Games, Black Box pages. Each returns the y where its content ends.
use crate::app::*;
use crate::ui::*;
use boostopia::core::diag;
use boostopia::core::gamegrid::{self, Launcher};
use boostopia::core::metric::MetricId;
use boostopia::core::reasons;
use boostopia::core::parse::redact;
use boostopia::core::profiles::Game;
use windows_sys::Win32::Graphics::Gdi::HDC;

pub unsafe fn home(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let now = windows_sys::Win32::System::SystemInformation::GetTickCount64();
    let mut y = y0;
    let status = if s.boosted {
        "LIVE SESSION"
    } else {
        "READY TO PLAY"
    };
    card(dc, CX, y, CW, 132);
    dt(
        dc,
        CX + 16,
        y + 8,
        CW - 360,
        18,
        status,
        if s.boosted { OK } else { MUTE },
        F_TINY,
        4,
    );
    let identity = if s.boosted {
        s.gname.clone()
    } else if s.games.is_empty() {
        "No game configured".into()
    } else {
        "No game running".into()
    };
    dt(dc, CX + 16, y + 28, CW - 360, 30, &identity, PLUM, F_TITLE, 4);
    let detail = if s.boosted {
        format!(
            "Monitoring for {} · {} samples in rolling buffer",
            (now.saturating_sub(s.started_ms)) / 60000,
            s.ring.len()
        )
    } else if s.games.is_empty() {
        "Add a game to enable detection and session monitoring.".into()
    } else {
        format!(
            "{} game{} in your library · monitoring starts automatically",
            s.games.len(),
            if s.games.len() == 1 { "" } else { "s" }
        )
    };
    dt(dc, CX + 16, y + 65, CW - 360, 26, &detail, MUTE, F_SMALL, 4);

    // The moon and large Reisen illustration are the Overview's single character moment.
    let art_x = CX + CW - 178;
    poly(dc, &[(art_x + 18, y + 1), (CX + CW - 2, y + 1),
        (CX + CW - 2, y + 132), (art_x - 18, y + 132)], Some(HAIR_T), None);
    // Keep the crescent in its own left-side pocket so it remains visible at windowed widths.
    crescent(dc, CX + CW - 158, y + 64, 22, MOON, HAIR_T);
    if cfg(3) == 1 {
        draw_mascot(dc, CX + CW - 116, y + 12, 108);
    }
    accent_strip(dc, art_x + 3, y + 122, 138, 4, 12, HAIR_D);
    if s.boosted {
        button(
            dc,
            CX + CW - 316,
            y + 43,
            128,
            34,
            "Restore",
            K::Hat,
            Act::Restore,
        );
    } else {
        button(
            dc,
            CX + CW - 316,
            y + 43,
            128,
            34,
            if s.games.is_empty() { "Add a game" } else { "Game Library" },
            K::Fill,
            Act::Tab(1),
        );
    }
    y += 144;

    let mem_ready = s.avail_mb.is_some() && s.ram_total > 0.0;
    let cpu_ready = s.cpu.is_some();
    let commit = s
        .commit
        .map(|(used, limit)| format!("{:.1}%", used * 100.0 / limit.max(0.1)));
    let metrics = [
        (
            "Memory",
            if mem_ready {
                format!("{:.0}%", s.ram_pct)
            } else {
                "Unavailable".into()
            },
            if mem_ready {
                format!("{:.1} GB available", s.avail_mb.unwrap_or_default() as f64 / 1024.0)
            } else {
                "Windows memory source unavailable".into()
            },
        ),
        (
            "Processor",
            if cpu_ready {
                format!("{:.0}%", s.cpu.unwrap_or_default())
            } else {
                "Unavailable".into()
            },
            if cpu_ready {
                format!("{} logical threads", s.ncpu)
            } else {
                "System CPU source unavailable".into()
            },
        ),
        (
            "Commit",
            commit.unwrap_or_else(|| "Unavailable".into()),
            if s.commit.is_some() {
                "system commit / limit".into()
            } else {
                "commit source unavailable".into()
            },
        ),
    ];
    // Real percentages only; None leaves an empty meter for unavailable sources.
    let pcts: [Option<f64>; 3] = [
        if mem_ready { Some(s.ram_pct as f64) } else { None },
        s.cpu.map(|c| c as f64),
        s.commit.map(|(used, limit)| (used * 100.0 / limit.max(0.1)) as f64),
    ];
    for (i, (label, value, sub)) in metrics.iter().enumerate() {
        let x = CX + i as i32 * 244;
        layered_frame(dc, x, y, 228, 104, 10, pcts[i].is_some());
        accent_strip(dc, x + 14, y + 12, 4, 12, 4, HAIR_D);
        dt(dc, x + 28, y + 8, 186, 18, &label.to_uppercase(), MUTE, F_SMALL, 4);
        hud_meter(dc, x + 14, y + 62, 200, pcts[i]);
        dt(
            dc,
            x + 14,
            y + 26,
            200,
            30,
            value,
            if value == "Unavailable" { MUTE } else { PLUM },
            F_NUM,
            4,
        );
        dt(dc, x + 14, y + 76, 200, 16, sub, MUTE, F_TINY, 4);
    }
    y += 116;

    y = section(dc, y, "Monitoring sources");
    let sources = [
        (
            "System memory",
            if mem_ready {
                "Available"
            } else {
                "Unavailable"
            },
            mem_ready,
        ),
        (
            "Commit telemetry",
            if s.commit.is_some() {
                "Available"
            } else {
                "Unavailable"
            },
            s.commit.is_some(),
        ),
        (
            "Black Box / PDH",
            if s.boosted && s.pdh.is_some() {
                "Recording"
            } else if s.boosted {
                "Unavailable"
            } else {
                "Armed · starts with game"
            },
            s.boosted && s.pdh.is_some(),
        ),
    ];
    for (i, (label, value, good)) in sources.iter().enumerate() {
        let x = CX + i as i32 * 244;
        card(dc, x, y, 228, 54);
        let tone = if *good { OK } else { AMBER };
        accent_strip(dc, x + 2, y + 8, 3, 38, 0, tone);
        poly(dc, &[(x + 19, y + 18), (x + 25, y + 24), (x + 19, y + 30), (x + 13, y + 24)], Some(tone), None);
        dt(dc, x + 32, y + 7, 180, 18, label, PLUM, F_SMALL, 4);
        dt(dc, x + 32, y + 28, 180, 16, value, MUTE, F_TINY, 4);
    }
    y += 68;

    let left = CX;
    let right = CX + 374;
    card(dc, left, y, 350, 122);
    dt(
        dc,
        left + 14,
        y + 8,
        320,
        20,
        "Recent findings",
        PLUM,
        F_BOLD,
        4,
    );
    if let Some((findings, _)) = &s.incident {
        for (i, finding) in findings.iter().take(2).enumerate() {
            dt(
                dc,
                left + 14,
                y + 36 + i as i32 * 30,
                320,
                22,
                finding.title,
                if i == 0 { AMBER } else { MUTE },
                F_SMALL,
                4,
            );
        }
    } else {
        dt(
            dc,
            left + 14,
            y + 40,
            320,
            22,
            "No marked lag finding yet.",
            MUTE,
            F_SMALL,
            4,
        );
        dt(
            dc,
            left + 14,
            y + 68,
            320,
            18,
            "Mark a moment in Black Box to analyse it.",
            MUTE,
            F_TINY,
            4,
        );
    }
    card(dc, right, y, 342, 122);
    dt(
        dc,
        right + 14,
        y + 8,
        310,
        20,
        "Next useful action",
        PLUM,
        F_BOLD,
        4,
    );
    if s.boosted {
        dt(
            dc,
            right + 14,
            y + 36,
            300,
            20,
            "Mark lag when the stutter happens.",
            MUTE,
            F_SMALL,
            4,
        );
        button(
            dc,
            right + 14,
            y + 72,
            150,
            30,
            "Open Black Box",
            K::Soft,
            Act::Tab(2),
        );
    } else if s.games.is_empty() {
        dt(
            dc,
            right + 14,
            y + 36,
            300,
            20,
            "Add your first game to begin.",
            MUTE,
            F_SMALL,
            4,
        );
        button(
            dc,
            right + 14,
            y + 72,
            150,
            30,
            "Open Game Library",
            K::Fill,
            Act::Tab(1),
        );
    } else {
        dt(
            dc,
            right + 14,
            y + 36,
            300,
            20,
            "Start a listed game to monitor it.",
            MUTE,
            F_SMALL,
            4,
        );
        button(
            dc,
            right + 14,
            y + 72,
            150,
            30,
            "Boost now",
            K::Fill,
            Act::Boost,
        );
    }
    y += 136;

    card(dc, CX, y, CW, 62);
    dt(dc, CX + 14, y + 8, 150, 20, "Last session", PLUM, F_BOLD, 4);
    dt(
        dc,
        CX + 150,
        y + 8,
        CW - 166,
        42,
        if s.last_session.is_empty() {
            "No completed session recorded yet."
        } else {
            &s.last_session
        },
        MUTE,
        F_SMALL,
        4,
    );
    y + 76
}

// ---- Game Library: tile grid ------------------------------------------------------------
// Geometry and selection rules live in `core::gamegrid` (pure, unit-tested). The toolbar, empty state and
// grid are drawn in true design pixels (`content_transform` off) so cards keep their size instead of being
// stretched with the window; the heuristic banner, the selected game's controls and the Zomboid card keep
// the original page mapping. Hit rectangles are registered from the same rectangles that are drawn.

/// Name + path block at the top of the selected game's panel.
/// Height of the selected game's panel: header, five toggles, optional "Open folder" row.
fn library_art_path(game: &Game, id: u64) -> Option<String> {
    let custom = format!("{}\\artwork\\{:016x}.bmp", crate::win::data_dir(), id);
    if std::fs::metadata(&custom).map(|m| m.is_file() && m.len() > 0).unwrap_or(false) {
        return Some(custom);
    }

    if let Some(cached) = st().steam_artwork_paths.get(&id) {
        if let Some(path) = cached {
            if std::fs::metadata(path).map(|m| m.is_file() && m.len() > 0).unwrap_or(false) {
                return Some(path.clone());
            }
            st().steam_artwork_paths.remove(&id);
        } else {
            return None;
        }
    }

    let resolved = boostopia::core::steamart::steam_appid(&game.source).and_then(|appid| {
        let roots = crate::win::steam_library_roots();
        boostopia::core::steamart::resolve(&roots, appid)
            .map(|(path, _variant)| path.to_string_lossy().into_owned())
    });
    st().steam_artwork_paths.insert(id, resolved.clone());
    resolved
}

fn c3(c: [u8; 3]) -> u32 {
    rgb(c[0] as u32, c[1] as u32, c[2] as u32)
}

fn launcher_rgb(source: &str) -> u32 {
    let l = Launcher::from_source(source);
    let c = l.rgb();
    rgb(c[0] as u32, c[1] as u32, c[2] as u32)
}

unsafe fn library_anim_progress() -> f32 {
    let s = st();
    if s.reduced_motion || s.library_anim_started == 0 {
        return 1.0;
    }
    let now = windows_sys::Win32::System::SystemInformation::GetTickCount64();
    let t = (now.saturating_sub(s.library_anim_started) as f32 / 240.0).clamp(0.0, 1.0);
    // Smoothstep gives a crisp, eased settle without overshoot.
    t * t * (3.0 - 2.0 * t)
}

unsafe fn library_tile(dc: HDC, g: &Game, index: usize, x: i32, y: i32, w: i32, h: i32, selected: bool) {
    // A tiny focus-scale transition makes carousel selection feel like a console UI, without jitter.
    let grow = if selected { (library_anim_progress() * 5.0).round() as i32 } else { 0 };
    let x = x - grow / 2;
    let y = y - grow / 2;
    let w = w + grow;
    let h = h + grow;
    let hovered = hot(x, y, w, h);
    rrect(dc, x, y, w, h, 9,
        Some(if selected { HAIR_T } else { CARD }),
        Some(if selected { HAIR_D } else if hovered { BORDER_FOCUS } else { BORDER_SUBTLE }));

    let inset = 8;
    let cover_x = x + inset;
    let cover_y = y + inset;
    let cover_w = w - inset * 2;
    let cover_h = h - 66;
    let id = gamegrid::id_of(g);
    let art_path = library_art_path(g, id);
    if !art_path.as_deref().map(|path| draw_bitmap(dc, id, path, cover_x, cover_y, cover_w, cover_h)).unwrap_or(false) {
        let art = gamegrid::tile_art(&g.path);
        rrect(dc, cover_x, cover_y, cover_w, cover_h, 7, Some(c3(art.base)), None);
        // Fallback art is intentionally understated; users can replace it with a local BMP cover.
        dt(
            dc,
            cover_x + 4,
            cover_y + 12,
            cover_w - 8,
            cover_h - 32,
            &gamegrid::monogram(&g.display()),
            c3(art.ink),
            F_NUM,
            5,
        );
        rrect(
            dc,
            cover_x + cover_w / 2 - 22,
            cover_y + cover_h - 15,
            44,
            3,
            2,
            Some(c3(art.accent)),
            None,
        );
    }

    rrect(dc, cover_x - 1, cover_y - 1, cover_w + 2, cover_h + 2, 5, None, Some(BORDER_SUBTLE));
    // Keep the close/remove affordance separate from the card's selection target.
    let remove_x = cover_x + cover_w - 29;
    let remove_y = cover_y + 5;
    let remove_hovered = hot(remove_x, remove_y, 22, 22);
    rrect(dc, remove_x, remove_y, 22, 22, 6, Some(BG), Some(if remove_hovered { HAIR_D } else { BORDER_SUBTLE }));
    dt(dc, remove_x, remove_y, 22, 22, "×", WHITE, F_MID, 5);
    let title_y = cover_y + cover_h + 7;
    dt(dc, x + 10, title_y, w - 20, 22, &g.display(), PLUM, F_BOLD, 4);

    let source = Launcher::from_source(&g.source);
    let source_label = source.label();
    let mut bx = x + 10;
    let badge_width = (source_label.chars().count() as i32 * 6 + 14).min(w - 30);
    rrect(dc, bx, title_y + 27, badge_width, 18, 6, Some(launcher_rgb(&g.source)), None);
    dt(dc, bx, title_y + 27, badge_width, 18, source_label, WHITE, F_TINY, 5);
    bx += badge_width + 6;

    if !g.auto && bx + 52 < x + w - 8 {
        badge(dc, bx, title_y + 27, "Auto off", AMBER);
    }
    hit(x, y, w, h, Act::SelGame(id));
    hit(remove_x, remove_y, 22, 22, Act::RemoveGame(index));
    // Register selection first, then the close button wins its overlapping hit region.
    let _ = selected;
}

unsafe fn draw_library_global_panel(dc: HDC, x: i32, y: i32, w: i32, s: &St) -> i32 {
    let columns = if w >= 900 { 3 } else { 2 };
    let gap = 10;
    let inner = w - 24;
    let cell_w = ((inner - gap * (columns - 1)) / columns).max(1);
    let row_h = 58;
    let options: [(usize, &str, &str); 6] = [
        (O_POWER, "High-performance plan", "Restored after play"),
        (O_PRIO, "Above Normal priority", "Never High or Realtime"),
        (O_BG, "Lower background priority", "Browser and launcher apps"),
        (O_SEARCH, "Pause Windows Search", "Needs Privileged mode"),
        (O_CLOSEB, "Offer to close browsers", "Asks first; never automatic"),
        (O_HEUR, "Suggest fullscreen apps", "Asks before adding"),
    ];
    let rows = options.len().div_ceil(columns);
    let header_h = 112;
    let options_y = y + header_h;
    let h = header_h + rows as i32 * (row_h + 8) + 48;

    rrect(dc, x, y, w, h, 12, Some(CARD), Some(BORDER_SUBTLE));
    fillr(dc, x + 16, y + 12, 4, 22, HAIR_D);
    dt(dc, x + 28, y + 8, w - 44, 24, "GLOBAL GAME BEHAVIOR", PLUM, F_MID, 4);
    dt(dc, x + 28, y + 32, w - 44, 18,
        "Reversible settings applied only while a listed game is running.", MUTE, F_SMALL, 4);

    let auto_x = x + 14;
    let auto_y = y + 58;
    let auto_w = if w >= 700 { 200 } else { 162 };
    rrect(dc, auto_x, auto_y, auto_w, 42, 8, Some(HAIR_T), Some(BORDER_SUBTLE));
    dt(dc, auto_x + 10, auto_y, auto_w - 50, 20, "AUTO-BOOST", PLUM, F_TINY, 4);
    dt(dc, auto_x + 10, auto_y + 18, auto_w - 50, 18,
        if s.auto { "On for listed games" } else { "Manual boosts only" }, MUTE, F_TINY, 4);
    toggle(dc, auto_x + auto_w - 38, auto_y + 10, s.auto);
    hit(auto_x, auto_y, auto_w, 42, Act::Auto);

    let detect_x = auto_x + auto_w + 18;
    dt(dc, detect_x, auto_y - 2, 105, 16, "DETECT WHEN", MUTE, F_TINY, 4);
    let chips_w = (x + w - 14 - detect_x).max(120);
    chips(dc, detect_x, auto_y + 16, chips_w, &["Running", "In front"],
        opt(O_FOCUS) as usize, |i| Act::Focus(i == 1));

    for (i, (opt_id, label, desc)) in options.iter().enumerate() {
        let col = i % columns;
        let row = i / columns;
        let cx = x + 12 + col as i32 * (cell_w + gap);
        let cy = options_y + row as i32 * (row_h + 8);
        rrect(dc, cx, cy, cell_w, row_h, 8, Some(SURFACE_ALT), Some(BORDER_SUBTLE));
        toggle(dc, cx + 10, cy + 16, opt(*opt_id));
        dt(dc, cx + 48, cy + 5, cell_w - 58, 22, label, PLUM, F_SMALL, 4);
        dt(dc, cx + 48, cy + 29, cell_w - 58, 18, desc, MUTE, F_TINY, 4);
        hit(cx, cy, cell_w, row_h, Act::Opt(*opt_id));
    }
    button(dc, x + w - 156, y + h - 40, 140, 30, "Advanced tweaks", K::Soft, Act::Tab(4));
    h
}

unsafe fn draw_selected_game_panel(dc: HDC, x: i32, y: i32, w: i32, g: &Game, index: usize, user: &str) -> i32 {
    let columns = if w >= 620 { 2 } else { 1 };
    let gap = 8;
    let options: [(&str, u8); 5] = [
        ("Auto-boost this game", 0),
        ("High-performance plan", 1),
        ("Above Normal priority", 2),
        ("Lower background priority", 3),
        ("Save crash dumps", 4),
    ];
    let cell_w = ((w - 32 - gap * (columns - 1)) / columns).max(1);
    let rows = options.len().div_ceil(columns);
    let row_h = 34;
    let h = 64 + rows as i32 * (row_h + 6) + 16;
    rrect(dc, x, y, w, h, 12, Some(CARD), Some(BORDER_SUBTLE));
    fillr(dc, x + 14, y + 12, 4, 22, HAIR_D);
    dt(dc, x + 26, y + 8, w - 42, 22, "GAME PROFILE", PLUM, F_MID, 4);
    dt(dc, x + 26, y + 31, w - 42, 18,
        &if g.name_only() { format!("{} · legacy profile", g.path) } else { redact(&g.path, user) },
        MUTE, F_TINY, 4);
    for (i, (label, flag)) in options.iter().enumerate() {
        let col = i % columns;
        let row = i / columns;
        let cx = x + 16 + col as i32 * (cell_w + gap);
        let cy = y + 58 + row as i32 * (row_h + 6);
        let on = match *flag {
            0 => g.auto,
            1 => g.high_perf,
            2 => g.above_normal,
            3 => g.lower_bg,
            _ => g.dumps,
        };
        rrect(dc, cx, cy, cell_w, row_h, 7, Some(SURFACE_ALT), Some(BORDER_SUBTLE));
        toggle(dc, cx + 8, cy + 7, on);
        dt(dc, cx + 46, cy, cell_w - 54, row_h, label, PLUM, F_SMALL, 4);
        hit(cx, cy, cell_w, row_h, Act::GameFlag(index, *flag));
    }
    h
}

unsafe fn draw_project_zomboid_card(dc: HDC, x: i32, y: i32, w: i32, user: &str, s: &St) -> i32 {
    let h = 124;
    card(dc, x, y, w, h);
    dt(dc, x + 14, y + 8, w - 28, 24, "Project Zomboid · Maximum Java heap (-Xmx)", PLUM, F_BOLD, 4);
    if s.pz_path.is_empty() {
        dt(
            dc,
            x + 14,
            y + 36,
            w - 170,
            20,
            if s.pz_checked { "Not found in your Steam libraries." } else { "Not checked yet." },
            MUTE,
            F_SMALL,
            4,
        );
        button(dc, x + w - 138, y + 8, 122, 32, "Look again", K::Soft, Act::PzFind);
    } else {
        dt(
            dc,
            x + 14,
            y + 34,
            w - 400,
            20,
            &format!("Now: {} · {}", s.pz_cur.trim_start_matches("-Xmx"), redact(&s.pz_path, user)),
            MUTE,
            F_SMALL,
            4,
        );
        let maxg = boostopia::core::parse::pz_heap_max_gb(s.ram_total);
        if maxg < 3 {
            dt(dc, x + w - 300, y + 8, 286, 32, "Not enough RAM to raise it safely.", HAT, F_SMALL, 2 | 4);
        } else {
            stepper(dc, x + w - 396, y + 8, &format!("{} GB", s.pz_gb), Act::PzDown, Act::PzUp);
            button(dc, x + w - 252, y + 8, 74, 28, "Apply", K::Fill, Act::PzApply);
            button(dc, x + w - 170, y + 8, 80, 28, "Restore", K::Soft, Act::PzRestore);
        }
    }
    let note = if s.pz_note.is_empty() {
        format!(
            "Only the -Xmx token is edited (backup + journal). Safe ceiling here: {} GB. Raise it only for out-of-memory errors; test one size at a time.",
            boostopia::core::parse::pz_heap_max_gb(s.ram_total)
        )
    } else {
        s.pz_note.clone()
    };
    para(dc, x + 14, y + 62, w - 28, &note, MUTE, F_SMALL);
    h
}

pub unsafe fn games(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let gx = s.layout.content_x;
    let gw = s.layout.content_w.max(420);
    let (top, bottom) = s.clip.unwrap_or((i32::MIN, i32::MAX));
    let user = crate::win::user_name();
    s.content_transform = false;
    let mut y = y0;

    // Compact page toolbar. The collection itself is the visual focus.
    dt(dc, gx + 4, y, gw - 300, 26,
        &format!("{} GAME{} IN YOUR COLLECTION", s.games.len(),
            if s.games.len() == 1 { "" } else { "S" }), PLUM, F_MID, 4);
    let add_w = if gw < 620 { 86 } else { 104 };
    let scan_w = if gw < 620 { 80 } else { 96 };
    let pick_w = if gw < 620 { 96 } else { 112 };
    let add_x = gx + gw - add_w - 8;
    let scan_x = add_x - scan_w - 6;
    let pick_x = scan_x - pick_w - 6;
    button(dc, add_x, y - 2, add_w, 30, "ADD GAME", K::Fill, Act::AddGame);
    button(dc, scan_x, y - 2, scan_w, 30, "SCAN", K::Soft, Act::ScanGames);
    if gw >= 520 {
        button(dc, pick_x, y - 2, pick_w, 30, "PICK RUNNING", K::Soft, Act::PickRunning);
    }
    y += 42;

    s.sel_game = gamegrid::prune(s.sel_game.take(), &s.games);
    if s.sel_game.is_none() && !s.games.is_empty() {
        s.sel_game = Some(gamegrid::key(&s.games[0]));
    }
    let selected_index = s.sel_game.as_deref().and_then(|k| gamegrid::find_by_key(&s.games, k));

    // Featured game stage: large art, strong typography, and real actions, like a console home screen.
    let hero_h = if gw < 620 { 244 } else if gw < 900 { 270 } else { 296 };
    rrect(dc, gx, y, gw, hero_h, 14, Some(SURFACE_ALT), Some(BORDER_SUBTLE));
    fillr(dc, gx + 12, y + 16, 4, 28, HAIR_D);

    if let Some(index) = selected_index {
        let game = &s.games[index];
        let id = gamegrid::id_of(game);
        let source = Launcher::from_source(&game.source);
        let source_label = source.label();
        let art_w = if gw < 620 { 158 } else if gw < 900 { 198 } else { 238 };
        let art_h = hero_h - 28;
        let progress = library_anim_progress();
        let scale = 0.94 + 0.06 * progress;
        let draw_w = (art_w as f32 * scale).round() as i32;
        let draw_h = (art_h as f32 * scale).round() as i32;
        let art_x = gx + gw - art_w - 16 + (art_w - draw_w) / 2;
        let art_y = y + 14 + (art_h - draw_h) / 2;
        let text_w = (gw - art_w - 64).max(120);

        // A diagonal plate creates the same slanted split as the selected wireframe.
        poly(dc, &[(gx + gw - art_w - 35, y + 1), (gx + gw - 2, y + 1),
            (gx + gw - 2, y + hero_h - 1), (gx + gw - art_w - 54, y + hero_h - 1)],
            Some(HAIR_T), None);

        dt(dc, gx + 28, y + 20, text_w - 16, 18, "NOW SELECTED", MUTE, F_TINY, 4);
        dt(dc, gx + 28, y + 48, text_w - 16, 38, &game.display(), PLUM, F_TITLE, 4);
        let mut badge_x = gx + 28;
        let badge_y = y + 92;
        badge_x += badge(dc, badge_x, badge_y, source_label, launcher_rgb(&game.source));
        if game.name_only() {
            badge(dc, badge_x, badge_y, "LEGACY PROFILE", AMBER);
        } else {
            badge(dc, badge_x, badge_y, "READY TO LAUNCH", OK);
        }
        let path_line = if game.name_only() {
            "Re-add this profile with its executable to enable launching.".to_string()
        } else {
            redact(&game.path, &user)
        };
        dt(dc, gx + 28, y + 120, text_w - 18, 32, &path_line, MUTE, F_SMALL, 4);

        let btn_y = y + hero_h - 48;
        let gap = 7;
        let btn_w = (((text_w - 28 - gap * 2) / 3).max(72)).min(132);
        if !game.name_only() {
            button(dc, gx + 28, btn_y, btn_w, 32, "PLAY", K::Fill, Act::LaunchGame(id));
            button(dc, gx + 28 + btn_w + gap, btn_y, btn_w, 32, "COVER", K::Soft, Act::Artwork(id));
            button(dc, gx + 28 + (btn_w + gap) * 2, btn_y, btn_w, 32, "FOLDER", K::Soft, Act::OpenGameFolder(index));
        } else {
            button(dc, gx + 28, btn_y, btn_w, 32, "COVER", K::Soft, Act::Artwork(id));
        }

        let art_path = library_art_path(game, id);
        if !art_path.as_deref().map(|p| draw_bitmap(dc, id, p, art_x, art_y, draw_w, draw_h)).unwrap_or(false) {
            let art = gamegrid::tile_art(&game.path);
            rrect(dc, art_x, art_y, draw_w, draw_h, 8, Some(c3(art.base)), Some(BORDER_SUBTLE));
            dt(dc, art_x + 8, art_y + 12, draw_w - 16, draw_h - 24,
                &gamegrid::monogram(&game.display()), c3(art.ink), F_NUM, 5);
        }
        rrect(dc, art_x - 1, art_y - 1, draw_w + 2, draw_h + 2, 8, None, Some(BORDER_FOCUS));
    } else {
        dt(dc, gx + 28, y + 28, gw - 56, 30, "YOUR NEXT SESSION STARTS HERE", PLUM, F_TITLE, 4);
        para(dc, gx + 28, y + 72, gw - 56,
            "Scan Steam, Epic Games or GOG, or add a game executable. Once a game is registered, its artwork and launch controls will appear here.",
            MUTE, F_SMALL);
        button(dc, gx + 28, y + hero_h - 48, 128, 32, "ADD GAME", K::Fill, Act::AddGame);
        button(dc, gx + 166, y + hero_h - 48, 128, 32, "SCAN LIBRARIES", K::Soft, Act::ScanGames);
    }
    y += hero_h + 18;

    // A pending fullscreen suggestion remains visible, but no longer steals the collection's layout.
    if let Some((_, path)) = &s.heur {
        card(dc, gx, y, gw, 48);
        dt(dc, gx + 12, y, gw - 176, 48,
            &format!("Possible game: {}", path.rsplit('\\').next().unwrap_or(path)), PLUM, F_SMALL, 4);
        button(dc, gx + gw - 164, y + 8, 88, 32, "ADD + BOOST", K::Fill, Act::HeurAdd);
        button(dc, gx + gw - 68, y + 8, 58, 32, "IGNORE", K::Soft, Act::HeurIgnore);
        y += 58;
    }

    // Horizontal poster row (PS5-style selection strip), with stable page arrows.
    dt(dc, gx + 4, y, gw - 180, 24, "YOUR GAMES", PLUM, F_MID, 4);
    dt(dc, gx + 4, y + 22, gw - 180, 18,
        "Choose a title to preview its artwork and profile.", MUTE, F_SMALL, 4);
    if !s.games.is_empty() {
        button(dc, gx + gw - 92, y + 4, 38, 30, "‹", K::Soft, Act::LibraryMove(-1));
        button(dc, gx + gw - 46, y + 4, 38, 30, "›", K::Soft, Act::LibraryMove(1));
    }
    y += 48;

    if s.games.is_empty() {
        rrect(dc, gx, y, gw, 92, 12, Some(CARD), Some(BORDER_SUBTLE));
        dt(dc, gx + 18, y + 6, gw - 36, 24, "No games added yet", PLUM, F_BOLD, 4);
        dt(dc, gx + 18, y + 34, gw - 36, 36,
            "Your collection will appear here after scanning or adding an executable.", MUTE, F_SMALL, 4);
        y += 104;
    } else {
        const CARD_GAP: i32 = 12;
        let slots = boostopia::core::shell::columns_for_width(
            gw, 116, CARD_GAP, s.layout.breakpoint.max_shelf_columns()
        ).count;
        s.library_page_size = slots.max(1);
        s.library_offset = s.library_offset.min(s.games.len().saturating_sub(slots));
        if let Some(index) = selected_index {
            if index < s.library_offset {
                s.library_offset = index;
            } else if index >= s.library_offset + slots {
                s.library_offset = index + 1 - slots;
            }
        }
        let start = s.library_offset;
        let count = s.games.len().saturating_sub(start).min(slots);
        let shelf = boostopia::core::shell::shelf_for(
            gw, count, 116, 170, CARD_GAP, s.layout.breakpoint.max_shelf_columns()
        );
        let card_w = shelf.item_width;
        let card_h = gamegrid::library_tile_height(card_w);
        for offset in 0..shelf.count {
            let index = start + offset;
            let x = gx + shelf.x_offset + offset as i32 * (card_w + CARD_GAP);
            if y + card_h <= top || y >= bottom { continue; }
            library_tile(dc, &s.games[index], index, x, y, card_w, card_h, selected_index == Some(index));
        }
        y += card_h + 14;

        if let Some(index) = selected_index {
            y += 4;
            y += draw_selected_game_panel(dc, gx, y, gw, &s.games[index], index, &user) + 14;
        }
    }

    y += 2;
    y += draw_library_global_panel(dc, gx, y, gw, s) + 14;
    y += draw_project_zomboid_card(dc, gx, y, gw, &user, s) + 14;
    if !s.last_session.is_empty() {
        y += para(dc, gx + 4, y, gw - 8, &s.last_session, MUTE, F_SMALL) + 8;
    }
    s.content_transform = false;
    y + 8
}


pub unsafe fn blackbox(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let mut y = y0;
    card(dc, CX, y, CW, 64);
    if s.boosted {
        dt(
            dc,
            CX + 14,
            y + 6,
            480,
            26,
            &format!(
                "Recording {} · {} s in the rolling buffer",
                s.gname,
                s.ring.len()
            ),
            PLUM,
            F_BOLD,
            4,
        );
        dt(dc, CX + 14, y + 32, 480, 22, "Press Ctrl+Alt+B (or the button) right when it lags. 60 s before + 6 s after are saved.", MUTE, F_SMALL, 4);
        button(
            dc,
            CX + 560,
            y + 14,
            140,
            36,
            "Mark lag now",
            K::Hat,
            Act::MarkLag,
        );
    } else {
        dt(
            dc,
            CX + 14,
            y + 6,
            680,
            26,
            "Black Box starts by itself when a game session starts.",
            PLUM,
            F_BOLD,
            4,
        );
        dt(dc, CX + 14, y + 32, 680, 22, "It samples once per second only while you play (nothing runs when idle) and keeps the last 90 s.", MUTE, F_SMALL, 4);
    }
    y += 76;
    let v = s.ring.last_n(60);
    let g = |f: &dyn Fn(&diag::Sample) -> Option<f64>| -> Vec<Option<f64>> {
        v.iter().map(f).collect()
    };
    let last = v.last().copied();
    // V12.1.5: numbers older than DISPLAY_MAX_AGE_MS are not presented as current; missing ones get their recorded cause (never a guess).
    let age_ms = last.map(|l| crate::now_ms().saturating_sub(s.started_ms).saturating_sub(l.t_ms));
    let expired = age_ms.map_or(false, reasons::is_expired);
    let why_line = match (last, age_ms) {
        (Some(_), Some(a)) if expired => reasons::expired_line(a),
        (Some(l), _) => {
            let ctx = s.pulse.back();
            let w = |id: MetricId| ctx.and_then(|c| c.why_unavailable(id));
            let mut it: Vec<(&str, Option<_>)> = vec![];
            if l.game_cpu.is_none() { it.push(("Game CPU", w(MetricId::ProcCpuPct))); }
            if l.max_core.is_none() { it.push(("Busiest core", w(MetricId::CpuMaxCorePct))); }
            if l.avail_mb.is_none() { it.push(("RAM", w(MetricId::MemAvailBytes))); }
            if l.commit_pct.is_none() { it.push(("Commit", w(MetricId::CommitPct))); }
            if l.page_reads.is_none() { it.push(("Hard faults", w(MetricId::PageReadsPerSec))); }
            if l.disk_lat_ms.is_none() { it.push(("Disk", w(MetricId::VolReadLatencyMs))); }
            reasons::why_line(&it)
        }
        _ => String::new(),
    };
    let graphs: [(&str, Vec<Option<f64>>, f64, u32, String); 3] = [
        (
            "Game CPU / busiest core %",
            g(&|x| x.max_core.or(x.game_cpu).map(|c| c as f64)),
            100.0,
            HAIR_D,
            last.map(|l| {
                format!(
                    "{} / {}",
                    l.game_cpu
                        .map(|c| format!("{:.0}%", c))
                        .unwrap_or("n/a".into()),
                    l.max_core
                        .map(|c| format!("{:.0}%", c))
                        .unwrap_or("n/a".into())
                )
            })
            .unwrap_or_default(),
        ),
        (
            "Available RAM (MB)",
            g(&|x| x.avail_mb.map(|a| a as f64)),
            s.ram_total * 1024.0,
            OK,
            last.map(|l| format!("{} · commit {}", l.avail_mb.map(|a| format!("{} MB", a)).unwrap_or_else(|| "n/a".into()), l.commit_pct.map(|c| format!("{:.0}%", c)).unwrap_or_else(|| "n/a".into())))
                .unwrap_or_default(),
        ),
        (
            "Hard-fault reads/s · disk ms",
            g(&|x| x.page_reads.map(|p| p as f64)),
            500.0,
            HAT,
            last.map(|l| {
                format!(
                    "{} /s · {}",
                    l.page_reads
                        .map(|p| format!("{:.0}", p))
                        .unwrap_or("n/a".into()),
                    l.disk_lat_ms
                        .map(|d| format!("{:.1} ms", d))
                        .unwrap_or("n/a".into())
                )
            })
            .unwrap_or_default(),
        ),
    ];
    for (i, (t, vals, mx, c, now)) in graphs.iter().enumerate() {
        let x = CX + i as i32 * 244;
        dt(dc, x, y, 228, 18, t, MUTE, F_SMALL, 4);
        spark(dc, x, y + 20, 228, 70, vals, *mx, *c);
        dt(
            dc,
            x,
            y + 92,
            228,
            18,
            if v.is_empty() { "no data yet" } else if expired { "Data expired" } else { now },
            PLUM,
            F_SMALL,
            4,
        );
    }
    y += 122;
    if !why_line.is_empty() { dt(dc, CX + 4, y - 8, CW - 8, 16, &why_line, MUTE, F_TINY, 4); y += 20; }
    // last incident
    y = section(dc, y, "Last marked lag");
    match &s.incident {
        None => {
            dt(
                dc,
                CX + 4,
                y,
                CW,
                22,
                "No incident yet. Mark one while playing.",
                MUTE,
                F_SMALL,
                4,
            );
            y += 28;
        }
        Some((f, path)) => {
            for x in f.iter().take(4) {
                card(dc, CX, y, CW, 64);
                dt(
                    dc,
                    CX + 14,
                    y + 4,
                    CW - 28,
                    22,
                    x.title,
                    if x.title.starts_with("No sustained") {
                        OK
                    } else {
                        PLUM
                    },
                    F_BOLD,
                    4,
                );
                dt(
                    dc,
                    CX + 14,
                    y + 24,
                    CW - 28,
                    18,
                    &x.evidence,
                    MUTE,
                    F_TINY,
                    4,
                );
                dt(
                    dc,
                    CX + 14,
                    y + 42,
                    CW - 28,
                    18,
                    &format!("Try: {}", x.hint),
                    MUTE,
                    F_TINY,
                    4,
                );
                y += 70;
            }
            let _ = path;
            button(
                dc,
                CX,
                y,
                150,
                30,
                "Open full report",
                K::Soft,
                Act::BbReport,
            );
            y += 40;
        }
    }
    // sessions compare
    y = section(dc, y, "Sessions (same game, newest first)");
    if s.sessions_txt.is_empty() {
        dt(
            dc,
            CX + 4,
            y,
            CW,
            22,
            "No sessions recorded yet.",
            MUTE,
            F_SMALL,
            4,
        );
        y += 28;
    }
    for l in s.sessions_txt.iter().take(4) {
        dt(dc, CX + 4, y, CW, 20, l, PLUM, F_SMALL, 4);
        y += 22;
    }
    y += 6;
    // frame-time lab
    y = section(dc, y, "Frame-time lab (PresentMon CSV)");
    y += para(dc, CX + 4, y, CW - 8, "Record the same scene twice with PresentMon (e.g. PresentMon.exe --process_name ProjectZomboid64.exe --output_file A.csv --timed 60), once per setting, then import A and B. 1% low = 1000 / mean of the slowest 1% frame times.", MUTE, F_SMALL) + 8;
    button(dc, CX, y, 150, 30, "Import A…", K::Soft, Act::BbImport(0));
    button(
        dc,
        CX + 160,
        y,
        150,
        30,
        "Import B…",
        K::Soft,
        Act::BbImport(1),
    );
    y += 40;
    let hdr = [
        "", "frames", "avg FPS", "P50 ms", "P95 ms", "P99 ms", "1% low",
    ];
    for (i, h) in hdr.iter().enumerate() {
        dt(dc, CX + 4 + i as i32 * 100, y, 96, 20, h, MUTE, F_SMALL, 4);
    }
    y += 22;
    for (k, f) in s.frames.iter().enumerate() {
        let name = f
            .as_ref()
            .map(|x| x.1.clone())
            .unwrap_or_else(|| "-".into());
        dt(
            dc,
            CX + 4,
            y,
            96,
            20,
            &format!("{} {}", ["A", "B"][k], name),
            PLUM,
            F_BOLD,
            4,
        );
        if let Some((x, _)) = f {
            let cells = [
                x.frames.to_string(),
                format!("{:.1}", x.avg_fps),
                format!("{:.2}", x.p50),
                format!("{:.2}", x.p95),
                format!("{:.2}", x.p99),
                format!("{:.1}", x.low1),
            ];
            for (i, c) in cells.iter().enumerate() {
                dt(dc, CX + 104 + i as i32 * 100, y, 96, 20, c, PLUM, F_BODY, 4);
            }
        }
        y += 24;
    }
    if let (Some(a), Some(b)) = (&s.frames[0], &s.frames[1]) {
        y += para(
            dc,
            CX + 4,
            y,
            CW - 8,
            &diag::compare_frames(&a.0, &b.0, 3.0),
            PLUM,
            F_BOLD,
        ) + 4;
    }
    if !s.frame_err.is_empty() {
        y += para(dc, CX + 4, y, CW - 8, &s.frame_err, HAT, F_SMALL) + 4;
    }
    y += 8;
    button(
        dc,
        CX,
        y,
        170,
        30,
        "Incidents folder",
        K::Soft,
        Act::BbIncidents,
    );
    button(
        dc,
        CX + 180,
        y,
        170,
        30,
        "Sessions folder",
        K::Soft,
        Act::BbSessions,
    );
    y + 40
}
