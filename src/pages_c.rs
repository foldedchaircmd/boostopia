//! Crashes, System, Safety, Options, Style and Welcome pages.
use crate::app::*;
use crate::ui::*;
use boostopia::core::parse::unix_to_civil;
use windows_sys::Win32::Graphics::Gdi::HDC;

fn local(t: i64) -> String {
    // display in local time using the current UTC offset
    let off = unsafe {
        let mut z: windows_sys::Win32::System::Time::TIME_ZONE_INFORMATION = std::mem::zeroed();
        let r = windows_sys::Win32::System::Time::GetTimeZoneInformation(&mut z);
        -(z.Bias + if r == 2 { z.DaylightBias } else { 0 }) as i64 * 60
    };
    let (y, mo, d, h, mi, _) = unix_to_civil(t + off);
    format!("{:04}-{:02}-{:02} {:02}:{:02}", y, mo, d, h, mi)
}

pub unsafe fn crashes(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let mut y = y0;
    button(
        dc,
        CX,
        y,
        190,
        32,
        if s.busy > 0 && !s.events_loaded {
            "Reading logs…"
        } else {
            "Scan last 14 days"
        },
        K::Fill,
        Act::EventsLoad,
    );
    button(
        dc,
        CX + 200,
        y,
        170,
        32,
        "Open dump folders",
        K::Soft,
        Act::OpenDumps,
    );
    y += 42;
    let mut guide: Vec<&str> = vec![];
    let has = |k: &str| s.events.iter().any(|e| e.kind == k);
    if has("k41") {
        guide.push("Unexpected restarts: Event 41 alone does not name a cause. With bugcheck 0 and nothing before it, think power loss / hard hang (PSU cable, unstable RAM/CPU settings such as XMP/EXPO or undervolts). With a bugcheck code, analyse the minidump.");
    }
    if has("4101") || s.events.iter().any(|e| e.title.contains("LiveKernel")) {
        guide.push("GPU resets: update the graphics driver from the vendor; note whether they happen only in one game or with a browser open (MPO).");
    }
    if has("whea") {
        guide.push("Hardware errors were logged: check whether they cluster right before restarts (shown in the restart's details). Correlated WHEA = instability worth investigating.");
    }
    if has("storage") {
        guide.push("Storage resets/retries: check that drive's cable/health; correlate with stutters in Black Box.");
    }
    if has("46") {
        guide.push("Crash dumps cannot be written: keep a system-managed pagefile on C:.");
    }
    if has("appcrash") {
        guide.push("App crashes list the faulting module: a game DLL points to the game/mods, a driver DLL (e.g. amdxx64, nvwgf2umx) to the GPU driver.");
    }
    if !guide.is_empty() || s.events_loaded {
        let text = if guide.is_empty() {
            "Nothing alarming in the queried window. That does not prove the hardware is healthy - it means Windows logged nothing matching.".to_string()
        } else {
            format!(
                "Possible directions (not a diagnosis):\n• {}",
                guide.join("\n• ")
            )
        };
        let h = {
            let saved = windows_sys::Win32::Graphics::Gdi::SaveDC(dc);
            windows_sys::Win32::Graphics::Gdi::IntersectClipRect(dc, 0, 0, 0, 0);
            let h = para(dc, CX + 14, y + 10, CW - 28, &text, PLUM, F_SMALL);
            windows_sys::Win32::Graphics::Gdi::RestoreDC(dc, saved);
            h
        };
        card(dc, CX, y, CW, h + 20);
        para(dc, CX + 14, y + 10, CW - 28, &text, PLUM, F_SMALL);
        y += h + 30;
    }
    if !s.events_note.is_empty() {
        y += para(dc, CX + 4, y, CW - 8, &s.events_note, MUTE, F_SMALL) + 6;
    }
    if !s.events_loaded {
        dt(
            dc,
            CX + 4,
            y,
            CW,
            22,
            "Reads Windows' own logs locally (System + Application). Nothing is uploaded.",
            MUTE,
            F_SMALL,
            4,
        );
        return y + 30;
    }
    for e in s.events.iter().take(120) {
        let c = match e.level {
            1 => HAT,
            2 => AMBER,
            3 => HAIR_D,
            _ => MUTE,
        };
        card(dc, CX, y, CW, 50);
        rrect(dc, CX + 12, y + 20, 10, 10, 5, Some(c), None);
        dt(dc, CX + 32, y + 3, 130, 22, &local(e.t), MUTE, F_SMALL, 4);
        dt(dc, CX + 160, y + 3, 400, 22, &e.title, PLUM, F_BOLD, 4);
        if !e.during.is_empty() {
            badge(
                dc,
                CX + 566,
                y + 5,
                &e.during.chars().take(22).collect::<String>(),
                HAIR_D,
            );
        }
        dt(dc, CX + 32, y + 26, CW - 44, 20, &e.detail, MUTE, F_TINY, 4);
        y += 56;
    }
    y
}

pub unsafe fn system(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let mut y = y0;
    let Some(i) = &s.sys else {
        dt(
            dc,
            CX + 4,
            y,
            CW,
            24,
            if s.sys_loading {
                "Reading system information…"
            } else {
                "Open this tab to read system information."
            },
            MUTE,
            F_SMALL,
            4,
        );
        return y + 30;
    };
    button(
        dc,
        CX + CW - 120,
        y,
        120,
        30,
        "Refresh",
        K::Soft,
        Act::SysLoad,
    );
    y = section(dc, y, "This PC");
    let lines: Vec<String> = [i.os.clone(), i.cpu.clone(), i.ram.clone()]
        .into_iter()
        .chain(i.gpus.iter().cloned())
        .chain([format!("Display {} · plan {}", i.display, i.plan)])
        .collect();
    card(dc, CX, y, CW, 12 + lines.len() as i32 * 22);
    for (k, l) in lines.iter().enumerate() {
        dt(
            dc,
            CX + 14,
            y + 6 + k as i32 * 22,
            CW - 28,
            22,
            l,
            PLUM,
            F_SMALL,
            4,
        );
    }
    y += 22 + lines.len() as i32 * 22;
    y = section(
        dc,
        y,
        "Gaming settings (read-only - open Windows to change)",
    );
    for (k, c) in i.checks.iter().enumerate() {
        card(dc, CX, y, CW, 44);
        dt(dc, CX + 14, y + 2, 260, 22, &c.label, PLUM, F_BOLD, 4);
        dt(dc, CX + 14, y + 22, 520, 18, &c.note, MUTE, F_TINY, 4);
        dt(
            dc,
            CX + 280,
            y + 2,
            320,
            22,
            &c.state,
            if c.warn { AMBER } else { PLUM },
            F_SMALL,
            2 | 4,
        );
        if !c.uri.is_empty() {
            button(
                dc,
                CX + CW - 92,
                y + 8,
                80,
                28,
                "Open",
                K::Soft,
                Act::OpenCheck(k),
            );
        }
        y += 50;
    }
    y = section(dc, y + 4, "Storage (seek penalty as reported by the drive)");
    for dv in &i.drives {
        card(dc, CX, y, CW, 46);
        let kind = match dv.seek {
            Some(true) => "seek penalty reported (HDD-like)",
            Some(false) => "no seek penalty (SSD-like)",
            None => "type not reported",
        };
        dt(
            dc,
            CX + 14,
            y + 2,
            300,
            22,
            &format!(
                "{}:  {:.0} of {:.0} GB free",
                dv.letter,
                dv.free as f64 / 1073741824.0,
                dv.total as f64 / 1073741824.0
            ),
            PLUM,
            F_BOLD,
            4,
        );
        dt(dc, CX + 320, y + 2, 384, 22, kind, MUTE, F_SMALL, 2 | 4);
        let pct = if dv.total > 0 {
            100 - (dv.free * 100 / dv.total) as i32
        } else {
            0
        };
        rrect(dc, CX + 14, y + 30, 300, 6, 3, Some(LINE), None);
        rrect(
            dc,
            CX + 14,
            y + 30,
            (pct * 3).max(6),
            6,
            3,
            Some(if pct > 90 { HAT } else { HAIR }),
            None,
        );
        let holds = format!(
            "{}{}",
            if dv.pagefile { "pagefile · " } else { "" },
            if dv.holds.is_empty() {
                "no listed games".to_string()
            } else {
                dv.holds.join(", ")
            }
        );
        dt(dc, CX + 330, y + 24, 374, 18, &holds, MUTE, F_TINY, 2 | 4);
        y += 52;
    }
    y = section(dc, y + 4, "Commit & pagefile");
    y += para(dc, CX + 4, y, CW - 8, &format!("{}\nPagefile: {}\nKeep Windows' system-managed pagefile. Never disable it: it backs the commit limit and crash dumps.", i.commit, i.pagefile), PLUM, F_SMALL) + 6;
    for a in &i.advice {
        y += para(dc, CX + 4, y, CW - 8, &format!("• {}", a), AMBER, F_SMALL) + 4;
    }
    y
}

pub unsafe fn safety(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let mut y = y0;
    let rows: [(&str, &str, &str, K, Act); 6] = [
        (
            "Restore point",
            "Windows' own snapshot. Your System Protection settings are not changed.",
            "Create",
            K::Soft,
            Act::RestorePoint,
        ),
        (
            "System Restore",
            "Roll Windows back to a restore point.",
            "Open",
            K::Soft,
            Act::OpenRestore,
        ),
        (
            "Export report",
            "System, settings, changes, sessions and crash events. Paths redacted.",
            "Export",
            K::Soft,
            Act::Export,
        ),
        (
            "Self-test",
            "Checks the undo engine on a scratch registry key (types, conflicts, crash recovery).",
            "Run",
            K::Soft,
            Act::SelfTest,
        ),
        (
            "Log folder",
            "log.txt, sessions, incidents, journal. All local.",
            "Open",
            K::Soft,
            Act::OpenLog,
        ),
        (
            "Privileged mode",
            if s.elevated {
                "Running as administrator: standby purge and admin actions need no prompt."
            } else {
                "Standard mode: admin actions ask once each. Restart elevated for automatic standby purge."
            },
            if s.elevated { "Active" } else { "Restart" },
            K::Soft,
            Act::RunAsAdmin,
        ),
    ];
    for (t, ds, lbl, k, a) in rows {
        card(dc, CX, y, CW, 52);
        dt(dc, CX + 14, y + 4, 540, 24, t, PLUM, F_BOLD, 4);
        dt(dc, CX + 14, y + 28, 560, 20, ds, MUTE, F_TINY, 4);
        button(dc, CX + CW - 132, y + 10, 120, 32, lbl, k, a);
        y += 58;
    }
    y = section(
        dc,
        y + 6,
        &format!(
            "Changes Boostopia owns: {} active, {} conflict(s)",
            s.jv.active, s.jv.conflicts
        ),
    );
    button(
        dc,
        CX,
        y,
        170,
        32,
        "Undo everything",
        K::Danger,
        Act::UndoAll,
    );
    if s.jv.conflicts > 0 {
        button(
            dc,
            CX + 180,
            y,
            180,
            32,
            "Forget conflicts",
            K::Soft,
            Act::ForgetConflicts,
        );
    }
    y += 40;
    y += para(dc, CX + 4, y, CW - 8, "Each line was recorded before it happened. Undo restores the exact old value only if it still holds what Boostopia wrote; if you changed it since, it is reported as a conflict and left alone.", MUTE, F_SMALL) + 6;
    if s.jv.rows.is_empty() {
        dt(
            dc,
            CX + 4,
            y,
            CW,
            22,
            "Nothing to undo - Boostopia has not changed anything.",
            OK,
            F_SMALL,
            4,
        );
        y += 28;
    }
    for (g, d, conflict) in s.jv.rows.iter().take(30) {
        dt(dc, CX + 4, y, 130, 20, g, MUTE, F_TINY, 4);
        dt(
            dc,
            CX + 138,
            y,
            CW - 142,
            20,
            &format!(
                "{}{}",
                d,
                if *conflict {
                    "   [conflict - left alone]"
                } else {
                    ""
                }
            ),
            if *conflict { HAT } else { PLUM },
            F_SMALL,
            4,
        );
        y += 22;
    }
    y
}

pub unsafe fn options(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let tabs = ["INTERFACE", "SOUND", "MOTION", "MASCOT", "BEHAVIOR", "CUSTOMIZE"];
    chips(dc, CX, y0, 112, &tabs, s.settings_tab, Act::SettingsTab);
    let mut y = y0 + 42;

    match s.settings_tab.min(5) {
        0 => {
            y = section(dc, y, "Console layout");
            card(dc, CX, y, CW, 112);
            dt(dc, CX + 16, y + 12, CW - 180, 24, "Sharp by design.", PLUM, F_TITLE, 4);
            para(dc, CX + 16, y + 42, CW - 190,
                "Ink-black surfaces, paper-white typography, signal red for focus and applied states, and angular cuts used with restraint.",
                MUTE, F_SMALL);
            slant_panel(dc, CX + CW - 142, y + 13, 120, 86, 15, Some(BG), Some(BORDER_SUBTLE));
            draw_mascot(dc, CX + CW - 126, y + 20, 72);
            dt(dc, CX + CW - 146, y + 77, 126, 18, "LUNAR / LOCAL", HAT, F_TINY, 5);
            y += 124;
            y = trow(dc, y, cfg(3) == 1, "Show Boostopia mascot",
                "Keep the supplied character artwork in the brand and Overview layout.", Act::Mascot);
            y = section(dc, y, "Navigation and accessibility");
            card(dc, CX, y, CW, 58);
            dt(dc, CX + 14, y + 6, 300, 20, "Keyboard and controller focus", PLUM, F_BOLD, 4);
            dt(dc, CX + 14, y + 29, CW - 28, 18,
                "Visible focus is enabled for mouse, keyboard, and connected XInput navigation.", MUTE, F_TINY, 4);
            dt(dc, CX + CW - 76, y + 15, 54, 24, "ON", OK, F_BOLD, 5);
            y += 72;
        }
        1 => {
            y = section(dc, y, "Interface sound");
            card(dc, CX, y, CW, 106);
            dt(dc, CX + 14, y + 9, CW - 28, 22, "Original synthesized interface feedback", PLUM, F_MID, 4);
            para(dc, CX + 14, y + 37, CW - 28,
                "Short transient sounds for navigation, drawer movement, selection and confirmation. No soundtrack or game audio is bundled.",
                MUTE, F_SMALL);
            y += 118;
            y = section(dc, y, "Sound profile");
            chips(dc, CX + 4, y, 110, &["Off", "Pop", "Click", "Chime"], cfg(1), Act::Sound);
            y += 42;
            y = section(dc, y, "Sound palette");
            for (label, detail, tone) in [
                ("Focus tick", "Directional movement", "SOFT"),
                ("Phantom slash", "Major page changes", "SWEEP / IMPACT"),
                ("Confirm", "Selection and apply actions", "THREE NOTE"),
            ] {
                card(dc, CX, y, CW, 42);
                dt(dc, CX + 14, y + 2, 260, 19, label, PLUM, F_BOLD, 4);
                dt(dc, CX + 14, y + 22, 420, 16, detail, MUTE, F_TINY, 4);
                dt(dc, CX + CW - 180, y + 8, 162, 24, tone, HAT, F_TINY, 2 | 4);
                y += 48;
            }
        }
        2 => {
            y = section(dc, y, "Motion profile");
            card(dc, CX, y, CW, 76);
            dt(dc, CX + 14, y + 8, CW - 28, 22, "Control the pace of the Redline interface.", PLUM, F_MID, 4);
            para(dc, CX + 14, y + 36, CW - 28,
                "Changes drawer travel, page entrances and Phantom graphic transitions immediately. Reduced motion takes precedence.",
                MUTE, F_SMALL);
            y += 88;
            chips(dc, CX + 4, y, 126, &["Cinematic", "Balanced", "Snappy"],
                s.motion_style.min(2), Act::MotionStyle);
            y += 42;
            y = trow(dc, y, s.reduced_motion, "Reduced motion",
                "Disables nonessential movement and transition timing.", Act::ReducedMotion);
            y = section(dc, y, "Active timing");
            let ms = boostopia::core::presentation::transition_ms(s.motion_style, s.reduced_motion);
            card(dc, CX, y, CW, 60);
            dt(dc, CX + 14, y + 8, 220, 22, "PAGE TRANSITION", HAT, F_TINY, 4);
            dt(dc, CX + 14, y + 29, 220, 22, &format!("{} ms", ms), PLUM, F_TITLE, 4);
            dt(dc, CX + 260, y + 17, CW - 280, 24,
                if s.reduced_motion { "Accessibility preference is active." }
                else if s.motion_style == 0 { "Expressive movement / cinematic." }
                else if s.motion_style == 2 { "Quick response / minimal travel." }
                else { "Balanced movement / composed." },
                MUTE, F_SMALL, 4);
            y += 74;
        }
        3 => {
            y = section(dc, y, "Mascot / personality");
            card(dc, CX, y, CW, 138);
            slant_panel(dc, CX + 14, y + 12, 118, 112, 16, Some(BG), Some(BORDER_SUBTLE));
            draw_mascot(dc, CX + 28, y + 20, 88);
            dt(dc, CX + 150, y + 12, CW - 170, 22,
                &s.welcome_greeting, PLUM, F_TITLE, 4);
            para(dc, CX + 150, y + 44, CW - 170, &s.welcome_detail, MUTE, F_SMALL);
            dt(dc, CX + 150, y + 102, CW - 170, 18,
                "LOCAL MESSAGE / NO NETWORK REQUEST", HAT, F_TINY, 4);
            y += 150;
            button(dc, CX + 4, y, 190, 34, "PREVIEW A GREETING", K::Fill, Act::GreetingNext);
            y += 44;
            y = trow(dc, y, cfg(3) == 1, "Show mascot artwork",
                "The character appears in the Overview and its native profile surfaces.", Act::Mascot);
            y = section(dc, y, "Launch presentation");
            card(dc, CX, y, CW, 72);
            dt(dc, CX + 14, y + 8, CW - 28, 20, "Paired launch messages", PLUM, F_BOLD, 4);
            para(dc, CX + 14, y + 32, CW - 28,
                "A greeting and supporting line are selected together at startup. Preview a new pair above without restarting Boostopia.",
                MUTE, F_SMALL);
            y += 84;
        }
        4 => {
            y = section(dc, y, "Game-session behavior");
            for (i, o) in OPTS.iter().enumerate() {
                y = trow(dc, y, opt(i), o.2, o.3, Act::Opt(i));
            }
            y = section(dc, y + 6, "Start with Windows");
            chips(dc, CX + 4, y, 150, &["Off", "Normal (no admin)", "Privileged"],
                s.task_mode as usize, |i| Act::Startup(i as u8));
            y += 38;
            y += para(dc, CX + 4, y, CW - 8,
                "Normal runs hidden in the tray as you. Privileged registers an elevated logon task (one admin prompt now) so automatic standby purge and Windows Search pausing work without prompts.",
                MUTE, F_SMALL);
            y += 10;
        }
        _ => {
            y = section(dc, y, "Appearance / customization");
            card(dc, CX, y, CW, 112);
            dt(dc, CX + 14, y + 10, CW - 28, 24, "Make the interface yours.", PLUM, F_TITLE, 4);
            para(dc, CX + 14, y + 43, CW - 28,
                "Accent color, seasonal editions, typography, density, motion style and window sizing live in the dedicated Appearance workspace.",
                MUTE, F_SMALL);
            y += 124;
            button(dc, CX + 4, y, 218, 36, "OPEN APPEARANCE", K::Fill, Act::Tab(10));
            y += 52;
            y = section(dc, y, "Local preferences");
            dt(dc, CX + 4, y, CW - 8, 20,
                &format!("Theme mode: {}   ·   Accent: {}",
                    ["Light", "Dark", "Follow system"][s.theme_mode.min(2)],
                    boostopia::core::theme::hex_rgb(design_tokens().accent)),
                MUTE, F_SMALL, 4);
            y += 28;
        }
    }
    y
}

pub unsafe fn style(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let mut y = section(dc, y0, "Appearance");
    dt(
        dc,
        CX + 4,
        y,
        CW - 8,
        20,
        "Design tokens keep readability and meaning stable while you customize the surface.",
        MUTE,
        F_SMALL,
        4,
    );
    y += 26;
    let t = design_tokens();
    card(dc, CX, y, CW, 154);
    dt(
        dc,
        CX + 14,
        y + 10,
        240,
        22,
        "Live preview",
        t.ink,
        F_MID,
        4,
    );
    dt(
        dc,
        CX + 14,
        y + 36,
        250,
        18,
        &format!(
            "{} · {}",
            ["Light", "Dark", "Follow system"][s.theme_mode.min(2)],
            boostopia::core::theme::hex_rgb(t.accent)
        ),
        t.mute,
        F_TINY,
        4,
    );
    rrect(dc, CX + 14, y + 66, 180, 68, 8, Some(t.bg), Some(t.line));
    rrect(dc, CX + 204, y + 66, 180, 68, 8, Some(t.card), Some(t.line));
    dt(dc, CX + 26, y + 74, 150, 18, "Surface", t.ink, F_SMALL, 4);
    dt(
        dc,
        CX + 26,
        y + 98,
        150,
        18,
        "Readable text",
        t.mute,
        F_TINY,
        4,
    );
    rrect(dc, CX + 216, y + 74, 78, 24, 6, Some(t.accent), None);
    dt(
        dc,
        CX + 216,
        y + 74,
        78,
        24,
        "Accent",
        t.accent_text,
        F_TINY,
        5,
    );
    rrect(dc, CX + 302, y + 74, 70, 24, 6, Some(t.accent_soft), None);
    dt(dc, CX + 302, y + 74, 70, 24, "Button", t.ink, F_TINY, 5);
    for (i, (label, color)) in [
        ("Success", t.success),
        ("Warning", t.warning),
        ("Error", t.error),
    ]
    .iter()
    .enumerate()
    {
        rrect(
            dc,
            CX + 216 + i as i32 * 76,
            y + 108,
            68,
            18,
            9,
            Some(*color),
            None,
        );
        dt(
            dc,
            CX + 216 + i as i32 * 76,
            y + 108,
            68,
            18,
            label,
            WHITE,
            F_TINY,
            5,
        );
    }
    y += 166;
    chips(
        dc,
        CX + 4,
        y,
        150,
        &["Light", "Dark", "Follow system"],
        s.theme_mode,
        Act::ThemeMode,
    );
    y += 42;
    y = section(dc, y, "Accent");
    chips(
        dc,
        CX + 4,
        y,
        96,
        &[
            "Discord",
            "GitHub",
            "Reddit",
            "Monochrome",
            "Ocean",
            "Custom",
            "Reisen",
            "Seasonal",
        ],
        s.accent,
        Act::Accent,
    );
    y += 38;
    y = section(dc, y, "Seasonal editions");
    let season_selected = if s.accent == 7 { s.season_override as usize } else { 0 };
    chips(
        dc, CX + 4, y, 108,
        &["Follow calendar", "Redline", "Christmas", "Halloween", "Harvest"],
        season_selected,
        |i| if i == 0 { Act::FollowCalendar } else { Act::Season(i) },
    );
    y += 36;
    dt(
        dc, CX + 4, y, CW - 8, 18,
        "Automatic mode uses the local Windows date. Manual editions stay active until Follow Calendar is selected.",
        MUTE, F_TINY, 4,
    );
    y += 24;
    chips(
        dc, CX + 4, y, 150,
        &["United States", "Canada"],
        s.season_region as usize,
        Act::SeasonRegion,
    );
    y += 40;
    card(dc, CX, y, CW, 54);
    dt(
        dc,
        CX + 14,
        y + 5,
        260,
        20,
        "Custom HEX accent",
        PLUM,
        F_BOLD,
        4,
    );
    dt(
        dc,
        CX + 14,
        y + 27,
        360,
        18,
        &format!(
            "Current value: {}",
            boostopia::core::theme::hex_rgb(s.custom_accent)
        ),
        MUTE,
        F_TINY,
        4,
    );
    button(
        dc,
        CX + CW - 132,
        y + 11,
        120,
        32,
        "Edit HEX…",
        K::Soft,
        Act::CustomAccent,
    );
    y += 66;
    y = section(dc, y, "Comfort");
    chips(
        dc,
        CX + 4,
        y,
        120,
        &["Comfortable", "Compact"],
        s.density,
        |i| Act::Density(i),
    );
    y += 42;
    y = section(dc, y, "Typography");
    chips(dc, CX + 4, y, 104, &["Modern", "Condensed", "Mono", "Serif"], s.font_style, Act::FontStyle);
    y += 38;
    y = section(dc, y, "Motion style");
    chips(dc, CX + 4, y, 112, &["Cinematic", "Balanced", "Snappy"], s.motion_style.min(2), Act::MotionStyle);
    y += 38;
    y = trow(dc, y, s.reduced_motion, "Reduced motion", "Disables nonessential movement and transition effects.", Act::ReducedMotion);
    y = section(dc, y, "Click sounds");
    chips(
        dc,
        CX + 4,
        y,
        110,
        &["Off", "Pop", "Click", "Chime"],
        cfg(1),
        Act::Sound,
    );
    y += 44;
    y = section(dc, y, "Window size");
    chips(
        dc,
        CX + 4,
        y,
        110,
        &["Normal", "Large", "Larger"],
        cfg(2),
        Act::Size,
    );
    y += 44;
    y = trow(
        dc,
        y,
        cfg(3) == 1,
        "Show Reisen in the Overview banner",
        "Keep the character artwork on the Overview hero only.",
        Act::Mascot,
    );
    y = trow(
        dc,
        y,
        false,
        "Show the welcome guide again",
        "Three quick steps: games, Auto-Clean, startup.",
        Act::Welcome,
    );
    y
}

pub unsafe fn welcome(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let mut y = y0;
    y += para(dc, CX + 4, y, CW - 8, "Boostopia watches your games, explains stutters with evidence, and only changes Windows when you say so - every change can be undone exactly. Three quick steps:", PLUM, F_BODY) + 10;
    card(dc, CX, y, CW, 96);
    dt(
        dc,
        CX + 14,
        y + 8,
        CW,
        24,
        &format!("1 · Add your games ({} listed)", s.games.len()),
        PLUM,
        F_MID,
        4,
    );
    button(
        dc,
        CX + 14,
        y + 46,
        170,
        34,
        "Scan libraries",
        K::Fill,
        Act::ScanGames,
    );
    button(
        dc,
        CX + 194,
        y + 46,
        150,
        34,
        "Add .exe…",
        K::Soft,
        Act::AddGame,
    );
    button(
        dc,
        CX + 354,
        y + 46,
        170,
        34,
        "Pick running…",
        K::Soft,
        Act::PickRunning,
    );
    y += 108;
    card(dc, CX, y, CW, 120);
    dt(
        dc,
        CX + 14,
        y + 8,
        CW,
        24,
        "2 · Smart Auto-Clean",
        PLUM,
        F_MID,
        4,
    );
    dt(dc, CX + 14, y + 36, CW - 28, 20, "Off is fine for most PCs. Gentle = acts on sustained low memory only. Gamer = gentle standby purge during games.", MUTE, F_SMALL, 4);
    let sel = if !s.ac.enabled {
        0
    } else if s.ac.game_mode == boostopia::core::autoclean::GameMode::InGameStandbyOnly {
        2
    } else {
        1
    };
    chips(
        dc,
        CX + 14,
        y + 72,
        120,
        &["Off", "Gentle", "Gamer"],
        sel,
        |i| {
            if i == 0 {
                Act::AcToggle(100)
            } else {
                Act::AcPreset(i as u8)
            }
        },
    );
    y += 132;
    card(dc, CX, y, CW, 96);
    dt(
        dc,
        CX + 14,
        y + 8,
        CW,
        24,
        "3 · Start with Windows",
        PLUM,
        F_MID,
        4,
    );
    chips(
        dc,
        CX + 14,
        y + 46,
        150,
        &["Off", "Normal (no admin)", "Privileged"],
        s.task_mode as usize,
        |i| Act::Startup(i as u8),
    );
    y += 112;
    button(
        dc,
        CX + CW - 180,
        y,
        180,
        40,
        "Done - let's go",
        K::Hat,
        Act::WelcomeDone,
    );
    y + 50
}
