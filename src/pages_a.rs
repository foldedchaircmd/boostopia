//! Home, Games, Black Box pages. Each returns the y where its content ends.
use crate::app::*;
use crate::ui::*;
use boostopia::core::diag;
use boostopia::core::metric::MetricId;
use boostopia::core::reasons;
use boostopia::core::parse::redact;
use windows_sys::Win32::Graphics::Gdi::HDC;

unsafe fn stat(dc: HDC, x: i32, y: i32, label: &str, pct: Option<u32>, sub: &str) {
    card(dc, x, y, 228, 100);
    dt(dc, x + 16, y + 8, 200, 20, label, MUTE, F_SMALL, 4);
    match pct {
        Some(p) => {
            dt(
                dc,
                x + 16,
                y + 26,
                200,
                44,
                &format!("{}%", p),
                if p < 88 { PLUM } else { HAT },
                F_NUM,
                4,
            );
            rrect(dc, x + 16, y + 88, 196, 6, 3, Some(LINE), None);
            if p > 2 {
                rrect(
                    dc,
                    x + 16,
                    y + 88,
                    (p.min(100) as i32 * 196) / 100,
                    6,
                    3,
                    Some(level(p)),
                    None,
                );
            }
        }
        None => dt(dc, x + 16, y + 26, 200, 44, "n/a", MUTE, F_NUM, 4),
    }
    dt(dc, x + 16, y + 68, 200, 18, sub, MUTE, F_SMALL, 4);
}
pub unsafe fn home(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let now = windows_sys::Win32::System::SystemInformation::GetTickCount64();
    let mut y = y0;
    let status = if s.boosted {
        "LIVE SESSION"
    } else {
        "READY TO PLAY"
    };
    card(dc, CX, y, CW, 88);
    dt(
        dc,
        CX + 16,
        y + 8,
        220,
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
    dt(dc, CX + 16, y + 26, 430, 28, &identity, PLUM, F_TITLE, 4);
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
    dt(dc, CX + 16, y + 58, 500, 18, &detail, MUTE, F_SMALL, 4);
    if s.boosted {
        button(
            dc,
            CX + CW - 138,
            y + 28,
            122,
            32,
            "Restore",
            K::Hat,
            Act::Restore,
        );
    } else {
        button(
            dc,
            CX + CW - 154,
            y + 28,
            138,
            32,
            if s.games.is_empty() {
                "Add a game"
            } else {
                "Game Library"
            },
            K::Fill,
            if s.games.is_empty() {
                Act::Tab(1)
            } else {
                Act::Tab(1)
            },
        );
    }
    y += 100;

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
    for (i, (label, value, sub)) in metrics.iter().enumerate() {
        let x = CX + i as i32 * 244;
        card(dc, x, y, 228, 84);
        dt(dc, x + 14, y + 8, 200, 18, label, MUTE, F_SMALL, 4);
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
        dt(dc, x + 14, y + 62, 200, 16, sub, MUTE, F_TINY, 4);
    }
    y += 96;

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
        rrect(
            dc,
            x + 14,
            y + 19,
            10,
            10,
            5,
            Some(if *good { OK } else { AMBER }),
            None,
        );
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

pub unsafe fn games(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let mut y = y0;
    toggle(dc, CX + 8, y + 6, s.auto);
    dt(
        dc,
        CX + 56,
        y,
        330,
        34,
        "Boost automatically when a listed game starts",
        PLUM,
        F_BODY,
        4,
    );
    hit(CX, y, 390, 34, Act::Auto);
    dt(
        dc,
        CX + 400,
        y,
        110,
        34,
        "Detect when:",
        MUTE,
        F_SMALL,
        2 | 4,
    );
    chips(
        dc,
        CX + 516,
        y + 3,
        96,
        &["Running", "In front"],
        opt(O_FOCUS) as usize,
        |i| Act::Focus(i == 1),
    );
    y += 46;
    dt(dc, CX + 4, y, 200, 32, "Your games", PLUM, F_MID, 4);
    button(dc, CX + 288, y, 132, 32, "Add .exe…", K::Fill, Act::AddGame);
    button(
        dc,
        CX + 428,
        y,
        140,
        32,
        "Scan libraries",
        K::Soft,
        Act::ScanGames,
    );
    button(
        dc,
        CX + 576,
        y,
        140,
        32,
        "Pick running…",
        K::Soft,
        Act::PickRunning,
    );
    y += 42;
    if let Some((_, p)) = &s.heur {
        rrect(dc, CX, y, CW, 48, 10, Some(HAT_T), Some(AMBER));
        dt(
            dc,
            CX + 14,
            y,
            420,
            48,
            &format!("Looks like a game: {}", p.rsplit('\\').next().unwrap_or(p)),
            PLUM,
            F_BOLD,
            4,
        );
        button(
            dc,
            CX + 452,
            y + 8,
            140,
            32,
            "Add + boost",
            K::Fill,
            Act::HeurAdd,
        );
        button(
            dc,
            CX + 600,
            y + 8,
            104,
            32,
            "Ignore",
            K::Soft,
            Act::HeurIgnore,
        );
        y += 58;
    }
    if s.games.is_empty() {
        y += para(dc, CX + 4, y, CW - 8, "No games yet. Scan your Steam / Epic / GOG libraries (you confirm the exact .exe), add an .exe, or start the game and use 'Pick running'.", MUTE, F_SMALL) + 10;
    }
    let user = crate::win::user_name();
    for (i, g) in s.games.iter().enumerate() {
        let sel = s.sel_game == Some(i);
        card(dc, CX, y, CW, 44);
        if hot(CX, y, CW - 50, 44) || sel {
            rrect(
                dc,
                CX,
                y,
                CW,
                44,
                10,
                Some(HAIR_T),
                Some(if sel { HAIR_D } else { LINE }),
            );
        }
        dt(dc, CX + 14, y + 2, 300, 22, &g.display(), PLUM, F_BOLD, 4);
        dt(
            dc,
            CX + 14,
            y + 22,
            430,
            18,
            &if g.name_only() {
                format!(
                    "{} (name only - re-add with the exact .exe for safe matching)",
                    g.path
                )
            } else {
                redact(&g.path, &user)
            },
            MUTE,
            F_TINY,
            4,
        );
        let mut bx = CX + 460;
        let src = g.source.split(':').next().unwrap_or("");
        if !src.is_empty() {
            bx += badge(dc, bx, y + 13, src, MUTE);
        }
        if !g.auto {
            bx += badge(dc, bx, y + 13, "manual", AMBER);
        }
        if g.dumps {
            badge(dc, bx, y + 13, "dumps", HAIR_D);
        }
        hit(CX, y, CW - 50, 44, Act::SelGame(i));
        dt(
            dc,
            CX + CW - 44,
            y,
            36,
            44,
            "×",
            if hot(CX + CW - 48, y, 48, 44) {
                HAT
            } else {
                MUTE
            },
            F_MID,
            5,
        );
        hit(CX + CW - 48, y, 48, 44, Act::RemoveGame(i));
        y += 50;
        if sel {
            let flags: [(bool, &str, &str); 5] = [
                (
                    g.auto,
                    "Auto-boost this game",
                    "Off = only when you press Boost now.",
                ),
                (
                    g.high_perf,
                    "High-performance plan for this game",
                    "Restored afterwards; A/B test it.",
                ),
                (
                    g.above_normal,
                    "Above Normal priority (experiment)",
                    "Never High/Realtime.",
                ),
                (
                    g.lower_bg,
                    "Lower browser/launcher priority",
                    "Restored when the game closes.",
                ),
                (
                    g.dumps,
                    "Save crash dumps (Windows Error Reporting)",
                    "Mini dumps, max 3, in your Boostopia folder. Admin prompt.",
                ),
            ];
            for (k, (on, t, dsc)) in flags.iter().enumerate() {
                let yy = y + k as i32 * 34;
                toggle(dc, CX + 24, yy + 6, *on);
                dt(dc, CX + 72, yy, 300, 34, t, PLUM, F_BODY, 4);
                dt(dc, CX + 376, yy, CW - 390, 34, dsc, MUTE, F_SMALL, 4);
                hit(CX + 16, yy, CW - 32, 34, Act::GameFlag(i, k as u8));
            }
            y += 5 * 34 + 4;
            if !g.name_only() {
                button(
                    dc,
                    CX + 24,
                    y,
                    140,
                    30,
                    "Open folder",
                    K::Soft,
                    Act::OpenGameFolder(i),
                );
                y += 40;
            }
        }
    }
    if !s.last_session.is_empty() {
        y += 4;
        y += para(dc, CX + 4, y, CW - 4, &s.last_session, MUTE, F_SMALL) + 8;
    }
    // Project Zomboid heap assistant
    y += 6;
    card(dc, CX, y, CW, 124);
    dt(
        dc,
        CX + 14,
        y + 8,
        400,
        24,
        "Project Zomboid · Maximum Java heap (-Xmx)",
        PLUM,
        F_BOLD,
        4,
    );
    if s.pz_path.is_empty() {
        dt(
            dc,
            CX + 14,
            y + 36,
            440,
            20,
            if s.pz_checked {
                "Not found in your Steam libraries."
            } else {
                "Not checked yet."
            },
            MUTE,
            F_SMALL,
            4,
        );
        button(
            dc,
            CX + 580,
            y + 8,
            122,
            32,
            "Look again",
            K::Soft,
            Act::PzFind,
        );
    } else {
        dt(
            dc,
            CX + 14,
            y + 34,
            380,
            20,
            &format!(
                "Now: {}  ·  {}",
                s.pz_cur.trim_start_matches("-Xmx"),
                redact(&s.pz_path, &user)
            ),
            MUTE,
            F_SMALL,
            4,
        );
        let maxg = boostopia::core::parse::pz_heap_max_gb(s.ram_total);
        if maxg < 3 {
            dt(
                dc,
                CX + 400,
                y + 8,
                300,
                32,
                "Not enough RAM to raise it safely.",
                HAT,
                F_SMALL,
                2 | 4,
            );
        } else {
            stepper(
                dc,
                CX + 400,
                y + 8,
                &format!("{} GB", s.pz_gb),
                Act::PzDown,
                Act::PzUp,
            );
            button(dc, CX + 544, y + 8, 74, 28, "Apply", K::Fill, Act::PzApply);
            button(
                dc,
                CX + 624,
                y + 8,
                80,
                28,
                "Restore",
                K::Soft,
                Act::PzRestore,
            );
        }
    }
    let note = if s.pz_note.is_empty() {
        format!("Only the -Xmx token is edited (backup + journal). Safe ceiling here: {} GB (keeps RAM for Windows and the JVM's native memory). Raise it only for out-of-memory errors; test one size at a time. Steam updates may reset it.", boostopia::core::parse::pz_heap_max_gb(s.ram_total))
    } else {
        s.pz_note.clone()
    };
    para(dc, CX + 14, y + 60, CW - 28, &note, MUTE, F_SMALL);
    y + 130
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
