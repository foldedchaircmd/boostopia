//! Clean (Smart Auto-Clean + Disk Cleanup), Tweaks and Startup pages.
use crate::app::*;
use crate::exec::{SECTIONS, TWEAKS, tweak_admin};
use crate::ui::*;
use boostopia::core::autoclean::{GameMode, Standby};
use boostopia::core::cleanup::{self, fmt_bytes};
use boostopia::core::parse::redact;
use windows_sys::Win32::Graphics::Gdi::HDC;

pub const INTERVALS: [u32; 5] = [0, 15, 30, 60, 120];

unsafe fn trig_row(dc: HDC, y: i32, on: bool, tog: u8, label: &str) {
    toggle(dc, CX + 14, y + 4, on);
    dt(dc, CX + 62, y, 250, 30, label, PLUM, F_BODY, 4);
    hit(CX + 6, y, 300, 30, Act::AcToggle(tog));
}

pub unsafe fn clean(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let c = s.ac.clone();
    let mut y = y0;
    // header card
    card(dc, CX, y, CW, 76);
    toggle(dc, CX + 14, y + 14, c.enabled);
    dt(dc, CX + 62, y + 8, 300, 26, "Smart Auto-Clean", PLUM, F_MID, 4);
    hit(CX + 6, y + 4, 330, 36, Act::AcToggle(0));
    dt(dc, CX + 356, y + 10, 90, 24, "Presets:", MUTE, F_SMALL, 2 | 4);
    chips(dc, CX + 452, y + 8, 80, &["Gentle", "Gamer"], 9, |i| Act::AcPreset(i as u8 + 1));
    button(dc, CX + 624, y + 8, 80, 28, "Run now", K::Fill, Act::AcRunNow);
    let status = if !c.enabled { "Off. Nothing runs automatically. Windows already manages memory well; turn this on if you see real low-memory stutter.".to_string() }
                 else if s.ac_running { "Cleaning now…".into() }
                 else if !s.acs.waiting.is_empty() { format!("Armed - {}", s.acs.waiting) }
                 else { "Armed - all triggers quiet.".into() };
    dt(dc, CX + 14, y + 46, CW - 28, 22, &status, MUTE, F_SMALL, 4);
    y += 88;
    y = section(dc, y, "Triggers (must hold for the sustain time)");
    trig_row(dc, y, c.avail_on, 1, "Available RAM below");
    stepper(dc, CX + 330, y + 1, &format!("{} MB", c.avail_mb), Act::AcStep(0, -1), Act::AcStep(0, 1));
    y += 36;
    trig_row(dc, y, c.commit_on, 2, "Commit charge above");
    stepper(dc, CX + 330, y + 1, &format!("{} %", c.commit_pct), Act::AcStep(1, -1), Act::AcStep(1, 1));
    y += 36;
    trig_row(dc, y, c.standby_on, 3, "Standby cache at least");
    stepper(dc, CX + 330, y + 1, &format!("{} MB", c.standby_mb), Act::AcStep(2, -1), Act::AcStep(2, 1));
    dt(dc, CX + 474, y, 90, 30, "and free <", MUTE, F_SMALL, 5);
    stepper(dc, CX + 566, y + 1, &format!("{} MB", c.standby_free_mb), Act::AcStep(3, -1), Act::AcStep(3, 1));
    y += 36;
    trig_row(dc, y, c.on_game_exit, 4, "When a game closes");
    y += 36;
    dt(dc, CX + 14, y, 140, 30, "Timer", PLUM, F_BODY, 4);
    let isel = INTERVALS.iter().position(|v| *v == c.interval_min).unwrap_or(0);
    chips(dc, CX + 160, y + 1, 70, &["Off", "15 min", "30 min", "60 min", "2 h"], isel, |i| Act::AcInterval(i as u8));
    y += 40;
    dt(dc, CX + 14, y, 140, 30, "Sustain", PLUM, F_BODY, 4);
    stepper(dc, CX + 160, y + 1, &format!("{} s", c.sustain_s), Act::AcStep(4, -1), Act::AcStep(4, 1));
    dt(dc, CX + 330, y, 120, 30, "Cooldown", PLUM, F_BODY, 4);
    stepper(dc, CX + 430, y + 1, &format!("{} min", c.cooldown_min), Act::AcStep(5, -1), Act::AcStep(5, 1));
    dt(dc, CX + 574, y, 140, 30, "(x2 if a run frees little)", MUTE, F_TINY, 4);
    y += 36;
    trig_row(dc, y, c.need_hardfaults, 5, "Also require hard-fault reads ≥");
    stepper(dc, CX + 330, y + 1, &format!("{} /s", c.hardfault_rate), Act::AcStep(6, -1), Act::AcStep(6, 1));
    dt(dc, CX + 474, y, 240, 30, "= real paging, not just a number", MUTE, F_TINY, 4);
    y += 42;
    y = section(dc, y, "While a game is running");
    let gm = c.game_mode.to_u32() as usize;
    chips(dc, CX + 4, y, 170, &["Run anyway", "Pause (default)", "Standby purge only"], gm, |i| Act::AcMode(i as u8));
    y += 34;
    let gtxt = match c.game_mode { GameMode::Always => "Runs the chosen actions even mid-game (trim can cause stutter later).", GameMode::PauseInGame => "Never touches memory while you play; catches up when you stop.", GameMode::InGameStandbyOnly => "Only during games, only the gentle standby purge (ISLC-style). Nothing outside games." };
    dt(dc, CX + 4, y, CW, 20, gtxt, MUTE, F_SMALL, 4);
    y += 28;
    y = section(dc, y, "Actions");
    dt(dc, CX + 14, y, 140, 30, "Standby purge", PLUM, F_BODY, 4);
    chips(dc, CX + 160, y + 1, 110, &["Off", "Low priority", "Whole list"], c.standby.to_u32() as usize, |i| Act::AcStandby(i as u8));
    if !s.elevated && c.standby != Standby::Off { dt(dc, CX + 518, y, 196, 30, "auto needs Privileged mode", AMBER, F_TINY, 4); }
    y += 36;
    let acts: [(bool, u8, &str, &str); 5] = [
        (c.trim, 6, "Trim background apps", "Skips the game, foreground, voice/audio/streaming apps and your exclusions."),
        (c.temp, 7, "Clear old temp files", "Only files older than 24 h in your temp folder."),
        (c.bin, 8, "Empty Recycle Bin", "Permanent. Off unless you never use the bin as a safety net."),
        (c.dns, 9, "Flush DNS cache", "Harmless; helps after network changes."),
        (c.notify, 10, "Notify with what was actually freed", "Tray balloon with before/after numbers."),
    ];
    for (on, id, t, dsc) in acts { y = trow(dc, y, on, t, dsc, Act::AcToggle(id)); }
    y += 4;
    y = section(dc, y, "Never trim these (besides built-in protection)");
    let mut x = CX + 4;
    for (i, e) in s.excl.iter().enumerate() {
        let wd = 26 + e.chars().count() as i32 * 7;
        if x + wd > CX + CW - 150 { x = CX + 4; y += 30; }
        rrect(dc, x, y, wd, 24, 12, Some(HAIR_T), Some(LINE));
        dt(dc, x + 8, y, wd - 22, 24, e, PLUM, F_SMALL, 4);
        dt(dc, x + wd - 18, y, 14, 24, "×", HAT, F_SMALL, 4);
        hit(x, y, wd, 24, Act::AcRemoveExcl(i));
        x += wd + 6;
    }
    button(dc, CX + CW - 140, y - 2, 140, 28, "Add running app…", K::Soft, Act::AcAddExcl);
    y += 36;
    y = section(dc, y, "History");
    if s.ac_hist.is_empty() { dt(dc, CX + 4, y, CW, 20, "No runs yet. Every run is logged with before/after numbers (autoclean.csv).", MUTE, F_SMALL, 4); y += 26; }
    for r in s.ac_hist.iter().rev().take(5) {
        dt(dc, CX + 4, y, 150, 20, &r.when, MUTE, F_SMALL, 4);
        dt(dc, CX + 154, y, CW - 158, 20, &format!("{} - {}", r.trigger, r.result), PLUM, F_SMALL, 4);
        y += 22;
    }
    y += 12;
    // disk cleanup
    y = section(dc, y, "Disk Cleanup");
    button(dc, CX + 4, y, 150, 30, if s.clean_busy { "Working…" } else { "Scan sizes" }, K::Soft, Act::CleanScan);
    let total: u64 = s.clean.iter().filter(|c| s.clean_sel.contains(&c.0)).map(|c| c.1).sum();
    button(dc, CX + CW - 210, y, 210, 30, &format!("Clean selected ({})", fmt_bytes(total)), K::Danger, Act::CleanGo);
    y += 40;
    for (i, c) in cleanup::CATS.iter().enumerate() {
        let on = s.clean_sel.iter().any(|x| x == c.id);
        card(dc, CX, y, CW, 48);
        toggle(dc, CX + 12, y + 13, on);
        dt(dc, CX + 62, y + 3, 380, 22, c.name, PLUM, F_BOLD, 4);
        dt(dc, CX + 62, y + 25, 520, 18, c.note, MUTE, F_TINY, 4);
        let size = s.clean.iter().find(|x| x.0 == c.id).map(|x| format!("{} · {} files", fmt_bytes(x.1), x.2)).unwrap_or_else(|| "-".into());
        dt(dc, CX + 450, y + 3, 252, 22, &size, PLUM, F_SMALL, 2 | 4);
        let mut bx = CX + 600;
        if c.admin { bx += badge(dc, bx, y + 26, "admin", AMBER); }
        if c.opt_in { badge(dc, bx, y + 26, "opt-in", MUTE); }
        hit(CX, y, CW, 48, Act::CleanSel(i));
        y += 54;
    }
    if !s.clean_msg.is_empty() { y += para(dc, CX + 4, y, CW - 8, &s.clean_msg, OK, F_SMALL) + 6; }
    y
}

pub unsafe fn tweaks(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let mut y = y0;
    button(dc, CX, y, 186, 32, "Apply recommended", K::Fill, Act::ApplyRec);
    button(dc, CX + 196, y, 160, 32, "Undo everything", K::Soft, Act::UndoAll);
    if s.busy > 0 { dt(dc, CX + 370, y, 200, 32, "Working…", AMBER, F_SMALL, 4); }
    rrect(dc, CX + 580, y + 11, 10, 10, 5, Some(HAIR_D), None);
    dt(dc, CX + 596, y, 120, 32, "recommended", MUTE, F_SMALL, 4);
    y += 40;
    y += para(dc, CX + 4, y, CW - 8, "A switch is ON only when Boostopia made that change (journaled, exact undo). 'already set' = it was like that before; Boostopia leaves it alone. No tweak here is a guaranteed FPS gain - measure with Black Box.", MUTE, F_SMALL) + 6;
    for sec in SECTIONS {
        y = section(dc, y + 4, sec);
        for (i, t) in TWEAKS.iter().enumerate().filter(|(_, t)| t.section == sec) {
            let v = s.tw.get(i).copied().unwrap_or_default();
            card(dc, CX, y, CW, 48);
            if hot(CX, y, CW, 48) { rrect(dc, CX, y, CW, 48, 10, Some(HAIR_T), Some(LINE)); }
            toggle(dc, CX + 12, y + 13, v.owned);
            if t.rec { rrect(dc, CX + 56, y + 10, 8, 8, 4, Some(HAIR_D), None); }
            dt(dc, CX + 70, y + 3, 400, 22, t.name, PLUM, F_BOLD, 4);
            dt(dc, CX + 70, y + 25, 560, 18, t.desc, MUTE, F_TINY, 4);
            let mut bx = CX + CW - 8;
            let mut b = |txt: &str, c: u32| { let wd = 12 + txt.chars().count() as i32 * 6; bx -= wd + 6; badge(dc, bx, y + 4, txt, c); };
            if v.conflicts > 0 { b("conflict", HAT); }
            if v.already && !v.owned { b("already set", OK); }
            if t.reboot { b("reboot", MUTE); }
            if tweak_admin(t) { b("admin", AMBER); }
            hit(CX, y, CW, 48, Act::Tw(i));
            y += 54;
        }
    }
    y
}

pub unsafe fn startup(dc: HDC, y0: i32) -> i32 {
    let s = st();
    let mut y = y0;
    button(dc, CX, y, 120, 32, "Refresh", K::Soft, Act::StartupLoad);
    button(dc, CX + 130, y, 230, 32, "Windows Startup settings", K::Soft, Act::StartupSettings);
    y += 42;
    y += para(dc, CX + 4, y, CW - 8, "Turning an entry off uses the same switch as Task Manager (nothing is deleted) and is journaled, so you can turn it back exactly. No fake 'impact' ratings: the RAM shown is what that app uses right now.", MUTE, F_SMALL) + 8;
    if !s.startup_loaded { dt(dc, CX + 4, y, CW, 22, "Loading…", MUTE, F_SMALL, 4); return y + 30; }
    if s.startup.is_empty() { dt(dc, CX + 4, y, CW, 22, "No startup entries found.", MUTE, F_SMALL, 4); return y + 30; }
    let user = crate::win::user_name();
    for (i, it) in s.startup.iter().enumerate() {
        card(dc, CX, y, CW, 48);
        if hot(CX, y, CW, 48) { rrect(dc, CX, y, CW, 48, 10, Some(HAIR_T), Some(LINE)); }
        toggle(dc, CX + 12, y + 13, it.enabled);
        dt(dc, CX + 62, y + 3, 330, 22, &it.name, PLUM, F_BOLD, 4);
        dt(dc, CX + 62, y + 25, 470, 18, &format!("{} · {}", it.place, redact(&it.cmd, &user)), MUTE, F_TINY, 4);
        let ram = s.hogs.iter().find(|h| h.0 == it.exe).map(|h| format!("running · {} MB", h.1 / 1048576)).unwrap_or_else(|| "not running".into());
        dt(dc, CX + 540, y + 3, 164, 22, &ram, MUTE, F_SMALL, 2 | 4);
        let mut bx = CX + 560;
        if it.admin { bx += badge(dc, bx, y + 26, "admin", AMBER); }
        if it.owned { badge(dc, bx, y + 26, "changed", HAIR_D); }
        hit(CX, y, CW, 48, Act::StartupToggle(i));
        y += 54;
    }
    y
}
