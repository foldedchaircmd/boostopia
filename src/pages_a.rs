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
    card(dc, CX, y, CW, 112);
    dt(
        dc,
        CX + 16,
        y + 8,
        400,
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
    dt(dc, CX + 16, y + 26, 400, 28, &identity, PLUM, F_TITLE, 4);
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
    dt(dc, CX + 16, y + 58, 400, 20, &detail, MUTE, F_SMALL, 4);

    // Reisen is the Overview centerpiece: crimson/violet wedges and a crescent frame her portrait.
    poly(dc, &[(CX + CW - 190, y + 1), (CX + CW - 2, y + 1), (CX + CW - 2, y + 112), (CX + CW - 232, y + 112)], Some(HAIR_T), None);
    accent_strip(dc, CX + CW - 226, y + 100, 150, 5, 12, HAIR_D);
    accent_strip(dc, CX + CW - 70, y + 100, 46, 5, 12, VIOLET);
    crescent(dc, CX + CW - 150, y + 28, 12, MOON, HAIR_T);
    draw_mascot(dc, CX + CW - 118, y + 3, 106);
    hud_corners(dc, CX + 4, y + 4, CW - 8, 104, HAIR_D);
    if s.boosted {
        button(
            dc,
            CX + CW - 276,
            y + 38,
            126,
            34,
            "Restore",
            K::Hat,
            Act::Restore,
        );
    } else {
        button(
            dc,
            CX + CW - 276,
            y + 38,
            126,
            34,
            if s.games.is_empty() { "Add a game" } else { "Game Library" },
            K::Fill,
            Act::Tab(1),
        );
    }
    y += 124;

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

unsafe fn library_tile(dc: HDC, g: &Game, index: usize, x: i32, y: i32, w: i32, h: i32, selected: bool) {
    // Poster frame: crimson when selected, violet on hover, quiet otherwise.
    let hovered = hot_slant(x, y, w, h, 14);
    slant_panel(dc, x, y, w, h, 14, Some(if selected { HAIR_D } else if hovered { VIOLET } else { BORDER_SUBTLE }), None);
    slant_panel(dc, x + 2, y + 2, w - 4, h - 4, 12, Some(CARD), None);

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

    // The inner panel is CARD, so the cut corners reveal that same backing surface.
    let frame = CARD;
    poly(dc, &[(cover_x + cover_w - 14, cover_y), (cover_x + cover_w + 1, cover_y), (cover_x + cover_w + 1, cover_y + 15)], Some(frame), None);
    poly(dc, &[(cover_x - 1, cover_y + cover_h - 15), (cover_x - 1, cover_y + cover_h + 1), (cover_x + 15, cover_y + cover_h + 1)], Some(frame), None);
    // Keep the close/remove affordance separate from the card's selection target.
    let remove_x = cover_x + cover_w - 29;
    let remove_y = cover_y + 5;
    let remove_hovered = hot_slant(remove_x, remove_y, 22, 22, 6);
    slant_panel(dc, remove_x, remove_y, 22, 22, 6, Some(BG), Some(if remove_hovered { HAIR_D } else { BORDER_SUBTLE }));
    dt(dc, remove_x, remove_y, 22, 22, "×", WHITE, F_MID, 5);
    let title_y = cover_y + cover_h + 7;
    accent_strip(dc, x + 10, title_y - 5, 22, 2, 4, if selected { HAIR_D } else { VIOLET });
    dt(dc, x + 10, title_y, w - 20, 22, &g.display(), PLUM, F_BOLD, 4);

    let source = Launcher::from_source(&g.source);
    let source_label = source.label();
    let mut bx = x + 10;
    let badge_width = (source_label.chars().count() as i32 * 6 + 14).min(w - 30);
    poly(dc, &[(bx + 5, title_y + 27), (bx + badge_width, title_y + 27), (bx + badge_width - 5, title_y + 45), (bx, title_y + 45)], Some(launcher_rgb(&g.source)), None);
    dt(dc, bx, title_y + 27, badge_width, 18, source_label, WHITE, F_TINY, 5);
    bx += badge_width + 6;

    if !g.auto && bx + 52 < x + w - 8 {
        badge(dc, bx, title_y + 27, "Auto off", AMBER);
    }
    hit_slant(x, y, w, h, 14, Act::SelGame(id));
    hit_slant(remove_x, remove_y, 22, 22, 6, Act::RemoveGame(index));
    // Register selection first, then the close button wins its overlapping hit region.
    let _ = selected;
}

unsafe fn draw_library_global_panel(dc: HDC, x: i32, y: i32, w: i32, s: &St) -> i32 {
    // Leave enough vertical room for wrapped names/descriptions at narrow widths.
    let h = 720;
    card(dc, x, y, w, h);
    accent_strip(dc, x + 4, y + 10, 4, 24, 4, HAIR_D);
    accent_strip(dc, x + w - 70, y + 8, 40, 3, 8, VIOLET);
    dt(dc, x + 18, y + 12, w - 88, 22, "GLOBAL OPTIONS", PLUM, F_BOLD, 4);
    para(
        dc,
        x + 16,
        y + 36,
        w - 92,
        "Reversible changes used while a game is running.",
        MUTE,
        F_TINY,
    );

    let auto_y = y + 82;
    rrect(dc, x + 12, auto_y, w - 24, 64, 8, Some(HAIR_T), Some(LINE));
    toggle(dc, x + w - 62, auto_y + 12, s.auto);
    dt(dc, x + 24, auto_y + 6, w - 96, 22, "Auto-Boost", PLUM, F_BOLD, 4);
    dt(
        dc,
        x + 24,
        auto_y + 30,
        w - 96,
        20,
        if s.auto { "On for listed games" } else { "Manual boosts only" },
        MUTE,
        F_SMALL,
        4,
    );
    hit_slant(x + 12, auto_y, w - 24, 64, 8, Act::Auto);

    let detect_y = auto_y + 76;
    dt(dc, x + 16, detect_y, w - 32, 18, "DETECT WHEN", MUTE, F_TINY, 4);
    let chip_w = ((w - 42) / 2).max(72);
    chips(
        dc,
        x + 14,
        detect_y + 22,
        chip_w,
        &["Running", "In front"],
        opt(O_FOCUS) as usize,
        |i| Act::Focus(i == 1),
    );

    let options_y = detect_y + 64;
    dt(dc, x + 16, options_y, w - 32, 18, "BOOST BEHAVIOR", MUTE, F_TINY, 4);
    let options: [(usize, &str, &str); 6] = [
        (O_POWER, "High-performance plan", "Restored after play"),
        (O_PRIO, "Above Normal priority", "Never High or Realtime"),
        (O_BG, "Lower background priority", "Browser and launcher apps"),
        (O_SEARCH, "Pause Windows Search", "Needs Privileged mode"),
        (O_CLOSEB, "Offer to close browsers", "Asks first; never automatic"),
        (O_HEUR, "Suggest fullscreen apps", "Asks before adding"),
    ];
    let mut row_y = options_y + 22;
    for (opt_id, label, desc) in options {
        const ROW_H: i32 = 64;
        rrect(
            dc,
            x + 10,
            row_y,
            w - 20,
            ROW_H,
            7,
            Some(SURFACE_ALT),
            Some(BORDER_SUBTLE),
        );
        toggle(dc, x + 16, row_y + 12, opt(opt_id));
        let text_w = w - 82;
        let title_h = para(dc, x + 64, row_y + 4, text_w, label, PLUM, F_SMALL);
        para(
            dc,
            x + 64,
            row_y + 4 + title_h,
            text_w,
            desc,
            MUTE,
            F_TINY,
        );
        hit_slant(x + 10, row_y, w - 20, ROW_H, 7, Act::Opt(opt_id));
        row_y += ROW_H + 4;
    }

    button(
        dc,
        x + 14,
        y + h - 46,
        w - 28,
        32,
        "Advanced tweaks",
        K::Soft,
        Act::Tab(4),
    );
    h
}

unsafe fn draw_selected_game_panel(dc: HDC, x: i32, y: i32, w: i32, g: &Game, index: usize, user: &str) -> i32 {
    let stacked = w < 500;
    let compact_actions = w < 300;
    let h = if compact_actions { 410 } else if stacked { 350 } else { 286 };
    layered_frame(dc, x, y, w, h, 12, true);
    accent_strip(dc, x + 6, y + 12, 4, 34, 4, HAIR_D);
    dt(dc, x + 18, y + 10, w - 36, 24, &g.display(), PLUM, F_BOLD, 4);
    dt(
        dc,
        x + 16,
        y + 34,
        w - 32,
        18,
        &if g.name_only() {
            format!("{} · name-only profile", g.path)
        } else {
            redact(&g.path, user)
        },
        MUTE,
        F_TINY,
        4,
    );

    let options: [(&str, u8); 5] = [
        ("Auto-boost this game", 0),
        ("High-performance plan", 1),
        ("Above Normal priority", 2),
        ("Lower background priority", 3),
        ("Save crash dumps", 4),
    ];
    let col_gap = 18;
    let col_w = (w - 42) / 2;
    for (k, (label, flag)) in options.iter().enumerate() {
        let (rx, ry, row_w) = if stacked {
            (x + 16, y + 66 + k as i32 * 36, w - 32)
        } else {
            let col = (k % 2) as i32;
            let row = (k / 2) as i32;
            (
                x + 16 + col * (col_w + col_gap),
                y + 68 + row * 38,
                col_w,
            )
        };
        let on = match *flag {
            0 => g.auto,
            1 => g.high_perf,
            2 => g.above_normal,
            3 => g.lower_bg,
            _ => g.dumps,
        };
        toggle(dc, rx, ry + 4, on);
        dt(dc, rx + 48, ry, row_w - 52, 32, label, PLUM, F_SMALL, 4);
        hit(rx - 4, ry - 2, row_w, 34, Act::GameFlag(index, *flag));
    }

    let button_y = y + h - 42;
    let id = gamegrid::id_of(g);
    if w >= 428 && !g.name_only() {
        button(dc, x + 16, button_y, 132, 30, "Choose cover", K::Soft, Act::Artwork(id));
        button(dc, x + 156, button_y, 132, 30, "Open folder", K::Soft, Act::OpenGameFolder(index));
        button(dc, x + 296, button_y, 116, 30, "Launch game", K::Fill, Act::LaunchGame(id));
    } else if compact_actions && !g.name_only() {
        let action_w = (w - 32).max(1);
        button(dc, x + 16, button_y - 76, action_w, 30, "Launch game", K::Fill, Act::LaunchGame(id));
        button(dc, x + 16, button_y - 38, action_w, 30, "Choose cover", K::Soft, Act::Artwork(id));
        button(dc, x + 16, button_y, action_w, 30, "Open folder", K::Soft, Act::OpenGameFolder(index));
    } else if !g.name_only() {
        button(dc, x + 16, button_y - 38, 132, 30, "Launch game", K::Fill, Act::LaunchGame(id));
        button(dc, x + 16, button_y, 132, 30, "Choose cover", K::Soft, Act::Artwork(id));
        button(dc, x + 156, button_y, 132, 30, "Open folder", K::Soft, Act::OpenGameFolder(index));
    } else {
        button(dc, x + 16, button_y, 132, 30, "Choose cover", K::Soft, Act::Artwork(id));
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
    let mut y = y0;
    let gx = s.layout.content_x;
    let gw = s.layout.content_w.max(420);
    let (top, bottom) = s.clip.unwrap_or((i32::MIN, i32::MAX));
    let user = crate::win::user_name();

    // The global header already names the page, so this strip is only a compact toolbar:
    // collection summary on the left, "Add game" on the right. No repeated title or mascot.
    s.content_transform = false;
    let hero_h = 56;
    let add_w = if gw >= 700 { 132 } else { 112 };
    let add_x = gx + gw - add_w - 14;
    let title_w = (add_x - gx - 28).max(120);
    layered_frame(dc, gx, y, gw, hero_h, 12, false);
    accent_strip(dc, gx + 6, y + 10, 4, hero_h - 20, 4, HAIR_D);
    dt(
        dc,
        gx + 16,
        y + 8,
        title_w,
        20,
        &format!("{} game{}", s.games.len(), if s.games.len() == 1 { "" } else { "s" }),
        PLUM,
        F_BODY,
        4,
    );
    dt(dc, gx + 16, y + 30, title_w, 18, "Local collection · select a game to tune it", MUTE, F_SMALL, 4);
    button(dc, add_x, y + (hero_h - 34) / 2, add_w, 34, "+ Add game", K::Fill, Act::AddGame);
    y += hero_h + 14;

    let gap = 18;
    let left_w = ((gw * 29) / 100).clamp(210, 330).min(gw - 210);
    let right_x = gx + left_w + gap;
    let right_w = (gw - left_w - gap).max(190);
    let left_h = draw_library_global_panel(dc, gx, y, left_w, s);

    let mut right_y = y;
    let shelf_header = gamegrid::shelf_header_for(right_x, right_y, right_w, right_w >= 240);
    accent_strip(dc, right_x, right_y + 5, 5, 18, 4, HAIR_D);
    accent_strip(dc, right_x + 12, right_y + 5, 3, 18, 4, VIOLET);
    dt(dc, right_x + 26, right_y, right_w - 108, 28, "MY GAMES", PLUM, F_MID, 4);
    button(dc, shelf_header.previous.x, shelf_header.previous.y, shelf_header.previous.w, shelf_header.previous.h, "‹", K::Soft, Act::LibraryMove(-1));
    button(dc, shelf_header.next.x, shelf_header.next.y, shelf_header.next.w, shelf_header.next.h, "›", K::Soft, Act::LibraryMove(1));
    dt(
        dc,
        shelf_header.subtitle.x,
        shelf_header.subtitle.y,
        shelf_header.subtitle.w,
        shelf_header.subtitle.h,
        if s.games.is_empty() { "Add or scan games to build your collection." } else { "Installed and manually added games" },
        MUTE,
        F_SMALL,
        4,
    );
    button(dc, shelf_header.scan.x, shelf_header.scan.y, shelf_header.scan.w, shelf_header.scan.h, "Scan libraries", K::Soft, Act::ScanGames);
    if let Some(running) = shelf_header.running {
        button(dc, running.x, running.y, running.w, running.h, "Pick running", K::Soft, Act::PickRunning);
    }
    right_y = shelf_header.content_y;

    if let Some((_, path)) = &s.heur {
        card(dc, right_x, right_y, right_w, 48);
        dt(dc, right_x + 12, right_y, right_w - 176, 48, &format!("Possible game: {}", path.rsplit('\\').next().unwrap_or(path)), PLUM, F_SMALL, 4);
        button(dc, right_x + right_w - 164, right_y + 8, 88, 32, "Add + boost", K::Fill, Act::HeurAdd);
        button(dc, right_x + right_w - 68, right_y + 8, 58, 32, "Ignore", K::Soft, Act::HeurIgnore);
        right_y += 58;
    }

    s.sel_game = gamegrid::prune(s.sel_game.take(), &s.games);
    let selected_index = s.sel_game.as_deref().and_then(|k| gamegrid::find_by_key(&s.games, k));

    if s.games.is_empty() {
        card(dc, right_x, right_y, right_w, 260);
        rrect(dc, right_x + 18, right_y + 22, 46, 46, 12, Some(HAIR_T), Some(HAIR_D));
        dt(dc, right_x + 18, right_y + 22, 46, 46, "+", HAIR_D, F_TITLE, 5);
        dt(dc, right_x + 78, right_y + 20, right_w - 96, 28, "Your library is empty", PLUM, F_MID, 4);
        para(
            dc,
            right_x + 78,
            right_y + 52,
            right_w - 98,
            "Scan Steam, Epic Games and GOG, add a game's executable, or choose a program that is already running. You confirm every executable before it is registered.",
            MUTE,
            F_SMALL,
        );
        button(dc, right_x + 78, right_y + 150, 142, 34, "Add .exe", K::Fill, Act::AddGame);
        button(dc, right_x + 230, right_y + 150, 142, 34, "Scan libraries", K::Soft, Act::ScanGames);
        right_y += 276;
    } else {
        const CARD_GAP: i32 = 12;
        let slots = boostopia::core::shell::columns_for_width(
            right_w,
            165,
            CARD_GAP,
            s.layout.breakpoint.max_shelf_columns(),
        )
        .count;
        s.library_page_size = slots;
        s.library_offset = boostopia::core::shell::page_start_for(
            s.games.len(),
            slots,
            s.library_offset,
            0,
        );
        let start = s.library_offset;
        let page_count = s.games.len().saturating_sub(start).min(slots);
        let shelf = boostopia::core::shell::shelf_for(
            right_w,
            page_count,
            165,
            250,
            CARD_GAP,
            s.layout.breakpoint.max_shelf_columns(),
        );
        let end = (start + shelf.count).min(s.games.len());
        let card_w = shelf.item_width;
        // Use the compact portrait ratio; the tile footer and cover dimensions share one metric.
        let card_h = gamegrid::library_tile_height(card_w);
        for index in start..end {
            let game = &s.games[index];
            let col = (index - start) as i32;
            let x = right_x + shelf.x_offset + col * (card_w + CARD_GAP);
            if right_y + card_h <= top || right_y >= bottom {
                continue;
            }
            library_tile(dc, game, index, x, right_y, card_w, card_h, selected_index == Some(index));
        }
        right_y += card_h + 10;
        if let Some(index) = selected_index {
            let game = &s.games[index];
            right_y += 8;
            right_y += draw_selected_game_panel(dc, right_x, right_y, right_w, game, index, &user) + 14;
        }
    }

    let mut content_end = right_y.max(y + left_h);
    content_end += 10;
    content_end += draw_project_zomboid_card(dc, gx, content_end, gw, &user, s) + 14;
    if !s.last_session.is_empty() {
        content_end += para(dc, gx + 4, content_end, gw - 8, &s.last_session, MUTE, F_SMALL) + 8;
    }
    s.content_transform = false;
    content_end + 8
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
