#![windows_subsystem = "windows"]
//! Boostopia v1.0 - UI thread: window, tray, tick loop, actions. Heavy/slow work runs in worker.rs.
#[allow(dead_code)]
mod app;
mod exec;
mod pages_a;
mod pages_b;
mod pages_c;
mod ui;
mod wic;
#[allow(dead_code)]
mod win;
#[allow(dead_code)]
mod worker;

use app::*;
use boostopia::core::autoclean::{self, Cfg, GameMode, Plan, Standby, Trigger};
use boostopia::core::diag::{self, Sample};
use boostopia::core::gamegrid;
use boostopia::core::instance::{classify_mutex, MutexOutcome};
use boostopia::core::kv::Kv;
use boostopia::core::parse;
use boostopia::core::pulse::{Extras, HardwareFacts, Provenance, VolumeFacts};
use boostopia::core::collect::ReadStatus;
use boostopia::core::metric::MetricId;
use boostopia::core::profiles::{self, Game};
use boostopia::core::restore::{self, ProcessLiveness, RestoreHold};
use boostopia::core::shell;
use exec::{Cmd, TWEAKS};
use std::{fs, mem, ptr};
use ui::*;
use win::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use worker::{post, Job, Res};

pub const BG_LOWER: &[&str] = &["chrome.exe", "msedge.exe", "msedgewebview2.exe", "zephium.exe", "helium.exe", "firefox.exe", "brave.exe", "opera.exe", "steamwebhelper.exe", "onedrive.exe", "searchhost.exe", "widgets.exe", "epicwebhelper.exe"];
const BROWSERS: &[&str] = &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "zephium.exe", "helium.exe"];
const WM_TRAY: u32 = 0x400 + 1;
const HEX_EDIT: usize = 1001;
const HEX_ERROR: usize = 1002;
const HEX_OK: usize = 1003;
const HEX_CANCEL: usize = 1004;

struct HexDialogState { done: bool, accepted: bool, value: u32 }

unsafe extern "system" fn hex_dialog_proc(hw: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        0x0001 => {
            let cs = &*(lp as *const CREATESTRUCTW);
            SetWindowLongPtrW(hw, -21, cs.lpCreateParams as isize);
            let state = &mut *(cs.lpCreateParams as *mut HexDialogState);
            let edit = CreateWindowExW(0x00000200, w("EDIT").as_ptr(), w(&boostopia::core::theme::hex_rgb(state.value)).as_ptr(), 0x50010080, 24, 52, 252, 28, hw, HEX_EDIT as isize, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("STATIC").as_ptr(), w("Accent color (CSS format)").as_ptr(), 0x50000000, 24, 20, 252, 24, hw, 0, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("STATIC").as_ptr(), w("").as_ptr(), 0x50000000, 24, 86, 300, 24, hw, HEX_ERROR as isize, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("BUTTON").as_ptr(), w("OK").as_ptr(), 0x50010001, 118, 124, 76, 30, hw, HEX_OK as isize, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("BUTTON").as_ptr(), w("Cancel").as_ptr(), 0x50010000, 202, 124, 76, 30, hw, HEX_CANCEL as isize, GetModuleHandleW(ptr::null()), ptr::null());
            SetFocus(edit);
            SendMessageW(edit, 0x00B1, 0, -1);
            0
        }
        0x0111 => {
            let id = (wp & 0xFFFF) as usize;
            let state = &mut *((GetWindowLongPtrW(hw, -21)) as *mut HexDialogState);
            if id == HEX_CANCEL { state.done = true; DestroyWindow(hw); }
            else if id == HEX_OK {
                let edit = GetDlgItem(hw, HEX_EDIT as i32);
                let mut buf = [0u16; 64];
                let n = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
                let input = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                if let Some(value) = boostopia::core::theme::parse_hex(&input) { state.value = value; state.accepted = true; state.done = true; DestroyWindow(hw); }
                else { SetWindowTextW(GetDlgItem(hw, HEX_ERROR as i32), w("Invalid color. Use #RRGGBB.").as_ptr()); }
            }
            0
        }
        0x0010 => { let state = &mut *((GetWindowLongPtrW(hw, -21)) as *mut HexDialogState); state.done = true; DestroyWindow(hw); 0 }
        _ => DefWindowProcW(hw, m, wp, lp),
    }
}

unsafe fn custom_hex_dialog(initial: u32) -> Option<u32> {
    let class = w("BoostopiaHexDialog");
    let wc = WNDCLASSW { style: 0, lpfnWndProc: Some(hex_dialog_proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: GetModuleHandleW(ptr::null()), hIcon: 0, hCursor: LoadCursorW(0, 32512 as *const u16), hbrBackground: (COLOR_WINDOW + 1) as isize, lpszMenuName: ptr::null(), lpszClassName: class.as_ptr() };
    RegisterClassW(&wc);
    let mut state = HexDialogState { done: false, accepted: false, value: initial };
    let parent = st().hwnd;
    EnableWindow(parent, 0);
    let x = (GetSystemMetrics(0) - 320) / 2; let y = (GetSystemMetrics(1) - 210) / 2;
    let hw = CreateWindowExW(0x00000001, class.as_ptr(), w("Boostopia · Custom accent").as_ptr(), 0x00C80000, x, y, 320, 210, parent, 0, GetModuleHandleW(ptr::null()), &mut state as *mut _ as *const core::ffi::c_void);
    if hw == 0 { EnableWindow(parent, 1); return None; }
    ShowWindow(hw, 1); UpdateWindow(hw);
    let mut msg: MSG = mem::zeroed();
    while !state.done && GetMessageW(&mut msg, 0, 0, 0) > 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
    EnableWindow(parent, 1); SetForegroundWindow(parent);
    state.accepted.then_some(state.value)
}

#[repr(C)]
struct OfnW { l_struct_size: u32, hwnd_owner: isize, h_instance: isize, filter: *const u16, custom_filter: *mut u16, max_cust_filter: u32, filter_index: u32, file: *mut u16, max_file: u32, file_title: *mut u16, max_file_title: u32, initial_dir: *const u16, title: *const u16, flags: u32, file_offset: u16, file_extension: u16, def_ext: *const u16, cust_data: isize, hook: isize, template_name: *const u16, reserved_ptr: *mut core::ffi::c_void, reserved_dw: u32, flags_ex: u32 }
#[link(name = "comdlg32")]
extern "system" { fn GetOpenFileNameW(o: *mut OfnW) -> i32; }
#[link(name = "winmm")]
extern "system" { fn PlaySoundW(p: *const u8, h: isize, flags: u32) -> i32; }
const _: () = assert!(mem::size_of::<OfnW>() == 152);
static mut WAV: Vec<u8> = Vec::new();

// ---------------- small helpers ----------------
fn now_ms() -> u64 { unsafe { GetTickCount64() } }
fn say(m: impl Into<String>) { let s = st(); s.msg = m.into(); s.msg_until = now_ms() + 6000; redraw(); }
fn redraw() { unsafe { InvalidateRect(st().hwnd, ptr::null(), 0); } }
fn msgbox(m: &str) { unsafe { MessageBoxW(st().hwnd, w(m).as_ptr(), w("Boostopia").as_ptr(), 0x40); } }
fn confirm(m: &str) -> bool { unsafe { MessageBoxW(st().hwnd, w(m).as_ptr(), w("Boostopia").as_ptr(), 0x24) == 6 } }
fn settings_path() -> String { format!("{}\\settings.ini", data_dir()) }
fn games_path() -> String { format!("{}\\games.txt", data_dir()) }
fn save_kv() { let _ = fs::create_dir_all(data_dir()); let _ = atomic_write(&settings_path(), st().kv.text().as_bytes()); }
fn set(k: &str, v: &str) { st().kv.set(k, v); save_kv(); }
fn save_games() { let _ = fs::create_dir_all(data_dir()); let _ = atomic_write(&games_path(), profiles::text(&st().games).as_bytes()); }
fn save_ac() { let pairs = st().ac.to_pairs(); for (k, v) in pairs { st().kv.set(k, &v); } st().kv.set("ac_excl", &st().excl.join("|")); save_kv(); }
fn balloon(title: &str, msg: &str) {
    if !opt(O_NOTIFY) { return; }
    unsafe {
        let mut n: NOTIFYICONDATAW = mem::zeroed();
        n.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = st().hwnd; n.uID = 1; n.uFlags = 0x10; n.dwInfoFlags = 0x10;
        for (d, s) in [(&mut n.szInfoTitle[..], title), (&mut n.szInfo[..], msg)] { for (i, c) in s.encode_utf16().take(d.len() - 1).enumerate() { d[i] = c; } }
        Shell_NotifyIconW(1, &n);
    }
}
fn sfx(kind: usize) {
    let pack = cfg(1);
    if pack == 0 { return; }
    let notes: &[(f32, f32, f32)] = match kind { 0 => &[(620.0, 900.0, 45.0)], 1 => &[(520.0, 700.0, 45.0), (780.0, 1100.0, 65.0)], 2 => &[(800.0, 640.0, 45.0), (520.0, 380.0, 65.0)], _ => &[(523.0, 523.0, 70.0), (659.0, 659.0, 70.0), (784.0, 784.0, 70.0), (1046.0, 1046.0, 170.0)] };
    let (pitch, len) = match pack { 1 => (1.0, 1.0), 2 => (2.3, 0.35), _ => (1.5, 2.4) };
    let mut pcm: Vec<u8> = Vec::new();
    for &(a, b, ms) in notes {
        let n = (22.05 * ms * len) as usize;
        let mut ph = 0.0f32;
        for i in 0..n {
            let t = i as f32 / n as f32;
            ph += (a + (b - a) * t) * pitch * 6.2832 / 22050.0;
            let v = if pack == 3 { 0.7 * ph.sin() + 0.3 * (ph * 2.0).sin() } else { ph.sin() };
            pcm.extend_from_slice(&((v * (t * 25.0).min(1.0) * (1.0 - t) * (1.0 - t) * 8000.0) as i16).to_le_bytes());
        }
    }
    let n = pcm.len() as u32;
    let mut f = b"RIFF".to_vec();
    f.extend_from_slice(&(36 + n).to_le_bytes()); f.extend_from_slice(b"WAVEfmt ");
    for x in [16u32, 0x0001_0001, 22050, 44100, 0x0010_0002] { f.extend_from_slice(&x.to_le_bytes()); }
    f.extend_from_slice(b"data"); f.extend_from_slice(&n.to_le_bytes()); f.append(&mut pcm);
    #[allow(static_mut_refs)]
    unsafe { PlaySoundW(ptr::null(), 0, 0); WAV = f; PlaySoundW(WAV.as_ptr(), 0, 7); }
}
unsafe fn pick_file_in(title: &str, filter: &str, initial_dir: Option<&str>) -> Option<String> {
    let mut f = [0u16; 520];
    let filt: Vec<u16> = filter.encode_utf16().collect();
    let t = w(title);
    let initial = initial_dir.map(w);
    let mut o: OfnW = mem::zeroed();
    o.l_struct_size = 152;
    o.hwnd_owner = st().hwnd;
    o.filter = filt.as_ptr();
    o.filter_index = 1;
    o.file = f.as_mut_ptr();
    o.max_file = 520;
    o.title = t.as_ptr();
    o.initial_dir = initial.as_ref().map(|path| path.as_ptr()).unwrap_or(ptr::null());
    o.flags = 0x81808;
    if GetOpenFileNameW(&mut o) != 0 { Some(from_w(&f)) } else { None }
}
unsafe fn pick_file(title: &str, filter: &str) -> Option<String> {
    pick_file_in(title, filter, None)
}
/// Popup menu at the cursor; returns the chosen index.
unsafe fn menu(items: &[String]) -> Option<usize> {
    if items.is_empty() { return None; }
    let m = CreatePopupMenu();
    for (i, it) in items.iter().enumerate().take(40) { AppendMenuW(m, 0, 100 + i, w(it).as_ptr()); }
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let r = TrackPopupMenu(m, 0x100 | 0x80, pt.x, pt.y, 0, st().hwnd, ptr::null());
    DestroyMenu(m);
    if r >= 100 { Some(r as usize - 100) } else { None }
}
fn fg_pid() -> u32 { unsafe { let mut p = 0u32; GetWindowThreadProcessId(GetForegroundWindow(), &mut p); p } }
fn running_apps() -> Vec<(u32, String, String)> {
    let mut v: Vec<(u32, String, String)> = procs().into_iter().filter_map(|p| {
        let m = proc_mem(p.pid)?; if m.ws < 80 * 1048576 { return None; }
        let path = proc_path(p.pid)?; if path.to_lowercase().contains("\\windows\\") { return None; }
        Some((p.pid, p.name, path))
    }).collect();
    v.sort_by(|a, b| a.1.cmp(&b.1)); v.dedup_by(|a, b| a.1 == b.1); v
}

// ---------------- game sessions ----------------
fn find_game(ps: &[Proc]) -> Option<(u32, String, usize, u64)> {
    let s = st();
    let fg = if opt(O_FOCUS) { Some(fg_pid()) } else { None };
    for p in ps {
        if fg.is_some_and(|f| f != p.pid) { continue; }
        let lname = p.name.to_lowercase();
        if !s.games.iter().any(|g| g.auto && g.exe() == lname) { continue; }
        // Capture process creation time during detection; boost_start rechecks it before applying.
        let Some((created, _)) = proc_times(p.pid) else { continue; };
        if restore::blocks_pid(&s.restore_holds, p.pid, Some(created)) { continue; }
        let path = proc_path(p.pid);
        if let Some(i) = s.games.iter().position(|g| g.auto && g.matches(path.as_deref(), &lname)) {
            return Some((p.pid, path.unwrap_or(lname), i, created));
        }
    }
    None
}
fn persist_restore_holds() {
    let encoded = restore::encode_holds(&st().restore_holds);
    st().kv.set("restore_holds", &encoded);
    save_kv();
}
/// Remove a hold only after an explicit boost successfully starts for that process identity.
fn clear_restore_hold_for(hold: RestoreHold) {
    if restore::remove_hold(&mut st().restore_holds, hold) {
        persist_restore_holds();
    }
}
/// Prune holds only after confirmed exit or PID reuse. Unknown process state remains held.
fn refresh_restore_hold() {
    let holds = st().restore_holds.clone();
    if holds.is_empty() { return; }
    let mut kept = Vec::with_capacity(holds.len());
    for hold in holds {
        let (liveness, created) = match proc_alive(hold.pid) {
            Alive::No => (ProcessLiveness::Exited, None),
            Alive::Yes => (ProcessLiveness::Running, proc_times(hold.pid).map(|t| t.0)),
            Alive::Unknown => (ProcessLiveness::Unknown, proc_times(hold.pid).map(|t| t.0)),
        };
        let observed = restore::observe(hold.created, liveness, created);
        if let Some(hold) = hold.after_observation(observed) { kept.push(hold); }
    }
    if kept != st().restore_holds {
        st().restore_holds = kept;
        persist_restore_holds();
    }
}
fn boost_start(pid: u32, path: &str, gi: Option<usize>, expected_created: Option<u64>) -> Option<RestoreHold> {
    let s = st();
    if s.boosted { return None; }
    let Some((created, _)) = proc_times(pid) else { say("Could not open that process."); return None; };
    if expected_created.is_some_and(|expected| expected != created) {
        say("The game process changed during detection. Try Boost now again.");
        return None;
    }
    let g = gi.and_then(|i| s.games.get(i).cloned());
    s.boosted = true; s.gpid = pid; s.gcreated = created; s.gpath = path.to_string();
    s.gname = g.as_ref().map(|g| g.display()).unwrap_or_else(|| path.rsplit('\\').next().unwrap_or(path).trim_end_matches(".exe").to_string());
    s.started_ms = now_ms(); s.started_unix = unix_now(); s.ring.clear(); s.pulse.clear(); s.pulse_logged = 0; s.sess.clear(); s.sess_n = 0; s.incident = None; s.prev_gcpu = None; s.prev_io = None; s.warned = false;
    let pairs: Vec<(u32, u32)> = procs().iter().map(|p| (p.pid, p.ppid)).collect();
    s.game_tree = autoclean::descendants(pid, &pairs);
    // Volume identity (V12.1.2): the game file's final volume GUID must match exactly one drive letter's volume GUID; otherwise UNKNOWN.
    let drive: Option<char> = game_volume_letter(path);
    s.gdrive = drive;
    s.pdh = Pdh::open(drive);
    s.pulse_hw = std::sync::Arc::new(pulse_hw(drive));
    let g2 = g.clone().unwrap_or_else(|| Game::new(path, "", "manual"));
    post(Job::BoostStart(worker::BoostReq { pid, created, path: path.to_string(), above_normal: g2.above_normal || opt(O_PRIO), high_perf: g2.high_perf || opt(O_POWER), lower_bg: g2.lower_bg || opt(O_BG), pause_search: opt(O_SEARCH), game_tree: s.game_tree.clone() }));
    if opt(O_RECORD) {
        let dir = format!("{}\\sessions", data_dir());
        let _ = fs::create_dir_all(&dir);
        s.sess_path = format!("{}\\{}-{}.csv", dir, file_stamp(), profiles::normalize(&s.gname).replace(|c: char| !c.is_ascii_alphanumeric(), "_"));
        s.sess_buf = format!("{}\n", Sample::HEADER);
    }
    sfx(3);
    balloon("Game session started", &format!("{} - Black Box recording. Ctrl+Alt+B marks a lag.", s.gname));
    log(&format!("session start {}", path));
    Some(RestoreHold::new(pid, created))
}
fn boost_stop(reason: &str) {
    let s = st();
    if !s.boosted { return; }
    s.boosted = false;
    post(Job::BoostStop);
    flush_session();
    let sm = diag::summarize(&s.sess);
    let mins = (now_ms() - s.started_ms) as f64 / 60000.0;
    if opt(O_RECORD) && sm.samples > 10 {
        let o = |v: Option<f64>| v.map(|x| format!("{:.1}", x)).unwrap_or_default();
        let o0 = |v: Option<f64>| v.map(|x| format!("{:.0}", x)).unwrap_or_default();
        post(Job::SessionEnd { row: vec![file_stamp(), s.started_unix.to_string(), unix_now().to_string(), s.gname.clone(), format!("{:.1}", mins), sm.samples.to_string(), o(sm.cpu_avg), o(sm.game_cpu_p95), o0(sm.avail_p5), o0(sm.commit_peak), sm.priv_peak_mb.map(|x| x.to_string()).unwrap_or_default(), sm.ws_peak_mb.map(|x| x.to_string()).unwrap_or_default(), o(sm.page_reads_p95), o(sm.disk_ms_p95), o(sm.gpu_avg), s.sess_path.clone()] });
    }
    let na = |v: Option<f64>, u: &str| v.map(|x| format!("{:.0}{}", x, u)).unwrap_or_else(|| "n/a".into());
    s.last_session = format!("Last session: {} · {:.0} min · lowest available RAM {} · peak commit {}", s.gname, mins, na(sm.avail_p5, " MB"), na(sm.commit_peak, "%"));
    if let Some((r, m)) = boostopia::core::trend::private_mem_slope(&s.sess) { s.last_session += &format!(" · game private memory {:+.0} MB/h over {} min", r, m); }
    s.pdh = None; s.gpid = 0; s.game_tree.clear(); s.mark_at = None; s.pulse.clear(); s.gdrive = None;
    if s.closing == 0 && s.ac.enabled && s.ac.on_game_exit { if let Some(p) = autoclean::evaluate(&s.ac, &mut s.acs, &ac_sample(false, true)) { run_ac(p, false); } }
    log(&format!("session end ({}). {}", reason, s.last_session));
    say(format!("Session ended ({}). Changes are being restored.", reason));
}
fn flush_session() {
    let s = st();
    if s.sess_buf.is_empty() || s.sess_path.is_empty() { return; }
    post(Job::SessionAppend { path: s.sess_path.clone(), text: mem::take(&mut s.sess_buf) });
}
fn load_sessions() {
    let s = st();
    s.sessions_txt.clear();
    let t = fs::read_to_string(format!("{}\\sessions.csv", data_dir())).unwrap_or_default();
    for l in t.lines().skip(1).collect::<Vec<_>>().into_iter().rev().take(8) {
        let f = parse::csv_split(l);
        if f.len() < 15 { continue; }
        s.sessions_txt.push(format!("{}  {}  {} min · CPU avg {}% · game CPU p95 {}% · min avail {} MB · hard faults p95 {}/s · disk p95 {} ms", f[0].get(..13).unwrap_or(&f[0]), f[3], f[4], f[6], f[7], f[8], f[12], f[13]));
    }
}
fn session_windows() -> Vec<(i64, i64, String)> {
    let t = fs::read_to_string(format!("{}\\sessions.csv", data_dir())).unwrap_or_default();
    t.lines().skip(1).filter_map(|l| { let f = parse::csv_split(l); Some((f.get(1)?.parse().ok()?, f.get(2)?.parse().ok()?, f.get(3)?.clone())) }).collect()
}

// ---------------- sampling ----------------
fn ac_sample(gaming: bool, exited: bool) -> autoclean::Sample {
    let s = st();
    let _ = exited;
    autoclean::Sample { now_ms: now_ms(), avail_mb: s.avail_mb, commit_pct: s.commit.map(|c| (c.0 * 100.0 / c.1.max(0.1)) as u32), standby_mb: s.lists.map(|l| l.standby_mb), free_mb: s.lists.map(|l| l.free_mb), page_reads: s.pdh_idle.as_ref().or(s.pdh.as_ref()).and_then(|p| p.value(p.page_reads)), gaming }
}
fn run_ac(plan: Plan, manual: bool) {
    let s = st();
    if s.ac_running { return; }
    s.ac_running = true;
    post(Job::AutoClean { plan, game_tree: s.game_tree.clone(), fg: fg_pid(), excl: s.excl.clone(), manual });
}
fn manual_plan(standby: Standby, trim: bool, temp: bool) -> Plan {
    Plan { trigger: Trigger::Manual, standby, trim, temp, bin: false, dns: false, reason: "you asked".into(), in_game: st().boosted }
}
/// None when GetSystemTimes fails: the caller must treat CPU as unavailable, not as 0 %.
fn sys_times() -> Option<(u64, u64, u64)> { unsafe { let (mut i, mut k, mut u) = (mem::zeroed(), mem::zeroed(), mem::zeroed()); if GetSystemTimes(&mut i, &mut k, &mut u) == 0 { return None; } Some((ft(i), ft(k), ft(u))) } }

fn on_tick() {
    let s = st();
    s.tick += 1;
    let visible = unsafe { IsWindowVisible(s.hwnd) != 0 && IsIconic(s.hwnd) == 0 };
    if s.theme_mode == 2 {
        let dark = system_dark();
        if dark != s.system_dark {
            s.system_dark = dark;
            unsafe { apply_caption(); }
            redraw();
        }
    }
    // CPU needs a successful read AND a baseline; otherwise it is unavailable this tick (never a made-up 0 %, never last tick's value).
    s.cpu = None;
    if let Some(t) = sys_times() {
        if let Some(p) = s.last_sys {
            let (di, dk, du) = (t.0.wrapping_sub(p.0), t.1.wrapping_sub(p.1), t.2.wrapping_sub(p.2));
            if dk + du > 0 { s.cpu = Some((((dk + du).saturating_sub(di)) as f32 * 100.0 / (dk + du) as f32).clamp(0.0, 100.0)); }
        }
        s.last_sys = Some(t);
    }
    // Memory / commit: a failed read invalidates the previous value instead of leaving it to look current.
    match mem_status() {
        Some(m) => { s.ram_total = m.total as f64 / 1073741824.0; s.avail_mb = Some(m.avail / 1048576); s.ram_used = m.total.saturating_sub(m.avail) as f64 / 1073741824.0; s.ram_pct = m.load; s.mem_raw = Some((m.total, m.load)); }
        None => { s.avail_mb = None; s.mem_raw = None; }
    }
    match perf_info() {
        Some(p) => { s.commit = Some((p.commit as f64 / 1073741824.0, p.limit as f64 / 1073741824.0)); s.commit_raw = Some((p.commit, p.limit)); s.page_size = p.page; }
        None => { s.commit = None; s.commit_raw = None; }
    }
    if visible || s.ac.enabled { s.lists = mem_lists(s.page_size); s.lists_ms = s.lists.map(|_| now_ms()); }
    let ps = if !s.boosted && (s.auto || opt(O_HEUR)) || (visible && s.tick % 3 == 1) { procs() } else { vec![] };
    // memory hogs, grouped by name (only when someone looks)
    if visible && s.tick % 3 == 1 && (s.page == 0 || s.page == 5) {
        let mut m: std::collections::HashMap<String, (u64, u64, u32)> = std::collections::HashMap::new();
        for p in &ps { if let Some(pm) = proc_mem(p.pid) { let e = m.entry(p.name.clone()).or_default(); e.0 += pm.ws; e.1 += pm.private; e.2 += 1; } }
        let mut v: Vec<(String, u64, u64, u32)> = m.into_iter().filter(|x| x.0 != "System" && x.0 != "Memory Compression" && x.0 != "Registry").map(|(k, x)| (k.to_lowercase(), x.0, x.1, x.2)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1)); v.truncate(8); s.hogs = v;
    }
    // A user-restored process stays unboosted until it exits. Unknown identity is kept held.
    refresh_restore_hold();
    // game detection
    if !s.boosted && s.auto {
        if let Some((pid, path, i, created)) = find_game(&ps) { let _ = boost_start(pid, &path, Some(i), Some(created)); }
        else if opt(O_HEUR) && s.heur.is_none() && s.tick % 5 == 0 { heuristic(); }
    }
    // in-session
    if s.boosted {
        match proc_alive(s.gpid) { Alive::No => { boost_stop("game closed"); } _ => { if !same_process(s.gpid, s.gcreated, &s.gpath) && matches!(proc_alive(s.gpid), Alive::No) { boost_stop("game closed"); } } }
    }
    if s.boosted { sample_game(); }
    // auto-clean policy (idle pdh for hard faults when needed)
    if s.ac.enabled {
        if s.ac.need_hardfaults && s.pdh_idle.is_none() && !s.boosted { s.pdh_idle = Pdh::open(None); }
        if let Some(p) = s.pdh_idle.as_ref() { p.collect(); }
        let smp = ac_sample(s.boosted, false);
        if let Some(plan) = autoclean::evaluate(&s.ac, &mut s.acs, &smp) { if !s.ac_running { run_ac(plan, false); } }
    } else if s.pdh_idle.is_some() { s.pdh_idle = None; }
    // adaptive timer: 1 s while gaming, 2 s visible, 5 s hidden (near-zero idle)
    let want: u32 = if s.boosted { 1000 } else if visible { 2000 } else { 5000 };
    unsafe { SetTimer(s.hwnd, 1, want, None); }
    if visible { redraw(); }
}
fn heuristic() {
    let s = st();
    unsafe {
        let hw = GetForegroundWindow();
        if hw == 0 || hw == s.hwnd { return; }
        let mut r: RECT = mem::zeroed();
        GetWindowRect(hw, &mut r);
        if r.right - r.left < GetSystemMetrics(0) || r.bottom - r.top < GetSystemMetrics(1) { return; }
        let pid = fg_pid();
        let Some(path) = proc_path(pid) else { return };
        let l = path.to_lowercase();
        if l.contains("\\windows\\") || BROWSERS.iter().any(|b| l.ends_with(b)) || s.ignore.contains(&l) || l.ends_with("explorer.exe") { return; }
        let exe = l.rsplit('\\').next().unwrap_or(&l);
        // Do not suggest a game that is already in the library, even if its Auto-Boost toggle is off.
        if s.games.iter().any(|g| g.matches(Some(&path), exe)) { return; }
        // A held process must not bypass Restore through the fullscreen-app heuristic.
        if s.restore_holds.iter().any(|h| h.pid == pid)
            && restore::blocks_pid(&s.restore_holds, pid, proc_times(pid).map(|t| t.0)) { return; }
        s.heur = Some((pid, path));
    }
}
fn sample_game() {
    let s = st();
    let now = now_ms();
    if let Some(p) = s.pdh.as_ref() { p.collect(); }
    let gt = proc_times(s.gpid);
    let game_cpu = match (gt, s.prev_gcpu) { (Some((_, c)), Some((pc, pt))) if now > pt => Some(((c.saturating_sub(pc)) as f64 / 10_000.0 / (now - pt) as f64 * 100.0 / s.ncpu as f64) as f32), _ => None };
    if let Some((_, c)) = gt { s.prev_gcpu = Some((c, now)); }
    let io = proc_io(s.gpid);
    let io_kbs = match (io, s.prev_io) { (Some((r, w2)), Some((pr, pt))) if now > pt => Some(((r + w2).saturating_sub(pr) as f64 / 1024.0 / ((now - pt) as f64 / 1000.0)) as f32), _ => None };
    if let Some((r, w2)) = io { s.prev_io = Some((r + w2, now)); }
    let pm = proc_mem(s.gpid);
    let pdh = s.pdh.as_ref();
    let fg = s.game_tree.contains(&fg_pid());
    // Busiest process outside the game (% of total CPU, delta since last sample). Only runs while a game session records.
    let top_other = {
        let dt = if s.prev_cpu_ms > 0 && now > s.prev_cpu_ms && now - s.prev_cpu_ms < 5000 { (now - s.prev_cpu_ms) as f64 } else { 0.0 };
        let me = std::process::id();
        let mut cur: std::collections::HashMap<u32, u64> = std::collections::HashMap::new();
        let mut best = 0f64;
        for p in procs() {
            if p.pid <= 4 || p.pid == me || s.game_tree.contains(&p.pid) { continue; }
            if let Some((_, c)) = proc_times(p.pid) {
                if dt > 0.0 { if let Some(&pc) = s.prev_cpu_map.get(&p.pid) { let pct = c.saturating_sub(pc) as f64 / 10_000.0 / dt * 100.0 / s.ncpu.max(1) as f64; if pct > best { best = pct; } } }
                cur.insert(p.pid, c);
            }
        }
        s.prev_cpu_map = cur; s.prev_cpu_ms = now;
        if dt > 0.0 { Some(best as f32) } else { None }
    };
    // V12.1.5 provenance: read each PDH metric ONCE as Result<value, ReadStatus>; the Sample keeps the value, `why` keeps the cause.
    let gpid = s.gpid;
    let rd = |f: &dyn Fn(&Pdh) -> Result<f64, ReadStatus>| -> Result<f64, ReadStatus> { match pdh { Some(p) => f(p), None => Err(ReadStatus::NotOpened) } };
    let (r_core, r_pr, r_dl, r_dq, r_dw) = (rd(&|p| p.max_core_st()), rd(&|p| p.value_st(p.page_reads)), rd(&|p| p.dvalue_st(p.disk_lat)), rd(&|p| p.dvalue_st(p.disk_q)), rd(&|p| p.dvalue_st(p.disk_wlat)));
    let (r_gpu, r_dpc, r_int) = (rd(&|p| p.gpu_3d_st(gpid)), rd(&|p| p.value_st(p.dpc)), rd(&|p| p.value_st(p.intr)));
    let mut why = Provenance::default();
    for (id, r) in [(MetricId::CpuMaxCorePct, &r_core), (MetricId::PageReadsPerSec, &r_pr), (MetricId::VolReadLatencyMs, &r_dl), (MetricId::VolQueueLength, &r_dq), (MetricId::VolWriteLatencyMs, &r_dw),
                    (MetricId::ProcGpu3dPct, &r_gpu), (MetricId::DpcTimePct, &r_dpc), (MetricId::InterruptTimePct, &r_int)] { why.note(id, r); }
    let mark = s.mark_next; s.mark_next = false;
    let smp = Sample {
        t_ms: now - s.started_ms, cpu: s.cpu, max_core: r_core.ok().map(|v| v as f32), game_cpu, avail_mb: s.avail_mb,
        commit_pct: s.commit.map(|c| (c.0 * 100.0 / c.1.max(0.1)) as f32), game_ws_mb: pm.map(|m| m.ws / 1048576), game_priv_mb: pm.map(|m| m.private / 1048576),
        page_reads: r_pr.ok().map(|v| v as f32), disk_lat_ms: r_dl.ok().map(|v| (v * 1000.0) as f32), disk_queue: r_dq.ok().map(|v| v as f32),
        gpu_util: r_gpu.ok().map(|v| v as f32), game_io_kbs: io_kbs, top_other_cpu: top_other, fg, mark,
        // V12.1: DPC/interrupt are system-wide PDH percentages; write latency is seconds -> ms like read latency; vol None = unknown drive.
        dpc_pct: r_dpc.ok().map(|v| v as f32), int_pct: r_int.ok().map(|v| v as f32),
        disk_write_ms: r_dw.ok().map(|v| (v * 1000.0) as f32), vol: if pdh.map_or(false, |p| p.drive_verified() == Some(true)) { s.gdrive } else { None },
    };
    s.ring.push(smp);
    pulse_snapshot(&smp, &why);
    s.sess_n += 1;
    if s.sess_n % s.sess_stride == 0 { s.sess.push(smp); if s.sess.len() > 7200 { s.sess = s.sess.iter().step_by(2).copied().collect(); s.sess_stride *= 2; } }
    if opt(O_RECORD) && !s.sess_path.is_empty() { s.sess_buf.push_str(&smp.csv()); s.sess_buf.push('\n'); if s.sess_n % 30 == 0 { flush_session(); } }
    if let Some((t, unix)) = s.mark_at { if s.tick >= t + 6 { s.mark_at = None; post(Job::Incident(worker::IncidentReq { samples: s.ring.last_n(66), game: s.gname.clone(), mark_unix: unix })); } }
    if s.tick % 5 == 0 { s.browsers_open = procs().iter().any(|p| BROWSERS.contains(&p.name.to_lowercase().as_str())); }
    if let (false, Some(a)) = (s.warned, s.avail_mb) { if a < 700 { s.warned = true; balloon("Memory is very low", &format!("Only {} MB available while playing. Close a browser or check Black Box.", a)); } }
}
/// V12.1 Pulse hardware facts (slow-changing). Unknown stays None; OS/CPU strings are not read here (registry work on the UI thread).
fn pulse_hw(drive: Option<char>) -> HardwareFacts {
    let s = st();
    let volumes = drive.map(|l| { let d = disk_free(&format!("{}:\\", l)); VolumeFacts { letter: l, total_bytes: d.map(|x| x.1), free_bytes: d.map(|x| x.0), rotational: None, hosts_pagefile: None } }).into_iter().collect();
    HardwareFacts { logical_cores: if s.ncpu > 0 { Some(s.ncpu) } else { None }, ram_total_bytes: s.mem_raw.map(|m| m.0), elevated: Some(s.elevated), volumes, ..Default::default() }
}
const PULSE_HIST: usize = 30;
/// Builds the canonical context for this tick from the live readers (Sample + same-tick Mem/Perf + Lists) and keeps a bounded history.
/// Observation only: nothing here decides or changes anything. Contradictions are logged (max 5 lines per session) for field verification.
fn pulse_snapshot(smp: &Sample, why: &Provenance) {
    let s = st();
    let lists = match (s.lists, s.lists_ms.and_then(|t| t.checked_sub(s.started_ms))) {
        (Some(l), Some(t)) => Some((t, l.free_mb << 20, l.standby_mb << 20, l.modified_mb << 20)),
        _ => None,
    };
    let x = Extras { mem_total: s.mem_raw.map(|m| m.0), mem_load_pct: s.mem_raw.map(|m| m.1), commit_used: s.commit_raw.map(|c| c.0), commit_limit: s.commit_raw.map(|c| c.1), lists };
    let ctx = boostopia::core::pulse::from_live_with(smp, Some((s.gpid, s.gcreated)), &x, why, s.pulse_hw.clone());
    let c = ctx.contradictions();
    if !c.is_empty() && s.pulse_logged < 5 { s.pulse_logged += 1; log(&format!("pulse: data-quality contradiction at {} s: {:?}", smp.t_ms / 1000, c)); }
    if s.pulse.len() >= PULSE_HIST { s.pulse.pop_front(); }
    s.pulse.push_back(ctx);
}
fn mark_lag() {
    let s = st();
    if !s.boosted { say("Black Box only records during a game session."); return; }
    if s.mark_at.is_some() { return; }
    s.mark_next = true;
    s.mark_at = Some((s.tick, unix_now()));
    sfx(0);
    say("Lag marked - analysing the last 60 s (+6 s after)…");
}
fn close_browsers() -> u32 {
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        let mut pid = 0u32; GetWindowThreadProcessId(h, &mut pid);
        let v = &mut *(lp as *mut (Vec<u32>, u32));
        if IsWindowVisible(h) != 0 && GetWindow(h, 4) == 0 && v.0.contains(&pid) { PostMessageW(h, 0x0010, 0, 0); v.1 += 1; }
        1
    }
    let pids: Vec<u32> = procs().into_iter().filter(|p| BROWSERS.contains(&p.name.to_lowercase().as_str())).map(|p| p.pid).collect();
    let mut data = (pids, 0u32);
    unsafe { EnumWindows(Some(cb), &mut data as *mut _ as isize); }
    data.1
}

// ---------------- Project Zomboid ----------------
fn pz_find() {
    let s = st();
    s.pz_checked = true;
    let mut libs = vec![];
    if let Some(sp) = reg_text(false, "Software\\Valve\\Steam", "SteamPath") {
        let sp = sp.replace('/', "\\");
        libs.push(sp.clone());
        if let Ok(v) = fs::read_to_string(format!("{}\\steamapps\\libraryfolders.vdf", sp)) { libs.extend(parse::steam_library_paths(&v)); }
    }
    for l in libs {
        let p = format!("{}\\steamapps\\common\\ProjectZomboid\\ProjectZomboid64.json", l.trim_end_matches('\\'));
        if let Ok(t) = fs::read_to_string(&p) {
            s.pz_path = p;
            if let Ok((a, b)) = parse::xmx_span(&t) { s.pz_cur = t[a..b].to_string(); if let Some(mb) = parse::xmx_mb(&s.pz_cur) { s.pz_gb = ((mb / 1024) as u32).clamp(1, 16); } }
            return;
        }
    }
}

// ---------------- actions ----------------
fn dispatch(a: Act) {
    if st().closing != 0 { return; } // shutting down: accept no new actions
    let s = st();
    match a {
        Act::Tab(i) => show_page(i),
        Act::Utilities => {
            s.drawer = if s.drawer == 1 { 0 } else { 1 };
            s.focus_point = None;
            redraw();
        }
        Act::QuickAccess => {
            s.drawer = if s.drawer == 2 { 0 } else { 2 };
            s.focus_point = None;
            redraw();
        }
        Act::DrawerClose => { s.drawer = 0; s.focus_point = None; redraw(); }
#![windows_subsystem = "windows"]
//! Boostopia v1.0 - UI thread: window, tray, tick loop, actions. Heavy/slow work runs in worker.rs.
#[allow(dead_code)]
mod app;
mod exec;
mod pages_a;
mod pages_b;
mod pages_c;
mod ui;
mod wic;
#[allow(dead_code)]
mod win;
#[allow(dead_code)]
mod worker;

use app::*;
use boostopia::core::autoclean::{self, Cfg, GameMode, Plan, Standby, Trigger};
use boostopia::core::diag::{self, Sample};
use boostopia::core::gamegrid;
use boostopia::core::instance::{classify_mutex, MutexOutcome};
use boostopia::core::kv::Kv;
use boostopia::core::parse;
use boostopia::core::pulse::{Extras, HardwareFacts, Provenance, VolumeFacts};
use boostopia::core::collect::ReadStatus;
use boostopia::core::metric::MetricId;
use boostopia::core::profiles::{self, Game};
use boostopia::core::restore::{self, ProcessLiveness, RestoreHold};
use boostopia::core::shell;
use exec::{Cmd, TWEAKS};
use std::{fs, mem, ptr};
use ui::*;
use win::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use worker::{post, Job, Res};

pub const BG_LOWER: &[&str] = &["chrome.exe", "msedge.exe", "msedgewebview2.exe", "zephium.exe", "helium.exe", "firefox.exe", "brave.exe", "opera.exe", "steamwebhelper.exe", "onedrive.exe", "searchhost.exe", "widgets.exe", "epicwebhelper.exe"];
const BROWSERS: &[&str] = &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "zephium.exe", "helium.exe"];
const WM_TRAY: u32 = 0x400 + 1;
const HEX_EDIT: usize = 1001;
const HEX_ERROR: usize = 1002;
const HEX_OK: usize = 1003;
const HEX_CANCEL: usize = 1004;

struct HexDialogState { done: bool, accepted: bool, value: u32 }

unsafe extern "system" fn hex_dialog_proc(hw: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        0x0001 => {
            let cs = &*(lp as *const CREATESTRUCTW);
            SetWindowLongPtrW(hw, -21, cs.lpCreateParams as isize);
            let state = &mut *(cs.lpCreateParams as *mut HexDialogState);
            let edit = CreateWindowExW(0x00000200, w("EDIT").as_ptr(), w(&boostopia::core::theme::hex_rgb(state.value)).as_ptr(), 0x50010080, 24, 52, 252, 28, hw, HEX_EDIT as isize, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("STATIC").as_ptr(), w("Accent color (CSS format)").as_ptr(), 0x50000000, 24, 20, 252, 24, hw, 0, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("STATIC").as_ptr(), w("").as_ptr(), 0x50000000, 24, 86, 300, 24, hw, HEX_ERROR as isize, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("BUTTON").as_ptr(), w("OK").as_ptr(), 0x50010001, 118, 124, 76, 30, hw, HEX_OK as isize, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("BUTTON").as_ptr(), w("Cancel").as_ptr(), 0x50010000, 202, 124, 76, 30, hw, HEX_CANCEL as isize, GetModuleHandleW(ptr::null()), ptr::null());
            SetFocus(edit);
            SendMessageW(edit, 0x00B1, 0, -1);
            0
        }
        0x0111 => {
            let id = (wp & 0xFFFF) as usize;
            let state = &mut *((GetWindowLongPtrW(hw, -21)) as *mut HexDialogState);
            if id == HEX_CANCEL { state.done = true; DestroyWindow(hw); }
            else if id == HEX_OK {
                let edit = GetDlgItem(hw, HEX_EDIT as i32);
                let mut buf = [0u16; 64];
                let n = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
                let input = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                if let Some(value) = boostopia::core::theme::parse_hex(&input) { state.value = value; state.accepted = true; state.done = true; DestroyWindow(hw); }
                else { SetWindowTextW(GetDlgItem(hw, HEX_ERROR as i32), w("Invalid color. Use #RRGGBB.").as_ptr()); }
            }
            0
        }
        0x0010 => { let state = &mut *((GetWindowLongPtrW(hw, -21)) as *mut HexDialogState); state.done = true; DestroyWindow(hw); 0 }
        _ => DefWindowProcW(hw, m, wp, lp),
    }
}

unsafe fn custom_hex_dialog(initial: u32) -> Option<u32> {
    let class = w("BoostopiaHexDialog");
    let wc = WNDCLASSW { style: 0, lpfnWndProc: Some(hex_dialog_proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: GetModuleHandleW(ptr::null()), hIcon: 0, hCursor: LoadCursorW(0, 32512 as *const u16), hbrBackground: (COLOR_WINDOW + 1) as isize, lpszMenuName: ptr::null(), lpszClassName: class.as_ptr() };
    RegisterClassW(&wc);
    let mut state = HexDialogState { done: false, accepted: false, value: initial };
    let parent = st().hwnd;
    EnableWindow(parent, 0);
    let x = (GetSystemMetrics(0) - 320) / 2; let y = (GetSystemMetrics(1) - 210) / 2;
    let hw = CreateWindowExW(0x00000001, class.as_ptr(), w("Boostopia · Custom accent").as_ptr(), 0x00C80000, x, y, 320, 210, parent, 0, GetModuleHandleW(ptr::null()), &mut state as *mut _ as *const core::ffi::c_void);
    if hw == 0 { EnableWindow(parent, 1); return None; }
    ShowWindow(hw, 1); UpdateWindow(hw);
    let mut msg: MSG = mem::zeroed();
    while !state.done && GetMessageW(&mut msg, 0, 0, 0) > 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
    EnableWindow(parent, 1); SetForegroundWindow(parent);
    state.accepted.then_some(state.value)
}

#[repr(C)]
struct OfnW { l_struct_size: u32, hwnd_owner: isize, h_instance: isize, filter: *const u16, custom_filter: *mut u16, max_cust_filter: u32, filter_index: u32, file: *mut u16, max_file: u32, file_title: *mut u16, max_file_title: u32, initial_dir: *const u16, title: *const u16, flags: u32, file_offset: u16, file_extension: u16, def_ext: *const u16, cust_data: isize, hook: isize, template_name: *const u16, reserved_ptr: *mut core::ffi::c_void, reserved_dw: u32, flags_ex: u32 }
#[link(name = "comdlg32")]
extern "system" { fn GetOpenFileNameW(o: *mut OfnW) -> i32; }
#[link(name = "winmm")]
extern "system" { fn PlaySoundW(p: *const u8, h: isize, flags: u32) -> i32; }
const _: () = assert!(mem::size_of::<OfnW>() == 152);
static mut WAV: Vec<u8> = Vec::new();

// ---------------- small helpers ----------------
fn now_ms() -> u64 { unsafe { GetTickCount64() } }
fn say(m: impl Into<String>) { let s = st(); s.msg = m.into(); s.msg_until = now_ms() + 6000; redraw(); }
fn redraw() { unsafe { InvalidateRect(st().hwnd, ptr::null(), 0); } }
fn msgbox(m: &str) { unsafe { MessageBoxW(st().hwnd, w(m).as_ptr(), w("Boostopia").as_ptr(), 0x40); } }
fn confirm(m: &str) -> bool { unsafe { MessageBoxW(st().hwnd, w(m).as_ptr(), w("Boostopia").as_ptr(), 0x24) == 6 } }
fn settings_path() -> String { format!("{}\\settings.ini", data_dir()) }
fn games_path() -> String { format!("{}\\games.txt", data_dir()) }
fn save_kv() { let _ = fs::create_dir_all(data_dir()); let _ = atomic_write(&settings_path(), st().kv.text().as_bytes()); }
fn set(k: &str, v: &str) { st().kv.set(k, v); save_kv(); }
fn save_games() { let _ = fs::create_dir_all(data_dir()); let _ = atomic_write(&games_path(), profiles::text(&st().games).as_bytes()); }
fn save_ac() { let pairs = st().ac.to_pairs(); for (k, v) in pairs { st().kv.set(k, &v); } st().kv.set("ac_excl", &st().excl.join("|")); save_kv(); }
fn balloon(title: &str, msg: &str) {
    if !opt(O_NOTIFY) { return; }
    unsafe {
        let mut n: NOTIFYICONDATAW = mem::zeroed();
        n.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = st().hwnd; n.uID = 1; n.uFlags = 0x10; n.dwInfoFlags = 0x10;
        for (d, s) in [(&mut n.szInfoTitle[..], title), (&mut n.szInfo[..], msg)] { for (i, c) in s.encode_utf16().take(d.len() - 1).enumerate() { d[i] = c; } }
        Shell_NotifyIconW(1, &n);
    }
}
fn sfx(kind: usize) {
    let pack = cfg(1);
    if pack == 0 { return; }
    let notes: &[(f32, f32, f32)] = match kind { 0 => &[(620.0, 900.0, 45.0)], 1 => &[(520.0, 700.0, 45.0), (780.0, 1100.0, 65.0)], 2 => &[(800.0, 640.0, 45.0), (520.0, 380.0, 65.0)], _ => &[(523.0, 523.0, 70.0), (659.0, 659.0, 70.0), (784.0, 784.0, 70.0), (1046.0, 1046.0, 170.0)] };
    let (pitch, len) = match pack { 1 => (1.0, 1.0), 2 => (2.3, 0.35), _ => (1.5, 2.4) };
    let mut pcm: Vec<u8> = Vec::new();
    for &(a, b, ms) in notes {
        let n = (22.05 * ms * len) as usize;
        let mut ph = 0.0f32;
        for i in 0..n {
            let t = i as f32 / n as f32;
            ph += (a + (b - a) * t) * pitch * 6.2832 / 22050.0;
            let v = if pack == 3 { 0.7 * ph.sin() + 0.3 * (ph * 2.0).sin() } else { ph.sin() };
            pcm.extend_from_slice(&((v * (t * 25.0).min(1.0) * (1.0 - t) * (1.0 - t) * 8000.0) as i16).to_le_bytes());
        }
    }
    let n = pcm.len() as u32;
    let mut f = b"RIFF".to_vec();
    f.extend_from_slice(&(36 + n).to_le_bytes()); f.extend_from_slice(b"WAVEfmt ");
    for x in [16u32, 0x0001_0001, 22050, 44100, 0x0010_0002] { f.extend_from_slice(&x.to_le_bytes()); }
    f.extend_from_slice(b"data"); f.extend_from_slice(&n.to_le_bytes()); f.append(&mut pcm);
    #[allow(static_mut_refs)]
    unsafe { PlaySoundW(ptr::null(), 0, 0); WAV = f; PlaySoundW(WAV.as_ptr(), 0, 7); }
}
unsafe fn pick_file_in(title: &str, filter: &str, initial_dir: Option<&str>) -> Option<String> {
    let mut f = [0u16; 520];
    let filt: Vec<u16> = filter.encode_utf16().collect();
    let t = w(title);
    let initial = initial_dir.map(w);
    let mut o: OfnW = mem::zeroed();
    o.l_struct_size = 152;
    o.hwnd_owner = st().hwnd;
    o.filter = filt.as_ptr();
    o.filter_index = 1;
    o.file = f.as_mut_ptr();
    o.max_file = 520;
    o.title = t.as_ptr();
    o.initial_dir = initial.as_ref().map(|path| path.as_ptr()).unwrap_or(ptr::null());
    o.flags = 0x81808;
    if GetOpenFileNameW(&mut o) != 0 { Some(from_w(&f)) } else { None }
}
unsafe fn pick_file(title: &str, filter: &str) -> Option<String> {
    pick_file_in(title, filter, None)
}
/// Popup menu at the cursor; returns the chosen index.
unsafe fn menu(items: &[String]) -> Option<usize> {
    if items.is_empty() { return None; }
    let m = CreatePopupMenu();
    for (i, it) in items.iter().enumerate().take(40) { AppendMenuW(m, 0, 100 + i, w(it).as_ptr()); }
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let r = TrackPopupMenu(m, 0x100 | 0x80, pt.x, pt.y, 0, st().hwnd, ptr::null());
    DestroyMenu(m);
    if r >= 100 { Some(r as usize - 100) } else { None }
}
fn fg_pid() -> u32 { unsafe { let mut p = 0u32; GetWindowThreadProcessId(GetForegroundWindow(), &mut p); p } }
fn running_apps() -> Vec<(u32, String, String)> {
    let mut v: Vec<(u32, String, String)> = procs().into_iter().filter_map(|p| {
        let m = proc_mem(p.pid)?; if m.ws < 80 * 1048576 { return None; }
        let path = proc_path(p.pid)?; if path.to_lowercase().contains("\\windows\\") { return None; }
        Some((p.pid, p.name, path))
    }).collect();
    v.sort_by(|a, b| a.1.cmp(&b.1)); v.dedup_by(|a, b| a.1 == b.1); v
}

// ---------------- game sessions ----------------
fn find_game(ps: &[Proc]) -> Option<(u32, String, usize, u64)> {
    let s = st();
    let fg = if opt(O_FOCUS) { Some(fg_pid()) } else { None };
    for p in ps {
        if fg.is_some_and(|f| f != p.pid) { continue; }
        let lname = p.name.to_lowercase();
        if !s.games.iter().any(|g| g.auto && g.exe() == lname) { continue; }
        // Capture process creation time during detection; boost_start rechecks it before applying.
        let Some((created, _)) = proc_times(p.pid) else { continue; };
        if restore::blocks_pid(&s.restore_holds, p.pid, Some(created)) { continue; }
        let path = proc_path(p.pid);
        if let Some(i) = s.games.iter().position(|g| g.auto && g.matches(path.as_deref(), &lname)) {
            return Some((p.pid, path.unwrap_or(lname), i, created));
        }
    }
    None
}
fn persist_restore_holds() {
    let encoded = restore::encode_holds(&st().restore_holds);
    st().kv.set("restore_holds", &encoded);
    save_kv();
}
/// Remove a hold only after an explicit boost successfully starts for that process identity.
fn clear_restore_hold_for(hold: RestoreHold) {
    if restore::remove_hold(&mut st().restore_holds, hold) {
        persist_restore_holds();
    }
}
/// Prune holds only after confirmed exit or PID reuse. Unknown process state remains held.
fn refresh_restore_hold() {
    let holds = st().restore_holds.clone();
    if holds.is_empty() { return; }
    let mut kept = Vec::with_capacity(holds.len());
    for hold in holds {
        let (liveness, created) = match proc_alive(hold.pid) {
            Alive::No => (ProcessLiveness::Exited, None),
            Alive::Yes => (ProcessLiveness::Running, proc_times(hold.pid).map(|t| t.0)),
            Alive::Unknown => (ProcessLiveness::Unknown, proc_times(hold.pid).map(|t| t.0)),
        };
        let observed = restore::observe(hold.created, liveness, created);
        if let Some(hold) = hold.after_observation(observed) { kept.push(hold); }
    }
    if kept != st().restore_holds {
        st().restore_holds = kept;
        persist_restore_holds();
    }
}
fn boost_start(pid: u32, path: &str, gi: Option<usize>, expected_created: Option<u64>) -> Option<RestoreHold> {
    let s = st();
    if s.boosted { return None; }
    let Some((created, _)) = proc_times(pid) else { say("Could not open that process."); return None; };
    if expected_created.is_some_and(|expected| expected != created) {
        say("The game process changed during detection. Try Boost now again.");
        return None;
    }
    let g = gi.and_then(|i| s.games.get(i).cloned());
    s.boosted = true; s.gpid = pid; s.gcreated = created; s.gpath = path.to_string();
    s.gname = g.as_ref().map(|g| g.display()).unwrap_or_else(|| path.rsplit('\\').next().unwrap_or(path).trim_end_matches(".exe").to_string());
    s.started_ms = now_ms(); s.started_unix = unix_now(); s.ring.clear(); s.pulse.clear(); s.pulse_logged = 0; s.sess.clear(); s.sess_n = 0; s.incident = None; s.prev_gcpu = None; s.prev_io = None; s.warned = false;
    let pairs: Vec<(u32, u32)> = procs().iter().map(|p| (p.pid, p.ppid)).collect();
    s.game_tree = autoclean::descendants(pid, &pairs);
    // Volume identity (V12.1.2): the game file's final volume GUID must match exactly one drive letter's volume GUID; otherwise UNKNOWN.
    let drive: Option<char> = game_volume_letter(path);
    s.gdrive = drive;
    s.pdh = Pdh::open(drive);
    s.pulse_hw = std::sync::Arc::new(pulse_hw(drive));
    let g2 = g.clone().unwrap_or_else(|| Game::new(path, "", "manual"));
    post(Job::BoostStart(worker::BoostReq { pid, created, path: path.to_string(), above_normal: g2.above_normal || opt(O_PRIO), high_perf: g2.high_perf || opt(O_POWER), lower_bg: g2.lower_bg || opt(O_BG), pause_search: opt(O_SEARCH), game_tree: s.game_tree.clone() }));
    if opt(O_RECORD) {
        let dir = format!("{}\\sessions", data_dir());
        let _ = fs::create_dir_all(&dir);
        s.sess_path = format!("{}\\{}-{}.csv", dir, file_stamp(), profiles::normalize(&s.gname).replace(|c: char| !c.is_ascii_alphanumeric(), "_"));
        s.sess_buf = format!("{}\n", Sample::HEADER);
    }
    sfx(3);
    balloon("Game session started", &format!("{} - Black Box recording. Ctrl+Alt+B marks a lag.", s.gname));
    log(&format!("session start {}", path));
    Some(RestoreHold::new(pid, created))
}
fn boost_stop(reason: &str) {
    let s = st();
    if !s.boosted { return; }
    s.boosted = false;
    post(Job::BoostStop);
    flush_session();
    let sm = diag::summarize(&s.sess);
    let mins = (now_ms() - s.started_ms) as f64 / 60000.0;
    if opt(O_RECORD) && sm.samples > 10 {
        let o = |v: Option<f64>| v.map(|x| format!("{:.1}", x)).unwrap_or_default();
        let o0 = |v: Option<f64>| v.map(|x| format!("{:.0}", x)).unwrap_or_default();
        post(Job::SessionEnd { row: vec![file_stamp(), s.started_unix.to_string(), unix_now().to_string(), s.gname.clone(), format!("{:.1}", mins), sm.samples.to_string(), o(sm.cpu_avg), o(sm.game_cpu_p95), o0(sm.avail_p5), o0(sm.commit_peak), sm.priv_peak_mb.map(|x| x.to_string()).unwrap_or_default(), sm.ws_peak_mb.map(|x| x.to_string()).unwrap_or_default(), o(sm.page_reads_p95), o(sm.disk_ms_p95), o(sm.gpu_avg), s.sess_path.clone()] });
    }
    let na = |v: Option<f64>, u: &str| v.map(|x| format!("{:.0}{}", x, u)).unwrap_or_else(|| "n/a".into());
    s.last_session = format!("Last session: {} · {:.0} min · lowest available RAM {} · peak commit {}", s.gname, mins, na(sm.avail_p5, " MB"), na(sm.commit_peak, "%"));
    if let Some((r, m)) = boostopia::core::trend::private_mem_slope(&s.sess) { s.last_session += &format!(" · game private memory {:+.0} MB/h over {} min", r, m); }
    s.pdh = None; s.gpid = 0; s.game_tree.clear(); s.mark_at = None; s.pulse.clear(); s.gdrive = None;
    if s.closing == 0 && s.ac.enabled && s.ac.on_game_exit { if let Some(p) = autoclean::evaluate(&s.ac, &mut s.acs, &ac_sample(false, true)) { run_ac(p, false); } }
    log(&format!("session end ({}). {}", reason, s.last_session));
    say(format!("Session ended ({}). Changes are being restored.", reason));
}
fn flush_session() {
    let s = st();
    if s.sess_buf.is_empty() || s.sess_path.is_empty() { return; }
    post(Job::SessionAppend { path: s.sess_path.clone(), text: mem::take(&mut s.sess_buf) });
}
fn load_sessions() {
    let s = st();
    s.sessions_txt.clear();
    let t = fs::read_to_string(format!("{}\\sessions.csv", data_dir())).unwrap_or_default();
    for l in t.lines().skip(1).collect::<Vec<_>>().into_iter().rev().take(8) {
        let f = parse::csv_split(l);
        if f.len() < 15 { continue; }
        s.sessions_txt.push(format!("{}  {}  {} min · CPU avg {}% · game CPU p95 {}% · min avail {} MB · hard faults p95 {}/s · disk p95 {} ms", f[0].get(..13).unwrap_or(&f[0]), f[3], f[4], f[6], f[7], f[8], f[12], f[13]));
    }
}
fn session_windows() -> Vec<(i64, i64, String)> {
    let t = fs::read_to_string(format!("{}\\sessions.csv", data_dir())).unwrap_or_default();
    t.lines().skip(1).filter_map(|l| { let f = parse::csv_split(l); Some((f.get(1)?.parse().ok()?, f.get(2)?.parse().ok()?, f.get(3)?.clone())) }).collect()
}

// ---------------- sampling ----------------
fn ac_sample(gaming: bool, exited: bool) -> autoclean::Sample {
    let s = st();
    let _ = exited;
    autoclean::Sample { now_ms: now_ms(), avail_mb: s.avail_mb, commit_pct: s.commit.map(|c| (c.0 * 100.0 / c.1.max(0.1)) as u32), standby_mb: s.lists.map(|l| l.standby_mb), free_mb: s.lists.map(|l| l.free_mb), page_reads: s.pdh_idle.as_ref().or(s.pdh.as_ref()).and_then(|p| p.value(p.page_reads)), gaming }
}
fn run_ac(plan: Plan, manual: bool) {
    let s = st();
    if s.ac_running { return; }
    s.ac_running = true;
    post(Job::AutoClean { plan, game_tree: s.game_tree.clone(), fg: fg_pid(), excl: s.excl.clone(), manual });
}
fn manual_plan(standby: Standby, trim: bool, temp: bool) -> Plan {
    Plan { trigger: Trigger::Manual, standby, trim, temp, bin: false, dns: false, reason: "you asked".into(), in_game: st().boosted }
}
/// None when GetSystemTimes fails: the caller must treat CPU as unavailable, not as 0 %.
fn sys_times() -> Option<(u64, u64, u64)> { unsafe { let (mut i, mut k, mut u) = (mem::zeroed(), mem::zeroed(), mem::zeroed()); if GetSystemTimes(&mut i, &mut k, &mut u) == 0 { return None; } Some((ft(i), ft(k), ft(u))) } }

fn on_tick() {
    let s = st();
    s.tick += 1;
    let visible = unsafe { IsWindowVisible(s.hwnd) != 0 && IsIconic(s.hwnd) == 0 };
    if s.theme_mode == 2 {
        let dark = system_dark();
        if dark != s.system_dark {
            s.system_dark = dark;
            unsafe { apply_caption(); }
            redraw();
        }
    }
    // CPU needs a successful read AND a baseline; otherwise it is unavailable this tick (never a made-up 0 %, never last tick's value).
    s.cpu = None;
    if let Some(t) = sys_times() {
        if let Some(p) = s.last_sys {
            let (di, dk, du) = (t.0.wrapping_sub(p.0), t.1.wrapping_sub(p.1), t.2.wrapping_sub(p.2));
            if dk + du > 0 { s.cpu = Some((((dk + du).saturating_sub(di)) as f32 * 100.0 / (dk + du) as f32).clamp(0.0, 100.0)); }
        }
        s.last_sys = Some(t);
    }
    // Memory / commit: a failed read invalidates the previous value instead of leaving it to look current.
    match mem_status() {
        Some(m) => { s.ram_total = m.total as f64 / 1073741824.0; s.avail_mb = Some(m.avail / 1048576); s.ram_used = m.total.saturating_sub(m.avail) as f64 / 1073741824.0; s.ram_pct = m.load; s.mem_raw = Some((m.total, m.load)); }
        None => { s.avail_mb = None; s.mem_raw = None; }
    }
    match perf_info() {
        Some(p) => { s.commit = Some((p.commit as f64 / 1073741824.0, p.limit as f64 / 1073741824.0)); s.commit_raw = Some((p.commit, p.limit)); s.page_size = p.page; }
        None => { s.commit = None; s.commit_raw = None; }
    }
    if visible || s.ac.enabled { s.lists = mem_lists(s.page_size); s.lists_ms = s.lists.map(|_| now_ms()); }
    let ps = if !s.boosted && (s.auto || opt(O_HEUR)) || (visible && s.tick % 3 == 1) { procs() } else { vec![] };
    // memory hogs, grouped by name (only when someone looks)
    if visible && s.tick % 3 == 1 && (s.page == 0 || s.page == 5) {
        let mut m: std::collections::HashMap<String, (u64, u64, u32)> = std::collections::HashMap::new();
        for p in &ps { if let Some(pm) = proc_mem(p.pid) { let e = m.entry(p.name.clone()).or_default(); e.0 += pm.ws; e.1 += pm.private; e.2 += 1; } }
        let mut v: Vec<(String, u64, u64, u32)> = m.into_iter().filter(|x| x.0 != "System" && x.0 != "Memory Compression" && x.0 != "Registry").map(|(k, x)| (k.to_lowercase(), x.0, x.1, x.2)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1)); v.truncate(8); s.hogs = v;
    }
    // A user-restored process stays unboosted until it exits. Unknown identity is kept held.
    refresh_restore_hold();
    // game detection
    if !s.boosted && s.auto {
        if let Some((pid, path, i, created)) = find_game(&ps) { let _ = boost_start(pid, &path, Some(i), Some(created)); }
        else if opt(O_HEUR) && s.heur.is_none() && s.tick % 5 == 0 { heuristic(); }
    }
    // in-session
    if s.boosted {
        match proc_alive(s.gpid) { Alive::No => { boost_stop("game closed"); } _ => { if !same_process(s.gpid, s.gcreated, &s.gpath) && matches!(proc_alive(s.gpid), Alive::No) { boost_stop("game closed"); } } }
    }
    if s.boosted { sample_game(); }
    // auto-clean policy (idle pdh for hard faults when needed)
    if s.ac.enabled {
        if s.ac.need_hardfaults && s.pdh_idle.is_none() && !s.boosted { s.pdh_idle = Pdh::open(None); }
        if let Some(p) = s.pdh_idle.as_ref() { p.collect(); }
        let smp = ac_sample(s.boosted, false);
        if let Some(plan) = autoclean::evaluate(&s.ac, &mut s.acs, &smp) { if !s.ac_running { run_ac(plan, false); } }
    } else if s.pdh_idle.is_some() { s.pdh_idle = None; }
    // adaptive timer: 1 s while gaming, 2 s visible, 5 s hidden (near-zero idle)
    let want: u32 = if s.boosted { 1000 } else if visible { 2000 } else { 5000 };
    unsafe { SetTimer(s.hwnd, 1, want, None); }
    if visible { redraw(); }
}
fn heuristic() {
    let s = st();
    unsafe {
        let hw = GetForegroundWindow();
        if hw == 0 || hw == s.hwnd { return; }
        let mut r: RECT = mem::zeroed();
        GetWindowRect(hw, &mut r);
        if r.right - r.left < GetSystemMetrics(0) || r.bottom - r.top < GetSystemMetrics(1) { return; }
        let pid = fg_pid();
        let Some(path) = proc_path(pid) else { return };
        let l = path.to_lowercase();
        if l.contains("\\windows\\") || BROWSERS.iter().any(|b| l.ends_with(b)) || s.ignore.contains(&l) || l.ends_with("explorer.exe") { return; }
        let exe = l.rsplit('\\').next().unwrap_or(&l);
        // Do not suggest a game that is already in the library, even if its Auto-Boost toggle is off.
        if s.games.iter().any(|g| g.matches(Some(&path), exe)) { return; }
        // A held process must not bypass Restore through the fullscreen-app heuristic.
        if s.restore_holds.iter().any(|h| h.pid == pid)
            && restore::blocks_pid(&s.restore_holds, pid, proc_times(pid).map(|t| t.0)) { return; }
        s.heur = Some((pid, path));
    }
}
fn sample_game() {
    let s = st();
    let now = now_ms();
    if let Some(p) = s.pdh.as_ref() { p.collect(); }
    let gt = proc_times(s.gpid);
    let game_cpu = match (gt, s.prev_gcpu) { (Some((_, c)), Some((pc, pt))) if now > pt => Some(((c.saturating_sub(pc)) as f64 / 10_000.0 / (now - pt) as f64 * 100.0 / s.ncpu as f64) as f32), _ => None };
    if let Some((_, c)) = gt { s.prev_gcpu = Some((c, now)); }
    let io = proc_io(s.gpid);
    let io_kbs = match (io, s.prev_io) { (Some((r, w2)), Some((pr, pt))) if now > pt => Some(((r + w2).saturating_sub(pr) as f64 / 1024.0 / ((now - pt) as f64 / 1000.0)) as f32), _ => None };
    if let Some((r, w2)) = io { s.prev_io = Some((r + w2, now)); }
    let pm = proc_mem(s.gpid);
    let pdh = s.pdh.as_ref();
    let fg = s.game_tree.contains(&fg_pid());
    // Busiest process outside the game (% of total CPU, delta since last sample). Only runs while a game session records.
    let top_other = {
        let dt = if s.prev_cpu_ms > 0 && now > s.prev_cpu_ms && now - s.prev_cpu_ms < 5000 { (now - s.prev_cpu_ms) as f64 } else { 0.0 };
        let me = std::process::id();
        let mut cur: std::collections::HashMap<u32, u64> = std::collections::HashMap::new();
        let mut best = 0f64;
        for p in procs() {
            if p.pid <= 4 || p.pid == me || s.game_tree.contains(&p.pid) { continue; }
            if let Some((_, c)) = proc_times(p.pid) {
                if dt > 0.0 { if let Some(&pc) = s.prev_cpu_map.get(&p.pid) { let pct = c.saturating_sub(pc) as f64 / 10_000.0 / dt * 100.0 / s.ncpu.max(1) as f64; if pct > best { best = pct; } } }
                cur.insert(p.pid, c);
            }
        }
        s.prev_cpu_map = cur; s.prev_cpu_ms = now;
        if dt > 0.0 { Some(best as f32) } else { None }
    };
    // V12.1.5 provenance: read each PDH metric ONCE as Result<value, ReadStatus>; the Sample keeps the value, `why` keeps the cause.
    let gpid = s.gpid;
    let rd = |f: &dyn Fn(&Pdh) -> Result<f64, ReadStatus>| -> Result<f64, ReadStatus> { match pdh { Some(p) => f(p), None => Err(ReadStatus::NotOpened) } };
    let (r_core, r_pr, r_dl, r_dq, r_dw) = (rd(&|p| p.max_core_st()), rd(&|p| p.value_st(p.page_reads)), rd(&|p| p.dvalue_st(p.disk_lat)), rd(&|p| p.dvalue_st(p.disk_q)), rd(&|p| p.dvalue_st(p.disk_wlat)));
    let (r_gpu, r_dpc, r_int) = (rd(&|p| p.gpu_3d_st(gpid)), rd(&|p| p.value_st(p.dpc)), rd(&|p| p.value_st(p.intr)));
    let mut why = Provenance::default();
    for (id, r) in [(MetricId::CpuMaxCorePct, &r_core), (MetricId::PageReadsPerSec, &r_pr), (MetricId::VolReadLatencyMs, &r_dl), (MetricId::VolQueueLength, &r_dq), (MetricId::VolWriteLatencyMs, &r_dw),
                    (MetricId::ProcGpu3dPct, &r_gpu), (MetricId::DpcTimePct, &r_dpc), (MetricId::InterruptTimePct, &r_int)] { why.note(id, r); }
    let mark = s.mark_next; s.mark_next = false;
    let smp = Sample {
        t_ms: now - s.started_ms, cpu: s.cpu, max_core: r_core.ok().map(|v| v as f32), game_cpu, avail_mb: s.avail_mb,
        commit_pct: s.commit.map(|c| (c.0 * 100.0 / c.1.max(0.1)) as f32), game_ws_mb: pm.map(|m| m.ws / 1048576), game_priv_mb: pm.map(|m| m.private / 1048576),
        page_reads: r_pr.ok().map(|v| v as f32), disk_lat_ms: r_dl.ok().map(|v| (v * 1000.0) as f32), disk_queue: r_dq.ok().map(|v| v as f32),
        gpu_util: r_gpu.ok().map(|v| v as f32), game_io_kbs: io_kbs, top_other_cpu: top_other, fg, mark,
        // V12.1: DPC/interrupt are system-wide PDH percentages; write latency is seconds -> ms like read latency; vol None = unknown drive.
        dpc_pct: r_dpc.ok().map(|v| v as f32), int_pct: r_int.ok().map(|v| v as f32),
        disk_write_ms: r_dw.ok().map(|v| (v * 1000.0) as f32), vol: if pdh.map_or(false, |p| p.drive_verified() == Some(true)) { s.gdrive } else { None },
    };
    s.ring.push(smp);
    pulse_snapshot(&smp, &why);
    s.sess_n += 1;
    if s.sess_n % s.sess_stride == 0 { s.sess.push(smp); if s.sess.len() > 7200 { s.sess = s.sess.iter().step_by(2).copied().collect(); s.sess_stride *= 2; } }
    if opt(O_RECORD) && !s.sess_path.is_empty() { s.sess_buf.push_str(&smp.csv()); s.sess_buf.push('\n'); if s.sess_n % 30 == 0 { flush_session(); } }
    if let Some((t, unix)) = s.mark_at { if s.tick >= t + 6 { s.mark_at = None; post(Job::Incident(worker::IncidentReq { samples: s.ring.last_n(66), game: s.gname.clone(), mark_unix: unix })); } }
    if s.tick % 5 == 0 { s.browsers_open = procs().iter().any(|p| BROWSERS.contains(&p.name.to_lowercase().as_str())); }
    if let (false, Some(a)) = (s.warned, s.avail_mb) { if a < 700 { s.warned = true; balloon("Memory is very low", &format!("Only {} MB available while playing. Close a browser or check Black Box.", a)); } }
}
/// V12.1 Pulse hardware facts (slow-changing). Unknown stays None; OS/CPU strings are not read here (registry work on the UI thread).
fn pulse_hw(drive: Option<char>) -> HardwareFacts {
    let s = st();
    let volumes = drive.map(|l| { let d = disk_free(&format!("{}:\\", l)); VolumeFacts { letter: l, total_bytes: d.map(|x| x.1), free_bytes: d.map(|x| x.0), rotational: None, hosts_pagefile: None } }).into_iter().collect();
    HardwareFacts { logical_cores: if s.ncpu > 0 { Some(s.ncpu) } else { None }, ram_total_bytes: s.mem_raw.map(|m| m.0), elevated: Some(s.elevated), volumes, ..Default::default() }
}
const PULSE_HIST: usize = 30;
/// Builds the canonical context for this tick from the live readers (Sample + same-tick Mem/Perf + Lists) and keeps a bounded history.
/// Observation only: nothing here decides or changes anything. Contradictions are logged (max 5 lines per session) for field verification.
fn pulse_snapshot(smp: &Sample, why: &Provenance) {
    let s = st();
    let lists = match (s.lists, s.lists_ms.and_then(|t| t.checked_sub(s.started_ms))) {
        (Some(l), Some(t)) => Some((t, l.free_mb << 20, l.standby_mb << 20, l.modified_mb << 20)),
        _ => None,
    };
    let x = Extras { mem_total: s.mem_raw.map(|m| m.0), mem_load_pct: s.mem_raw.map(|m| m.1), commit_used: s.commit_raw.map(|c| c.0), commit_limit: s.commit_raw.map(|c| c.1), lists };
    let ctx = boostopia::core::pulse::from_live_with(smp, Some((s.gpid, s.gcreated)), &x, why, s.pulse_hw.clone());
    let c = ctx.contradictions();
    if !c.is_empty() && s.pulse_logged < 5 { s.pulse_logged += 1; log(&format!("pulse: data-quality contradiction at {} s: {:?}", smp.t_ms / 1000, c)); }
    if s.pulse.len() >= PULSE_HIST { s.pulse.pop_front(); }
    s.pulse.push_back(ctx);
}
fn mark_lag() {
    let s = st();
    if !s.boosted { say("Black Box only records during a game session."); return; }
    if s.mark_at.is_some() { return; }
    s.mark_next = true;
    s.mark_at = Some((s.tick, unix_now()));
    sfx(0);
    say("Lag marked - analysing the last 60 s (+6 s after)…");
}
fn close_browsers() -> u32 {
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        let mut pid = 0u32; GetWindowThreadProcessId(h, &mut pid);
        let v = &mut *(lp as *mut (Vec<u32>, u32));
        if IsWindowVisible(h) != 0 && GetWindow(h, 4) == 0 && v.0.contains(&pid) { PostMessageW(h, 0x0010, 0, 0); v.1 += 1; }
        1
    }
    let pids: Vec<u32> = procs().into_iter().filter(|p| BROWSERS.contains(&p.name.to_lowercase().as_str())).map(|p| p.pid).collect();
    let mut data = (pids, 0u32);
    unsafe { EnumWindows(Some(cb), &mut data as *mut _ as isize); }
    data.1
}

// ---------------- Project Zomboid ----------------
fn pz_find() {
    let s = st();
    s.pz_checked = true;
    let mut libs = vec![];
    if let Some(sp) = reg_text(false, "Software\\Valve\\Steam", "SteamPath") {
        let sp = sp.replace('/', "\\");
        libs.push(sp.clone());
        if let Ok(v) = fs::read_to_string(format!("{}\\steamapps\\libraryfolders.vdf", sp)) { libs.extend(parse::steam_library_paths(&v)); }
    }
    for l in libs {
        let p = format!("{}\\steamapps\\common\\ProjectZomboid\\ProjectZomboid64.json", l.trim_end_matches('\\'));
        if let Ok(t) = fs::read_to_string(&p) {
            s.pz_path = p;
            if let Ok((a, b)) = parse::xmx_span(&t) { s.pz_cur = t[a..b].to_string(); if let Some(mb) = parse::xmx_mb(&s.pz_cur) { s.pz_gb = ((mb / 1024) as u32).clamp(1, 16); } }
            return;
        }
    }
}

// ---------------- actions ----------------
fn dispatch(a: Act) {
    if st().closing != 0 { return; } // shutting down: accept no new actions
    let s = st();
    match a {
        Act::Tab(i) => show_page(i),
        Act::Utilities => {
            s.drawer = if s.drawer == 1 { 0 } else { 1 };
            s.focus_point = None;
            redraw();
        }
        Act::QuickAccess => {
            s.drawer = if s.drawer == 2 { 0 } else { 2 };
            s.focus_point = None;
            redraw();
        }
        Act::DrawerClose => { s.drawer = 0; s.focus_point = None; redraw(); }
        Act::SettingsTab(tab) => { s.settings_tab = tab.min(5); set("settings_tab", &s.settings_tab.to_string()); }
        Act::GreetingNext => {
            let previous = s.kv.u32_or("last_intro_index", u32::MAX) as usize;
            let seed = now_ms().wrapping_add(unix_now() as u64).wrapping_add(std::process::id() as u64);
            let copy = boostopia::core::presentation::launch_copy(seed, previous);
            s.welcome_greeting = copy.greeting.to_string();
            s.welcome_detail = copy.support.to_string();
            s.sidebar_tagline = copy.sidebar.to_string();
            set("last_intro_index", &copy.index.to_string());
            say("A new local greeting has been selected.");
        }
        Act::ActivateFocused => activate_focused(),
        Act::Back => {
            if s.drawer != 0 {
                s.drawer = 0;
                s.focus_point = None;
                redraw();
            } else {
                let current = s.page;
                let target = if s.previous_page != current && s.previous_page < shell::NAV_ITEMS.len() { s.previous_page } else { 0 };
                show_page(target);
            }
        }
        Act::Season(i) => {
            s.accent = 7;
            s.season_override = i.min(4) as u8;
            set("accent", "7");
            set("season_override", &s.season_override.to_string());
            unsafe { apply_caption(); }
            say(match s.season_override {
                1 => "Redline edition selected.",
                2 => "Christmas edition selected.",
                3 => "Halloween edition selected.",
                _ => "Harvest edition selected.",
            });
        }
        Act::FollowCalendar => {
            s.accent = 7;
            s.season_override = 0;
            set("accent", "7");
            set("season_override", "0");
            unsafe { apply_caption(); }
            say("Seasonal appearance now follows the local Windows calendar.");
        }
        Act::SeasonCycle => {
            s.accent = 7;
            s.season_override = (s.season_override % 4) + 1;
            set("accent", "7");
            set("season_override", &s.season_override.to_string());
            unsafe { apply_caption(); }
            say("Seasonal appearance changed.");
        }
        Act::SeasonRegion(i) => {
            s.season_region = i.min(1) as u8;
            set("season_region", &s.season_region.to_string());
            unsafe { apply_caption(); }
            say(if s.season_region == 0 {
                "US Thanksgiving calendar selected."
            } else {
                "Canadian Thanksgiving calendar selected."
            });
        }
        Act::FontStyle(i) => {
            s.font_style = i.min(3);
            set("font_style", &s.font_style.to_string());
            unsafe { apply_size(false); }
        }
        Act::MotionStyle(i) => {
            s.motion_style = i.min(2);
            set("motion_style", &s.motion_style.to_string());
        }
        Act::NavGroupToggle(group) => {
            if group < 6 {
                s.nav_collapsed ^= 1 << group;
                set("nav_collapsed", &s.nav_collapsed.to_string());
                unsafe { refresh_layout(s.hwnd); }
            }
        }
        Act::NavCompact => {
            s.nav_compact_user = !s.nav_compact_user;
            set("nav_compact", if s.nav_compact_user { "1" } else { "0" });
            s.nav_scroll = 0;
            unsafe { refresh_layout(s.hwnd); }
        }
        Act::Boost => {
            let ps = procs();
            if let Some((pid, path, i)) = s.games.iter().enumerate().find_map(|(i, g)| ps.iter().find(|p| p.name.to_lowercase() == g.exe()).and_then(|p| { let path = proc_path(p.pid); if g.matches(path.as_deref(), &p.name.to_lowercase()) { Some((p.pid, path.unwrap_or_default(), i)) } else { None } })) {
                if let Some(hold) = boost_start(pid, &path, Some(i), None) { clear_restore_hold_for(hold); }
            } else { unsafe { pick_running(true); } }
        }
        Act::Restore => {
            if s.boosted {
                let hold = RestoreHold::new(s.gpid, s.gcreated);
                if restore::add_hold(&mut s.restore_holds, hold) { persist_restore_holds(); }
            }
            s.heur = None;
            boost_stop("you pressed Restore");
        }
        Act::CloseBrowsers => { let n = close_browsers(); say(format!("Asked {} browser window(s) to close politely (tabs are restored next time).", n)); }
        Act::MarkLag => mark_lag(),
        Act::Auto => { s.auto = !s.auto; set("auto", if s.auto { "1" } else { "0" }); }
        Act::Focus(b) => { s.opts[O_FOCUS] = b; set(OPTS[O_FOCUS].0, if b { "1" } else { "0" }); }
        Act::AddGame => unsafe {
            if let Some(p) = pick_file("Pick your game's .exe", "Programs (*.exe)\0*.exe\0\0") {
                if !p.to_lowercase().ends_with(".exe") { msgbox("Please pick the game's .exe file."); return; }
                if profiles::add(&mut st().games, Game::new(&p, "", "manual")) { save_games(); say(format!("Added {}.", p.rsplit('\\').next().unwrap_or(&p))); } else { say("Already in your list."); }
            }
        },
        Act::ScanGames => {
            // Explicit rescan refreshes local artwork associations too.
            s.steam_artwork_paths.clear();
            say("Scanning Steam / Epic / GOG libraries…");
            post(Job::ScanGames);
        }
        Act::PickRunning => unsafe { pick_running(false); },
        // The click target carries the game's identity (hash of its normalized exe path), and the selection
        // is stored as that path: neither depends on the game's position in the list.
        Act::SelGame(id) => {
            if let Some(i) = gamegrid::find_by_id(&s.games, id) {
                s.sel_game = Some(gamegrid::key(&s.games[i]));
                if !s.reduced_motion {
                    s.library_anim_started = now_ms();
                    unsafe { SetTimer(s.hwnd, 3, 16, None); }
                } else {
                    s.library_anim_started = 0;
                }
            }
        }
        Act::LibraryMove(delta) => {
            if !s.games.is_empty() {
                let current = s.sel_game.as_deref()
                    .and_then(|k| gamegrid::find_by_key(&s.games, k))
                    .unwrap_or(0);
                let next = (current as i32 + delta as i32).clamp(0, s.games.len() as i32 - 1) as usize;
                s.sel_game = Some(gamegrid::key(&s.games[next]));
                let slots = s.library_page_size.max(1);
                let max_start = s.games.len().saturating_sub(slots);
                if next < s.library_offset {
                    s.library_offset = next;
                } else if next >= s.library_offset + slots {
                    s.library_offset = (next + 1 - slots).min(max_start);
                }
                if !s.reduced_motion {
                    s.library_anim_started = now_ms();
                    unsafe { SetTimer(s.hwnd, 3, 16, None); }
                } else {
                    s.library_anim_started = 0;
                }
            }
        }
        Act::LaunchGame(id) => unsafe {
            let Some(game) = s.games.iter().find(|g| gamegrid::id_of(g) == id).cloned() else { return; };
            if game.name_only() {
                say("This is a legacy name-only profile. Re-add it with the exact executable path before launching.");
                return;
            }
            if !std::path::Path::new(&game.path).is_file() {
                say("The registered executable could not be found. Re-add the game or check its install folder.");
                return;
            }
            let executable = w(&game.path);
            let working_dir = game.path.rsplit_once('\\').map(|(dir, _)| w(dir));
            let result = ShellExecuteW(
                s.hwnd,
                w("open").as_ptr(),
                executable.as_ptr(),
                ptr::null(),
                working_dir.as_ref().map(|v| v.as_ptr()).unwrap_or(ptr::null()),
                1,
            );
            if result as isize > 32 {
                say(format!("Started {} directly. Some store games may still require their original launcher.", game.display()));
            } else {
                say("Windows could not start this executable. Try launching it from its original store launcher.");
            }
        },
        Act::Artwork(id) => unsafe {
            if gamegrid::find_by_id(&s.games, id).is_none() {
                return;
            }
            if let Some(source) = pick_file("Choose a game cover (BMP)", "Bitmap images (*.bmp)\0*.bmp\0\0") {
                if !source.to_ascii_lowercase().ends_with(".bmp") {
                    say("Please choose a BMP image. PNG/JPEG artwork is not supported by this first local-cover importer.");
                    return;
                }
                match fs::metadata(&source) {
                    Ok(meta) if meta.len() > 25 * 1024 * 1024 => {
                        say("That cover is too large. Choose a BMP under 25 MB.");
                        return;
                    }
                    Ok(meta) if meta.len() > 0 => {}
                    _ => {
                        say("Could not read that image file.");
                        return;
                    }
                }
                let folder = format!("{}\\artwork", win::data_dir());
                let target = format!("{}\\{:016x}.bmp", folder, id);
                clear_artwork_cache_entry(id);
                if let Err(e) = fs::create_dir_all(&folder).and_then(|_| fs::copy(&source, &target).map(|_| ())) {
                    say(format!("Could not save cover art: {}", e));
                } else {
                    say("Game cover saved locally.");
                }
            }
        },
        Act::RemoveGame(i) => {
            if i < s.games.len() && confirm(&format!("Remove {} from your games?", s.games[i].display())) {
                let k = gamegrid::key(&s.games[i]);
                let id = gamegrid::id_of(&s.games[i]);
                s.games.remove(i);
                s.sel_game = gamegrid::after_remove(s.sel_game.take(), &k);
                clear_artwork_cache_entry(id);
                s.steam_artwork_paths.remove(&id);
                let cover_path = format!("{}\\artwork\\{:016x}.bmp", win::data_dir(), id);
                let _ = fs::remove_file(cover_path);
                save_games();
            }
        }
        Act::GameFlag(i, k) => {
            let Some(g) = s.games.get_mut(i) else { return };
            match k { 0 => g.auto = !g.auto, 1 => g.high_perf = !g.high_perf, 2 => g.above_normal = !g.above_normal, 3 => g.lower_bg = !g.lower_bg, _ => {
                if g.name_only() { say("Re-add this game with its exact .exe first."); return; }
                let on = !g.dumps;
                post(Job::Cmds(vec![Cmd::Wer { exe: g.exe().to_string(), on, folder: format!("{}\\dumps", data_dir()) }]));
                g.dumps = on;
            } }
            save_games();
        }
        Act::OpenGameFolder(i) => { if let Some(g) = s.games.get(i) { if let Some((d, _)) = g.path.rsplit_once('\\') { shell_open(d, None); } } }
        Act::HeurAdd => {
            if let Some((pid, p)) = s.heur.take() {
                profiles::add(&mut s.games, Game::new(&p, "", "running"));
                save_games();
                let normalized = profiles::normalize(&p);
                let i = s.games.iter().position(|g| g.path == normalized);
                if let Some(hold) = boost_start(pid, &p, i, None) { clear_restore_hold_for(hold); }
            }
        }
        Act::HeurIgnore => { if let Some((_, p)) = s.heur.take() { s.ignore.push(p.to_lowercase()); set("ignore", &s.ignore.join("|")); } }
        Act::PzDown => { s.pz_gb = s.pz_gb.saturating_sub(1).max(2); }
        Act::PzUp => { s.pz_gb = (s.pz_gb + 1).min(parse::pz_heap_max_gb(s.ram_total)); }
        Act::PzApply => { if !s.pz_path.is_empty() { post(Job::Cmds(vec![Cmd::Pz { path: s.pz_path.clone(), gb: s.pz_gb }])); s.pz_cur = format!("-Xmx{}g", s.pz_gb); s.pz_note = format!("Set to {} GB (backup + journal). Restart the game to use it.", s.pz_gb); } }
        Act::PzRestore => { post(Job::Cmds(vec![Cmd::PzRestore])); s.pz_note = "Restoring the original value…".into(); }
        Act::PzFind => pz_find(),
        Act::BbIncidents => { let d = format!("{}\\incidents", data_dir()); let _ = fs::create_dir_all(&d); shell_open(&d, None); }
        Act::BbSessions => { let d = format!("{}\\sessions", data_dir()); let _ = fs::create_dir_all(&d); shell_open(&d, None); }
        Act::BbImport(slot) => unsafe { if let Some(p) = pick_file("PresentMon CSV", "CSV (*.csv)\0*.csv\0\0") { s.frame_err.clear(); post(Job::PresentMon { path: p, slot }); } },
        Act::BbReport => { if let Some((_, p)) = &s.incident { shell_open(p, None); } }
        Act::AcToggle(k) => {
            let c = &mut s.ac;
            match k { 0 => c.enabled = !c.enabled, 1 => c.avail_on = !c.avail_on, 2 => c.commit_on = !c.commit_on, 3 => c.standby_on = !c.standby_on, 4 => c.on_game_exit = !c.on_game_exit, 5 => c.need_hardfaults = !c.need_hardfaults,
                6 => c.trim = !c.trim, 7 => c.temp = !c.temp, 8 => { if !c.bin && !confirm("Empty the Recycle Bin automatically? Deleted files can no longer be recovered from it.") { return; } c.bin = !c.bin }, 9 => c.dns = !c.dns, 10 => c.notify = !c.notify, _ => c.enabled = false }
            s.acs = Default::default();
            save_ac();
        }
        Act::AcStep(k, d) => {
            let c = &mut s.ac; let d = d as i64;
            let st = |v: &mut u32, step: i64, lo: i64, hi: i64| *v = (*v as i64 + step).clamp(lo, hi) as u32;
            match k { 0 => st(&mut c.avail_mb, d * 100, 300, 8000), 1 => st(&mut c.commit_pct, d * 5, 50, 98), 2 => st(&mut c.standby_mb, d * 256, 256, 16384), 3 => st(&mut c.standby_free_mb, d * 128, 128, 8192), 4 => st(&mut c.sustain_s, d * 5, 5, 300), 5 => st(&mut c.cooldown_min, d, 1, 240), _ => st(&mut c.hardfault_rate, d * 50, 50, 5000) }
            save_ac();
        }
        Act::AcMode(m) => { s.ac.game_mode = GameMode::from_u32(m as u32); save_ac(); }
        Act::AcStandby(m) => { s.ac.standby = Standby::from_u32(m as u32); save_ac(); }
        Act::AcPreset(p) => { let keep = (s.ac.trim, s.ac.temp, s.ac.dns); s.ac = Cfg::preset(p as u32); if p == 1 { s.ac.trim = keep.0; s.ac.temp = keep.1; s.ac.dns = keep.2; } s.acs = Default::default(); save_ac(); say(format!("Auto-Clean: {} preset on.", if p == 1 { "Gentle" } else { "Gamer" })); }
        Act::AcInterval(i) => { s.ac.interval_min = pages_b::INTERVALS[i as usize % 5]; s.acs = Default::default(); save_ac(); }
        Act::AcRunNow => { let c = s.ac.clone(); let p = Plan { trigger: Trigger::Manual, standby: if c.standby == Standby::Off { Standby::Low } else { c.standby }, trim: c.trim || !s.boosted, temp: c.temp, bin: false, dns: c.dns, reason: "you asked".into(), in_game: s.boosted }; say("Cleaning…"); run_ac(p, true); }
        Act::AcAddExcl => unsafe { let apps = running_apps(); let names: Vec<String> = apps.iter().map(|a| a.1.to_lowercase()).collect(); if let Some(i) = menu(&names) { if !s.excl.contains(&names[i]) { s.excl.push(names[i].clone()); save_ac(); } } },
        Act::AcRemoveExcl(i) => { if i < s.excl.len() { s.excl.remove(i); save_ac(); } }
        Act::CleanScan => { s.clean_busy = true; post(Job::CleanPreview); }
        Act::CleanSel(i) => { let id = boostopia::core::cleanup::CATS[i].id.to_string(); if let Some(p) = s.clean_sel.iter().position(|x| *x == id) { s.clean_sel.remove(p); } else { s.clean_sel.push(id); } set("clean_sel", &s.clean_sel.join("|")); }
        Act::CleanGo => {
            if s.clean_sel.is_empty() { say("Pick at least one category."); return; }
            if s.clean.is_empty() { say("Scan sizes first so you can see what will be deleted."); return; }
            let total: u64 = s.clean.iter().filter(|c| s.clean_sel.contains(&c.0)).map(|c| c.1).sum();
            if !confirm(&format!("Permanently delete {} from the selected categories? Files in use are skipped.", boostopia::core::cleanup::fmt_bytes(total))) { return; }
            s.clean_busy = true; post(Job::Cmds(vec![Cmd::Clean { cats: s.clean_sel.clone() }]));
        }
        Act::TrimNow => { run_ac(manual_plan(Standby::Off, true, false), true); say("Trimming background apps…"); }
        Act::PurgeNow => { run_ac(manual_plan(Standby::Full, false, false), true); say("Purging the standby list…"); }
        Act::Tw(i) => { let on = !s.tw.get(i).map(|v| v.owned).unwrap_or(false); s.busy += 1; post(Job::Cmds(vec![Cmd::Tweak { id: TWEAKS[i].id.into(), on }])); }
        Act::ApplyRec => {
            let cmds: Vec<Cmd> = TWEAKS.iter().enumerate().filter(|(i, t)| t.rec && !s.tw.get(*i).map(|v| v.owned || v.already).unwrap_or(false)).map(|(_, t)| Cmd::Tweak { id: t.id.into(), on: true }).collect();
            if cmds.is_empty() { say("All recommended settings are already in place."); return; }
            if confirm(&format!("Apply {} recommended change(s)? Each is journaled and can be undone exactly.", cmds.len())) { s.busy += 1; post(Job::Cmds(cmds)); }
        }
        Act::UndoAll => { if s.jv.active == 0 { say("Nothing to undo."); return; } if confirm("Undo every change Boostopia made? Values you changed yourself since are left alone.") { s.busy += 1; post(Job::Cmds(vec![Cmd::UndoAll])); } }
        Act::ForgetConflicts => { if confirm("Forget the conflicting entries? Boostopia will stop tracking them (your current values stay).") { post(Job::Cmds(vec![Cmd::ForgetConflicts])); } }
        Act::StartupLoad => { s.startup_loaded = false; post(Job::StartupList); }
        Act::StartupToggle(i) => { if let Some(it) = s.startup.get(i) { post(Job::Cmds(vec![Cmd::Startup { key: it.key.clone() }])); } }
        Act::StartupSettings => { shell_open("ms-settings:startupapps", None); }
        Act::EventsLoad => { s.busy += 1; s.events_loaded = false; post(Job::Events { sessions: session_windows() }); }
        Act::OpenDumps => { shell_open("C:\\Windows\\Minidump", None); let d = format!("{}\\dumps", data_dir()); let _ = fs::create_dir_all(&d); shell_open(&d, None); }
        Act::SysLoad => { s.sys_loading = true; post(Job::SysInfo { game_paths: s.games.iter().map(|g| g.path.clone()).collect() }); }
        Act::OpenCheck(k) => { if let Some(c) = s.sys.as_ref().and_then(|x| x.checks.get(k)) { shell_open(&c.uri, None); } }
        Act::RestorePoint => { say("Creating a restore point (can take a minute)…"); post(Job::Cmds(vec![Cmd::RestorePoint])); }
        Act::OpenRestore => { shell_open("rstrui.exe", None); }
        Act::OpenLog => { let _ = fs::create_dir_all(data_dir()); shell_open(&data_dir(), None); }
        Act::Export => { post(Job::Export { status: format!("RAM {} · auto-clean {} · games {}", s.avail_mb.map(|a| format!("{}% · avail {} MB", s.ram_pct, a)).unwrap_or_else(|| "unavailable".into()), if s.ac.enabled { "on" } else { "off" }, s.games.len()) }); say("Exporting report…"); }
        Act::SelfTest => self_test(),
        Act::RunAsAdmin => {
            if s.elevated { say("Already running in Privileged mode."); return; }
            let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
            unsafe { if ShellExecuteW(0, w("runas").as_ptr(), w(&exe).as_ptr(), w("--restarted").as_ptr(), ptr::null(), 1) as isize > 32 { begin_shutdown(); } }
        }
        Act::Startup(m) => { let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(); post(Job::Cmds(vec![Cmd::Task { mode: m as u32, exe }])); }
        Act::Opt(i) => {
            s.opts[i] = !s.opts[i]; set(OPTS[i].0, if s.opts[i] { "1" } else { "0" });
            if i == O_HOTKEY { hotkey(); }
            if i == O_HEUR && !s.opts[i] { s.heur = None; }
        }
        Act::Theme(i) => { s.cfg[0] = i; set("theme", &i.to_string()); unsafe { apply_caption(); } }
        Act::ThemeMode(i) => { s.theme_mode = i.min(2); set("theme_mode", &s.theme_mode.to_string()); unsafe { apply_caption(); } }
        Act::Accent(i) => { s.accent = i.min(7); set("accent", &s.accent.to_string()); unsafe { apply_caption(); } }
        Act::CustomAccent => unsafe {
            if let Some(value) = custom_hex_dialog(s.custom_accent) {
                s.custom_accent = value;
                s.accent = 5;
                set("custom_accent", &boostopia::core::theme::hex_rgb(value));
                set("accent", "5");
                say(format!("Custom accent applied: {}", boostopia::core::theme::hex_rgb(value)));
                apply_caption();
            }
        }
        Act::Sound(i) => { s.cfg[1] = i; set("sound", &i.to_string()); sfx(0); }
        Act::Size(i) => { s.cfg[2] = i; set("size", &i.to_string()); unsafe { apply_size(false); } }
        Act::Density(i) => { s.density = i.min(1); set("density", &s.density.to_string()); }
        Act::ReducedMotion => { s.reduced_motion = !s.reduced_motion; set("reduced_motion", if s.reduced_motion { "1" } else { "0" }); }
        Act::Mascot => { s.cfg[3] ^= 1; set("mascot", &s.cfg[3].to_string()); }
        Act::Welcome => { s.welcome = true; }
        Act::WelcomeDone => { s.welcome = false; set("welcomed", "1"); show_page(0); }
    }
}
unsafe fn pick_running(boost: bool) {
    let apps = running_apps();
    let items: Vec<String> = apps.iter().map(|a| a.1.clone()).collect();
    if items.is_empty() { say("No large running apps found."); return; }
    if let Some(i) = menu(&items) {
        let (pid, _, path) = apps[i].clone();
        let s = st();
        profiles::add(&mut s.games, Game::new(&path, "", "running"));
        save_games();
        let gi = s.games.iter().position(|g| g.path == profiles::normalize(&path));
        if boost {
            if let Some(hold) = boost_start(pid, &path, gi, None) { clear_restore_hold_for(hold); }
        } else { say(format!("Added {}.", apps[i].1)); }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XInputGamepad { buttons: u16, left_trigger: u8, right_trigger: u8, thumb_lx: i16, thumb_ly: i16, thumb_rx: i16, thumb_ry: i16 }
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XInputState { packet_number: u32, gamepad: XInputGamepad }
type XInputGetState = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
static XINPUT_GET_STATE: std::sync::OnceLock<Option<XInputGetState>> = std::sync::OnceLock::new();
const PAD_DPAD_UP: u16 = 0x0001;
const PAD_DPAD_DOWN: u16 = 0x0002;
const PAD_DPAD_LEFT: u16 = 0x0004;
const PAD_DPAD_RIGHT: u16 = 0x0008;
const PAD_A: u16 = 0x1000;
const PAD_B: u16 = 0x2000;
const PAD_X: u16 = 0x4000;
const PAD_Y: u16 = 0x8000;

fn gamepad_function() -> Option<XInputGetState> {
    *XINPUT_GET_STATE.get_or_init(|| unsafe {
        win::dynf::<XInputGetState>("xinput1_4.dll", "XInputGetState")
            .or_else(|| win::dynf::<XInputGetState>("xinput1_3.dll", "XInputGetState"))
            .or_else(|| win::dynf::<XInputGetState>("xinput9_1_0.dll", "XInputGetState"))
    })
}

fn move_focus(dx: i32, dy: i32) {
    let hits = st().hits.clone();
    if hits.is_empty() { return; }
    let current_point = st().focus_point.or_else(|| {
        let h = st().hot;
        (h >= 0).then(|| {
            let r = hits.get(h as usize).copied().unwrap_or(hits[0]);
            (r.0 + r.2 / 2, r.1 + r.3 / 2)
        })
    });
    let current = current_point.and_then(|(x, y)| hits.iter().rposition(|r| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3));
    let (cx, cy) = current.map(|i| (hits[i].0 + hits[i].2 / 2, hits[i].1 + hits[i].3 / 2)).unwrap_or((hits[0].0 + hits[0].2 / 2, hits[0].1 + hits[0].3 / 2));
    let candidate = hits.iter().enumerate().filter_map(|(i, r)| {
        let (x, y) = (r.0 + r.2 / 2, r.1 + r.3 / 2);
        let (primary, cross) = if dx != 0 { ((x - cx) * dx, (y - cy).abs()) } else { ((y - cy) * dy, (x - cx).abs()) };
        if primary <= 3 || current == Some(i) { return None; }
        Some((i, primary.saturating_mul(4).saturating_add(cross)))
    }).min_by_key(|x| x.1);
    let index = candidate.map(|x| x.0).or_else(|| current.map(|i| (i + 1) % hits.len())).unwrap_or(0);
    let r = hits[index];
    let s = st();
    s.focus_point = Some((r.0 + r.2 / 2, r.1 + r.3 / 2));
    s.hot = index as i32;
    redraw();
}

fn activate_focused() {
    let point = st().focus_point.or_else(|| {
        let s = st();
        if s.hot >= 0 {
            let r = s.hits.get(s.hot as usize).copied()?;
            Some((r.0 + r.2 / 2, r.1 + r.3 / 2))
        } else {
            let r = s.hits.first().copied()?;
            Some((r.0 + r.2 / 2, r.1 + r.3 / 2))
        }
    });
    let Some((x, y)) = point else { return; };
    let index = hit_at(x, y);
    if index >= 0 {
        let action = st().hits[index as usize].4;
        if !matches!(action, Act::Sound(_)) { sfx(0); }
        dispatch(action);
        redraw();
    }
}

fn poll_gamepad() {
    if unsafe { GetForegroundWindow() } != st().hwnd { return; }
    let Some(get_state) = gamepad_function() else { return; };
    let mut state = XInputState::default();
    let result = unsafe { get_state(0, &mut state) };
    if result != 0 {
        let s = st(); s.gamepad_connected = false; s.gamepad_buttons = 0; return;
    }
    let pressed = {
        let s = st();
        let buttons = state.gamepad.buttons;
        let pressed = buttons & !s.gamepad_buttons;
        s.gamepad_buttons = buttons;
        s.gamepad_connected = true;
        pressed
    };
    if pressed & PAD_DPAD_UP != 0 { move_focus(0, -1); }
    if pressed & PAD_DPAD_DOWN != 0 { move_focus(0, 1); }
    if pressed & PAD_DPAD_LEFT != 0 { move_focus(-1, 0); }
    if pressed & PAD_DPAD_RIGHT != 0 { move_focus(1, 0); }
    if pressed & PAD_A != 0 { activate_focused(); }
    if pressed & PAD_B != 0 { dispatch(Act::Back); }
    if pressed & PAD_X != 0 {
        let s = st();
        let (_, action) = page_x_action(s.page, s.boosted, s.welcome);
        dispatch(action);
    }
    if pressed & PAD_Y != 0 {
        let (_, action) = page_y_action(st().page);
        dispatch(action);
    }
}

fn self_test() {
    use boostopia::core::journal::RegVal;
    let p = "Software\\Boostopia\\SelfTest";
    let mut ok = vec![];
    let r1 = reg_write(false, p, "dw", &RegVal::dword(0xB005)).is_ok() && reg_dword(false, p, "dw") == Some(0xB005);
    ok.push(format!("DWORD write/read: {}", if r1 { "ok" } else { "FAILED" }));
    let r2 = reg_write(false, p, "sz", &RegVal::sz("boost")).is_ok() && reg_text(false, p, "sz").as_deref() == Some("boost");
    ok.push(format!("String write/read: {}", if r2 { "ok" } else { "FAILED" }));
    let r3 = reg_write(false, p, "dw", &RegVal::Absent).is_ok() && reg_write(false, p, "sz", &RegVal::Absent).is_ok() && reg_read(false, p, "dw").map(|v| v == RegVal::Absent).unwrap_or(true);
    ok.push(format!("Delete (restore 'absent'): {}", if r3 { "ok" } else { "FAILED" }));
    let _ = reg_delete_key_if_empty(false, p);
    let j = exec::load_journal();
    ok.push(format!("Journal readable: {} entries, {} bad line(s)", j.entries.len(), j.bad_lines));
    ok.push(format!("Memory lists API: {}", if mem_lists(st().page_size).is_some() { "available" } else { "unavailable (standby numbers hidden)" }));
    let m = ok.join("\n");
    log(&format!("self-test: {}", m.replace('\n', "; ")));
    msgbox(&format!("Self-test\n\n{}", m));
}
fn hotkey() { unsafe { UnregisterHotKey(st().hwnd, 1); if opt(O_HOTKEY) && RegisterHotKey(st().hwnd, 1, 0x4003, 0x42) == 0 { log("hotkey Ctrl+Alt+B is taken by another app"); } } }
fn show_page(i: usize) {
    let s = st();
    s.drawer = 0;
    let next = i.min(shell::NAV_ITEMS.len() - 1);
    if next != s.page {
        s.previous_page = s.page;
        s.nav_transition_from = s.page;
        s.nav_transition_to = next;
        s.focus_point = None;
        let duration = boostopia::core::presentation::transition_ms(s.motion_style, s.reduced_motion);
        if duration > 0 {
            s.nav_transition_started = now_ms();
            unsafe { SetTimer(s.hwnd, 4, 16, None); }
        } else {
            s.nav_transition_started = 0;
            unsafe { KillTimer(s.hwnd, 4); }
        }
    }
    s.welcome = false; s.page = next;
    match s.page {
        2 => load_sessions(),
        3 => { if s.clean.is_empty() && !s.clean_busy { s.clean_busy = true; post(Job::CleanPreview); } }
        5 => { if !s.startup_loaded { post(Job::StartupList); } }
        7 => { if s.sys.is_none() && !s.sys_loading { dispatch(Act::SysLoad); } }
        8 => post(Job::Refresh),
        _ => {}
    }
    redraw();
}

fn on_result(r: Res) {
    let s = st();
    match r {
        Res::Status(m) => { s.busy = s.busy.saturating_sub(1); s.clean_busy = false; say(m); }
        Res::Popup(m) => { s.busy = s.busy.saturating_sub(1); msgbox(&m); }
        Res::Journal(j) => s.jv = j,
        Res::Tweaks(t) => s.tw = t,
        Res::Task(t) => s.task_mode = t,
        Res::Boost(lines) => { if !lines.is_empty() { say(lines.join(" · ")); } s.boost_lines = lines; }
        Res::AutoClean(rec) => {
            s.ac_running = false;
            if let Some(t) = rec.trigger_kind { autoclean::report(&mut s.acs, t, rec.gain_mb); }
            if s.ac.notify || rec.trigger_kind == Some(Trigger::Manual) { let gain = rec.gain_mb.map(|g| format!("{:+} MB available", g)).unwrap_or_else(|| "available RAM change unavailable".into()); balloon(&format!("Auto-Clean: {}", gain), &rec.result); }
            say(format!("Cleaned: {}.", rec.gain_mb.map(|g| format!("{:+} MB available", g)).unwrap_or_else(|| "available RAM change unavailable".into())));
            s.ac_hist.push(rec); if s.ac_hist.len() > 50 { s.ac_hist.remove(0); }
        }
        Res::Games(c) => unsafe {
            if c.is_empty() {
                say("No installed Steam / Epic / GOG manifests were found. Check that the store libraries are accessible, then open Boostopia's log for scan diagnostics.");
                return;
            }

            // An exact executable path was already confirmed by the user when it was manually
            // added. Enrich that existing profile with its store/AppID provenance without
            // replacing any optimization flags or custom display name.
            let s = st();
            let mut linked = 0usize;
            for game in &c {
                let is_store_source = game.source.starts_with("steam:")
                    || game.source.starts_with("epic:")
                    || game.source.starts_with("gog:");
                if !is_store_source { continue; }
                for path in &game.paths {
                    let candidate = Game::new(path, &game.name, &game.source);
                    if let Some(saved) = s.games.iter_mut().find(|saved| saved.path == candidate.path) {
                        if matches!(saved.source.as_str(), "manual" | "running") {
                            saved.source = candidate.source.clone();
                            if saved.name.trim().is_empty() {
                                saved.name = candidate.name.clone();
                            }
                            linked += 1;
                        }
                    }
                }
            }
            if linked > 0 { save_games(); }

            let mut items = vec![];
            let mut map = vec![];
            for game in &c {
                if game.paths.is_empty() {
                    items.push(format!("{}  -  choose executable…", game.name));
                    map.push((game.name.clone(), game.source.clone(), String::new(), game.install_dir.clone()));
                } else {
                    for path in game.paths.iter().take(2) {
                        let identity = Game::new(path, &game.name, &game.source).path;
                        if s.games.iter().any(|saved| saved.path == identity) {
                            continue;
                        }
                        items.push(format!("{}  -  {}", game.name, path.rsplit('\\').next().unwrap_or(path)));
                        map.push((game.name.clone(), game.source.clone(), path.clone(), game.install_dir.clone()));
                    }
                }
            }

            if items.is_empty() {
                if linked > 0 {
                    say(format!("Linked {} existing game(s) to their local store entries. Existing tuning settings were preserved.", linked));
                } else {
                    say("All discovered games are already in your collection.");
                }
                return;
            }

            if linked > 0 {
                say(format!("Linked {} existing game(s) to their local store entries.", linked));
            }
            if let Some(i) = menu(&items) {
                let (name, source, candidate, install_dir) = &map[i];
                let selected_path = if candidate.is_empty() {
                    pick_file_in(
                        &format!("Choose {}'s game executable", name),
                        "Programs (*.exe)\0*.exe\0\0",
                        Some(install_dir),
                    )
                } else {
                    Some(candidate.clone())
                };
                if let Some(path) = selected_path {
                    if !path.to_ascii_lowercase().ends_with(".exe") {
                        say("Choose the game's .exe file to register it.");
                        return;
                    }
                    if profiles::add(&mut st().games, Game::new(&path, name, source)) {
                        save_games();
                        say(format!("Added {}.", name));
                    } else {
                        say(format!("{} is already in your collection.", name));
                    }
                }
            }
        },
        Res::Clean(v) => { s.clean = v; s.clean_busy = false; }
        Res::CleanDone(m) => { s.clean_busy = false; s.clean_msg = m; }
        Res::Startup(v) => { s.startup = v; s.startup_loaded = true; }
        Res::Events(v, note) => { s.busy = s.busy.saturating_sub(1); s.events = v; s.events_note = note; s.events_loaded = true; }
        Res::Sys(i) => { s.sys = Some(i); s.sys_loading = false; }
        Res::Incident { findings, path, events } => {
            let first = findings.first().map(|f| f.title).unwrap_or("No clear cause");
            balloon("Lag analysed", first);
            if !events.is_empty() { log(&format!("incident events: {}", events.join("; "))); }
            s.incident = Some((findings, path));
            say(format!("Lag analysed: {}", first));
        }
        Res::Exported(p) => { say(format!("Report saved: {}", p)); shell_open(&p, None); }
        Res::Frames { slot, res } => match res { Ok(x) => s.frames[slot.min(1)] = Some(x), Err(e) => s.frame_err = format!("Import failed: {}", e) },
        Res::Elevated(e) => s.elevated = e,
        Res::ShutdownDone { remaining, elevate } => {
            let hw = s.hwnd; let elevated = s.elevated;
            unsafe { KillTimer(hw, 2); }
            if remaining > 0 && !elevate && !elevated {
                let q = format!("{} temporary change(s) need administrator rights to undo, so they were NOT restored yet. They are kept safely in Boostopia's journal.\n\nRestore them now? Windows will ask for permission (UAC).\n\nYes = restore now\nNo = close now; Boostopia retries on the next start (or use Safety > Undo).", remaining);
                if confirm(&q) {
                    st().closing = 2;
                    post(Job::Shutdown { elevate: true });
                    unsafe { SetTimer(hw, 2, 120_000, None); }
                    return;
                }
                log(&format!("shutdown: user declined UAC restore; {} entr(ies) kept in journal", remaining));
            } else if remaining > 0 {
                log(&format!("shutdown: {} entr(ies) still in journal after restore", remaining));
                msgbox(&format!("{} temporary change(s) could not be restored automatically (a UAC prompt may have been declined, or a value was changed outside Boostopia). They are kept in Boostopia's journal. Open Boostopia > Safety to review or undo them.", remaining));
            }
            finish_exit();
        }
    }
    redraw();
}

/// Starts the orderly shutdown handshake. The window stays alive (message loop keeps running) until the
/// worker acknowledges; a bounded timer forces the exit if it never does (journal entries then stay for next start).
fn begin_shutdown() {
    if st().closing != 0 { return; }
    st().closing = 1;
    if st().boosted { boost_stop("Boostopia closed"); } // queues BoostStop + session flush ahead of Shutdown
    post(Job::Shutdown { elevate: false });
    say("Closing: restoring temporary changes...".to_string());
    unsafe { SetTimer(st().hwnd, 2, 15_000, None); }
    redraw();
}
fn shutdown_timeout() {
    log("shutdown: worker did not acknowledge in time; journal entries (if any) stay for recovery on next start");
    finish_exit();
}
fn finish_exit() {
    let hw = st().hwnd;
    unsafe { KillTimer(hw, 2); KillTimer(hw, 1); KillTimer(hw, 3); KillTimer(hw, 4); KillTimer(hw, 5); DestroyWindow(hw); }
}

unsafe fn save_window_placement(hw: HWND) {
    if let Some(full) = st().fullscreen {
        let s = st();
        for (key, value) in [
            ("window_x", full.normal_rect.0), ("window_y", full.normal_rect.1),
            ("window_w", full.normal_rect.2 - full.normal_rect.0), ("window_h", full.normal_rect.3 - full.normal_rect.1),
            ("window_show", full.show_cmd),
        ] { s.kv.set(key, &value.to_string()); }
        save_kv();
        return;
    }
    let mut p: WINDOWPLACEMENT = mem::zeroed();
    p.length = mem::size_of::<WINDOWPLACEMENT>() as u32;
    if GetWindowPlacement(hw, &mut p) == 0 { return; }
    let r = p.rcNormalPosition;
    let s = st();
    for (key, value) in [
        ("window_x", r.left), ("window_y", r.top),
        ("window_w", r.right - r.left), ("window_h", r.bottom - r.top),
        ("window_show", p.showCmd as i32),
    ] { s.kv.set(key, &value.to_string()); }
    save_kv();
}

unsafe fn restore_window_placement(hw: HWND) {
    let s = st();
    let parsed = |key: &str| s.kv.get(key).and_then(|v| v.parse::<i32>().ok());
    let (Some(mut x), Some(mut y), Some(mut w), Some(mut h)) =
        (parsed("window_x"), parsed("window_y"), parsed("window_w"), parsed("window_h")) else {
            let mut r: RECT = mem::zeroed();
            GetWindowRect(hw, &mut r);
            let monitor = MonitorFromWindow(hw, 2);
            let mut info: MONITORINFO = mem::zeroed();
            info.cbSize = mem::size_of::<MONITORINFO>() as u32;
            if monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0 {
                let work = info.rcWork;
                let work_w = (work.right - work.left).max(1);
                let work_h = (work.bottom - work.top).max(1);
                let win_w = (r.right - r.left).max(1).min(work_w);
                let win_h = (r.bottom - r.top).max(1).min(work_h);
                SetWindowPos(hw, 0, work.left + (work_w - win_w) / 2, work.top + (work_h - win_h) / 2, win_w, win_h, 0x14);
            } else {
                let sw = GetSystemMetrics(0); let sh = GetSystemMetrics(1);
                SetWindowPos(hw, 0, (sw - (r.right-r.left))/2, (sh - (r.bottom-r.top))/3, 0, 0, 0x15);
            }
            return;
        };
    w = w.clamp(shell::MIN_CLIENT_W, 5000);
    h = h.clamp(shell::MIN_CLIENT_H, 5000);
    let mut bounds = RECT { left: x, top: y, right: x + w, bottom: y + h };
    let mon = MonitorFromRect(&bounds, 2);
    let mut mi: MONITORINFO = mem::zeroed();
    mi.cbSize = mem::size_of::<MONITORINFO>() as u32;
    if mon != 0 && GetMonitorInfoW(mon, &mut mi) != 0 {
        let work = mi.rcWork;
        let ww = (work.right - work.left).max(1); let wh = (work.bottom - work.top).max(1);
        w = w.min(ww); h = h.min(wh);
        x = x.clamp(work.left - w + 96, work.right - 96);
        y = y.clamp(work.top - h + 64, work.bottom - 64);
        bounds = RECT { left: x, top: y, right: x + w, bottom: y + h };
    }
    let mut p: WINDOWPLACEMENT = mem::zeroed();
    p.length = mem::size_of::<WINDOWPLACEMENT>() as u32;
    p.showCmd = parsed("window_show").unwrap_or(SW_SHOWNORMAL as i32) as u32;
    p.rcNormalPosition = bounds;
    if SetWindowPlacement(hw, &p) == 0 {
        SetWindowPos(hw, 0, x, y, w, h, 0x14);
    }
}

unsafe fn enable_per_monitor_dpi_awareness() {
    // PER_MONITOR_AWARE_V2; resolve dynamically so older Windows versions still start.
    if let Some(set_context) = win::dynf::<unsafe extern "system" fn(isize) -> i32>(
        "user32.dll", "SetProcessDpiAwarenessContext"
    ) {
        let _ = set_context(-4isize);
    }
}

unsafe fn toggle_fullscreen(hw: HWND) {
    if let Some(snapshot) = st().fullscreen.take() {
        SetWindowLongPtrW(hw, -16, snapshot.style);
        SetWindowLongPtrW(hw, -20, snapshot.ex_style);
        let mut p: WINDOWPLACEMENT = mem::zeroed();
        p.length = mem::size_of::<WINDOWPLACEMENT>() as u32;
        p.showCmd = snapshot.show_cmd as u32;
        p.rcNormalPosition = RECT { left: snapshot.normal_rect.0, top: snapshot.normal_rect.1, right: snapshot.normal_rect.2, bottom: snapshot.normal_rect.3 };
        SetWindowPlacement(hw, &p);
        SetWindowPos(hw, 0, 0, 0, 0, 0, 0x27);
        ShowWindow(hw, if snapshot.show_cmd == SW_SHOWMAXIMIZED as i32 { SW_SHOWMAXIMIZED } else { SW_RESTORE });
        refresh_layout(hw);
        redraw();
        return;
    }
    let mut p: WINDOWPLACEMENT = mem::zeroed();
    p.length = mem::size_of::<WINDOWPLACEMENT>() as u32;
    if GetWindowPlacement(hw, &mut p) == 0 { return; }
    let style = GetWindowLongPtrW(hw, -16);
    let ex_style = GetWindowLongPtrW(hw, -20);
    let r = p.rcNormalPosition;
    st().fullscreen = Some(FullscreenSnapshot {
        style,
        ex_style,
        normal_rect: (r.left, r.top, r.right, r.bottom),
        show_cmd: p.showCmd as i32,
    });
    let monitor = MonitorFromWindow(hw, 2);
    let mut mi: MONITORINFO = mem::zeroed();
    mi.cbSize = mem::size_of::<MONITORINFO>() as u32;
    if monitor == 0 || GetMonitorInfoW(monitor, &mut mi) == 0 {
        st().fullscreen = None;
        return;
    }
    SetWindowLongPtrW(hw, -16, 0x8000_0000u32 as isize | 0x1000_0000u32 as isize);
    SetWindowPos(hw, 0, mi.rcMonitor.left, mi.rcMonitor.top,
        mi.rcMonitor.right - mi.rcMonitor.left, mi.rcMonitor.bottom - mi.rcMonitor.top,
        0x20 | 0x04 | 0x10);
    refresh_layout(hw);
    redraw();
}

unsafe extern "system" fn wndproc(hw: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        0x0005 => {
            refresh_layout(hw);
            if wp as u32 == SIZE_MAXIMIZED as u32 && st().fullscreen.is_none() { save_window_placement(hw); }
            redraw();
            0
        }
        0x0024 => {
            let mmi = &mut *(lp as *mut MINMAXINFO);
            let mut r = RECT { left: 0, top: 0, right: d(shell::MIN_CLIENT_W), bottom: d(shell::MIN_CLIENT_H) };
            AdjustWindowRectEx(&mut r, 0x00CF0000, 0, 0);
            mmi.ptMinTrackSize.x = r.right - r.left;
            mmi.ptMinTrackSize.y = r.bottom - r.top;
            0
        }
        0x02E0 => {
            let dpi = (wp & 0xFFFF) as i32;
            if dpi > 0 { st().sys_dpi = dpi; apply_size(false); }
            let suggested = &*(lp as *const RECT);
            SetWindowPos(hw, 0, suggested.left, suggested.top, suggested.right - suggested.left, suggested.bottom - suggested.top, 0x14);
            refresh_layout(hw);
            apply_caption();
            redraw();
            0
        }
        0x0006 => {
            if (wp & 0xFFFF) == 0 {
                KillTimer(hw, 5);
                let s = st(); s.gamepad_buttons = 0; s.gamepad_connected = false;
            } else if st().closing == 0 {
                SetTimer(hw, 5, 33, None);
            }
            0
        }
        0x007E => {
            if st().fullscreen.is_some() {
                let monitor = MonitorFromWindow(hw, 2);
                let mut info: MONITORINFO = mem::zeroed();
                info.cbSize = mem::size_of::<MONITORINFO>() as u32;
                if monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0 {
                    let r = info.rcMonitor;
                    SetWindowPos(hw, 0, r.left, r.top, r.right - r.left, r.bottom - r.top, 0x20 | 0x04 | 0x10);
                }
            }
            refresh_layout(hw);
            redraw();
            0
        }
        0x0232 => { save_window_placement(hw); refresh_layout(hw); 0 }
        0x000F => { paint(hw); 0 }
        0x0014 => 1,
        0x0113 => {
            if wp == 2 {
                shutdown_timeout();
            } else if wp == 3 {
                let s = st();
                if s.library_anim_started == 0 || now_ms().saturating_sub(s.library_anim_started) >= 260 {
                    s.library_anim_started = 0;
                    KillTimer(hw, 3);
                }
                redraw();
            } else if wp == 4 {
                let s = st();
                let duration = boostopia::core::presentation::transition_ms(s.motion_style, s.reduced_motion);
                if duration == 0 || s.nav_transition_started == 0 || now_ms().saturating_sub(s.nav_transition_started) >= duration {
                    s.nav_transition_started = 0;
                    KillTimer(hw, 4);
                }
                redraw();
            } else if wp == 5 {
                if st().closing == 0 { poll_gamepad(); }
            } else if st().closing == 0 {
                on_tick();
            }
            0
        }
        0x0312 => { if st().closing == 0 { mark_lag(); } 0 }
        x if x == worker::WM_RES => { let r = Box::from_raw(lp as *mut Res); on_result(*r); 0 }
        0x0200 => {
            let s = st();
            s.focus_point = None;
            s.mx = ((lp & 0xFFFF) as i16 as i32) * 96 / s.dpi; s.my = (((lp >> 16) & 0xFFFF) as i16 as i32) * 96 / s.dpi;
            if !s.tracking { let mut t = TRACKMOUSEEVENT { cbSize: mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: 2, hwndTrack: hw, dwHoverTime: 0 }; TrackMouseEvent(&mut t); s.tracking = true; }
            let h = hit_at(s.mx, s.my);
            if h != s.hot { s.hot = h; redraw(); }
            0
        }
        0x02A3 => { let s = st(); s.tracking = false; s.mx = -1000; s.my = -1000; s.hot = -1; s.focus_point = None; redraw(); 0 }
        0x0020 => { if (lp & 0xFFFF) == 1 && st().hot >= 0 { SetCursor(LoadCursorW(0, 32649 as *const u16)); 1 } else { DefWindowProcW(hw, m, wp, lp) } }
        0x0201 => {
            let s = st();
            s.focus_point = None;
            s.mx = ((lp & 0xFFFF) as i16 as i32) * 96 / s.dpi; s.my = (((lp >> 16) & 0xFFFF) as i16 as i32) * 96 / s.dpi;
            let i = hit_at(s.mx, s.my);
            if i >= 0 { let a = s.hits[i as usize].4; if !matches!(a, Act::Sound(_)) { sfx(0); } dispatch(a); }
            st().hot = -1; redraw(); 0
        }
        0x020A => {
            let delta = ((wp >> 16) & 0xFFFF) as i16 as i32 / 2;
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt); ScreenToClient(hw, &mut pt);
            let s = st();
            let x = pt.x * 96 / s.dpi.max(1); let y = pt.y * 96 / s.dpi.max(1);
            if x < s.layout.sidebar_w && y >= s.layout.nav_top && y < s.layout.nav_bottom {
                let nav_max = shell::nav_scroll_max(s.layout, 0);
                s.nav_scroll = (s.nav_scroll - delta).clamp(0, nav_max);
            } else {
                let pg = if s.welcome { P_WELCOME } else { s.page };
                s.scroll[pg] -= delta; clamp_scroll();
            }
            redraw(); 0
        }
        0x0100 => {
            let k = wp as u32;
            let repeated = (lp & (1isize << 30)) != 0;
            if k == 0x7A && !repeated { toggle_fullscreen(hw); }
            else if k == 0x1B && st().fullscreen.is_some() { toggle_fullscreen(hw); }
            else if k == 0x09 { move_focus(1, 0); }
            else if k == 0x0D { activate_focused(); }
            else if k == 0x1B { dispatch(Act::Back); }
            else if st().page == 1 && (k == 0x25 || k == 0x27) {
                dispatch(Act::LibraryMove(if k == 0x25 { -1 } else { 1 }));
                redraw();
            }
            else if (0x31..=0x35).contains(&k) { show_page([0usize, 1, 4, 2, 9][(k - 0x31) as usize]); }
            else if k == 0x55 { dispatch(Act::Utilities); }
            else if k == 0x51 { dispatch(Act::QuickAccess); }
            else if (0x25..=0x28).contains(&k) { move_focus(match k { 0x25 => -1, 0x27 => 1, _ => 0 }, match k { 0x26 => -1, 0x28 => 1, _ => 0 }); }
            else if k == 0x22 || k == 0x21 { let s = st(); let pg = if s.welcome { P_WELCOME } else { s.page }; s.scroll[pg] += if k == 0x22 { 400 } else { -400 }; clamp_scroll(); redraw(); }
            0
        }
        0x0111 => {
            match (wp & 0xFFFF) as i32 {
                9001 => { ShowWindow(hw, SW_SHOW); ShowWindow(hw, SW_RESTORE); SetForegroundWindow(hw); }
                9002 => dispatch(Act::AcRunNow),
                9003 => { begin_shutdown(); }
                9004 => dispatch(Act::CloseBrowsers),
                9005 => dispatch(Act::Restore),
                9006 => dispatch(Act::MarkLag),
                _ => {}
            }
            redraw(); 0
        }
        x if x == WM_TRAY => {
            if lp as u32 == 0x205 {
                let mu = CreatePopupMenu();
                AppendMenuW(mu, 0, 9001, w("Open Boostopia").as_ptr());
                AppendMenuW(mu, 0, 9002, w("Clean now").as_ptr());
                if st().boosted { AppendMenuW(mu, 0, 9006, w("Mark lag (Ctrl+Alt+B)").as_ptr()); AppendMenuW(mu, 0, 9004, w("Close browsers").as_ptr()); AppendMenuW(mu, 0, 9005, w("Restore normal").as_ptr()); }
                AppendMenuW(mu, 0, 9003, w("Quit Boostopia").as_ptr());
                let mut pt = POINT { x: 0, y: 0 }; GetCursorPos(&mut pt); SetForegroundWindow(hw);
                TrackPopupMenu(mu, 0, pt.x, pt.y, 0, hw, ptr::null()); DestroyMenu(mu);
            } else if lp as u32 == 0x203 || lp as u32 == 0x202 { SendMessageW(hw, 0x111, 9001, 0); }
            0
        }
        0x0010 => { if st().closing == 0 { save_window_placement(hw); if opt(O_TRAYMIN) { ShowWindow(hw, SW_HIDE); } else { begin_shutdown(); } } 0 }
        0x0002 => {
            if st().closing == 0 { log("window destroyed without the shutdown handshake"); }
            let mut n: NOTIFYICONDATAW = mem::zeroed(); n.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = hw; n.uID = 1; Shell_NotifyIconW(2, &n);
            PostQuitMessage(0); 0
        }
        _ => DefWindowProcW(hw, m, wp, lp),
    }
}

fn load_settings() {
    let s = st();
    s.kv = Kv::parse(&fs::read_to_string(settings_path()).unwrap_or_default());
    s.restore_holds = restore::decode_holds(s.kv.get("restore_holds").unwrap_or(""));
    s.auto = s.kv.bool_or("auto", true);
    for (i, o) in OPTS.iter().enumerate() { s.opts[i] = s.kv.bool_or(o.0, o.1); }
    for (i, k) in ["theme", "sound", "size", "mascot"].iter().enumerate() { s.cfg[i] = s.kv.u32_or(k, s.cfg[i] as u32) as usize; }
    s.theme_mode = match s.kv.get("theme_mode") {
        Some(v) => v.parse::<usize>().unwrap_or(2).min(2),
        None if s.kv.get("theme").is_some() => if s.kv.u32_or("theme", 0) == 1 { 1 } else { 0 },
        None => 2,
    };
    s.accent = s.kv.u32_or("accent", 6).min(7) as usize;
#![windows_subsystem = "windows"]
//! Boostopia v1.0 - UI thread: window, tray, tick loop, actions. Heavy/slow work runs in worker.rs.
#[allow(dead_code)]
mod app;
mod exec;
mod pages_a;
mod pages_b;
mod pages_c;
mod ui;
mod wic;
#[allow(dead_code)]
mod win;
#[allow(dead_code)]
mod worker;

use app::*;
use boostopia::core::autoclean::{self, Cfg, GameMode, Plan, Standby, Trigger};
use boostopia::core::diag::{self, Sample};
use boostopia::core::gamegrid;
use boostopia::core::instance::{classify_mutex, MutexOutcome};
use boostopia::core::kv::Kv;
use boostopia::core::parse;
use boostopia::core::pulse::{Extras, HardwareFacts, Provenance, VolumeFacts};
use boostopia::core::collect::ReadStatus;
use boostopia::core::metric::MetricId;
use boostopia::core::profiles::{self, Game};
use boostopia::core::restore::{self, ProcessLiveness, RestoreHold};
use boostopia::core::shell;
use exec::{Cmd, TWEAKS};
use std::{fs, mem, ptr};
use ui::*;
use win::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use worker::{post, Job, Res};

pub const BG_LOWER: &[&str] = &["chrome.exe", "msedge.exe", "msedgewebview2.exe", "zephium.exe", "helium.exe", "firefox.exe", "brave.exe", "opera.exe", "steamwebhelper.exe", "onedrive.exe", "searchhost.exe", "widgets.exe", "epicwebhelper.exe"];
const BROWSERS: &[&str] = &["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "zephium.exe", "helium.exe"];
const WM_TRAY: u32 = 0x400 + 1;
const HEX_EDIT: usize = 1001;
const HEX_ERROR: usize = 1002;
const HEX_OK: usize = 1003;
const HEX_CANCEL: usize = 1004;

struct HexDialogState { done: bool, accepted: bool, value: u32 }

unsafe extern "system" fn hex_dialog_proc(hw: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        0x0001 => {
            let cs = &*(lp as *const CREATESTRUCTW);
            SetWindowLongPtrW(hw, -21, cs.lpCreateParams as isize);
            let state = &mut *(cs.lpCreateParams as *mut HexDialogState);
            let edit = CreateWindowExW(0x00000200, w("EDIT").as_ptr(), w(&boostopia::core::theme::hex_rgb(state.value)).as_ptr(), 0x50010080, 24, 52, 252, 28, hw, HEX_EDIT as isize, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("STATIC").as_ptr(), w("Accent color (CSS format)").as_ptr(), 0x50000000, 24, 20, 252, 24, hw, 0, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("STATIC").as_ptr(), w("").as_ptr(), 0x50000000, 24, 86, 300, 24, hw, HEX_ERROR as isize, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("BUTTON").as_ptr(), w("OK").as_ptr(), 0x50010001, 118, 124, 76, 30, hw, HEX_OK as isize, GetModuleHandleW(ptr::null()), ptr::null());
            CreateWindowExW(0, w("BUTTON").as_ptr(), w("Cancel").as_ptr(), 0x50010000, 202, 124, 76, 30, hw, HEX_CANCEL as isize, GetModuleHandleW(ptr::null()), ptr::null());
            SetFocus(edit);
            SendMessageW(edit, 0x00B1, 0, -1);
            0
        }
        0x0111 => {
            let id = (wp & 0xFFFF) as usize;
            let state = &mut *((GetWindowLongPtrW(hw, -21)) as *mut HexDialogState);
            if id == HEX_CANCEL { state.done = true; DestroyWindow(hw); }
            else if id == HEX_OK {
                let edit = GetDlgItem(hw, HEX_EDIT as i32);
                let mut buf = [0u16; 64];
                let n = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
                let input = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                if let Some(value) = boostopia::core::theme::parse_hex(&input) { state.value = value; state.accepted = true; state.done = true; DestroyWindow(hw); }
                else { SetWindowTextW(GetDlgItem(hw, HEX_ERROR as i32), w("Invalid color. Use #RRGGBB.").as_ptr()); }
            }
            0
        }
        0x0010 => { let state = &mut *((GetWindowLongPtrW(hw, -21)) as *mut HexDialogState); state.done = true; DestroyWindow(hw); 0 }
        _ => DefWindowProcW(hw, m, wp, lp),
    }
}

unsafe fn custom_hex_dialog(initial: u32) -> Option<u32> {
    let class = w("BoostopiaHexDialog");
    let wc = WNDCLASSW { style: 0, lpfnWndProc: Some(hex_dialog_proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: GetModuleHandleW(ptr::null()), hIcon: 0, hCursor: LoadCursorW(0, 32512 as *const u16), hbrBackground: (COLOR_WINDOW + 1) as isize, lpszMenuName: ptr::null(), lpszClassName: class.as_ptr() };
    RegisterClassW(&wc);
    let mut state = HexDialogState { done: false, accepted: false, value: initial };
    let parent = st().hwnd;
    EnableWindow(parent, 0);
    let x = (GetSystemMetrics(0) - 320) / 2; let y = (GetSystemMetrics(1) - 210) / 2;
    let hw = CreateWindowExW(0x00000001, class.as_ptr(), w("Boostopia · Custom accent").as_ptr(), 0x00C80000, x, y, 320, 210, parent, 0, GetModuleHandleW(ptr::null()), &mut state as *mut _ as *const core::ffi::c_void);
    if hw == 0 { EnableWindow(parent, 1); return None; }
    ShowWindow(hw, 1); UpdateWindow(hw);
    let mut msg: MSG = mem::zeroed();
    while !state.done && GetMessageW(&mut msg, 0, 0, 0) > 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
    EnableWindow(parent, 1); SetForegroundWindow(parent);
    state.accepted.then_some(state.value)
}

#[repr(C)]
struct OfnW { l_struct_size: u32, hwnd_owner: isize, h_instance: isize, filter: *const u16, custom_filter: *mut u16, max_cust_filter: u32, filter_index: u32, file: *mut u16, max_file: u32, file_title: *mut u16, max_file_title: u32, initial_dir: *const u16, title: *const u16, flags: u32, file_offset: u16, file_extension: u16, def_ext: *const u16, cust_data: isize, hook: isize, template_name: *const u16, reserved_ptr: *mut core::ffi::c_void, reserved_dw: u32, flags_ex: u32 }
#[link(name = "comdlg32")]
extern "system" { fn GetOpenFileNameW(o: *mut OfnW) -> i32; }
#[link(name = "winmm")]
extern "system" { fn PlaySoundW(p: *const u8, h: isize, flags: u32) -> i32; }
const _: () = assert!(mem::size_of::<OfnW>() == 152);
static mut WAV: Vec<u8> = Vec::new();

// ---------------- small helpers ----------------
fn now_ms() -> u64 { unsafe { GetTickCount64() } }
fn say(m: impl Into<String>) { let s = st(); s.msg = m.into(); s.msg_until = now_ms() + 6000; redraw(); }
fn redraw() { unsafe { InvalidateRect(st().hwnd, ptr::null(), 0); } }
fn msgbox(m: &str) { unsafe { MessageBoxW(st().hwnd, w(m).as_ptr(), w("Boostopia").as_ptr(), 0x40); } }
fn confirm(m: &str) -> bool { unsafe { MessageBoxW(st().hwnd, w(m).as_ptr(), w("Boostopia").as_ptr(), 0x24) == 6 } }
fn settings_path() -> String { format!("{}\\settings.ini", data_dir()) }
fn games_path() -> String { format!("{}\\games.txt", data_dir()) }
fn save_kv() { let _ = fs::create_dir_all(data_dir()); let _ = atomic_write(&settings_path(), st().kv.text().as_bytes()); }
fn set(k: &str, v: &str) { st().kv.set(k, v); save_kv(); }
fn save_games() { let _ = fs::create_dir_all(data_dir()); let _ = atomic_write(&games_path(), profiles::text(&st().games).as_bytes()); }
fn save_ac() { let pairs = st().ac.to_pairs(); for (k, v) in pairs { st().kv.set(k, &v); } st().kv.set("ac_excl", &st().excl.join("|")); save_kv(); }
fn balloon(title: &str, msg: &str) {
    if !opt(O_NOTIFY) { return; }
    unsafe {
        let mut n: NOTIFYICONDATAW = mem::zeroed();
        n.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = st().hwnd; n.uID = 1; n.uFlags = 0x10; n.dwInfoFlags = 0x10;
        for (d, s) in [(&mut n.szInfoTitle[..], title), (&mut n.szInfo[..], msg)] { for (i, c) in s.encode_utf16().take(d.len() - 1).enumerate() { d[i] = c; } }
        Shell_NotifyIconW(1, &n);
    }
}
fn sfx(kind: usize) {
    let pack = cfg(1);
    if pack == 0 { return; }
    let notes: &[(f32, f32, f32)] = match kind { 0 => &[(620.0, 900.0, 45.0)], 1 => &[(520.0, 700.0, 45.0), (780.0, 1100.0, 65.0)], 2 => &[(800.0, 640.0, 45.0), (520.0, 380.0, 65.0)], _ => &[(523.0, 523.0, 70.0), (659.0, 659.0, 70.0), (784.0, 784.0, 70.0), (1046.0, 1046.0, 170.0)] };
    let (pitch, len) = match pack { 1 => (1.0, 1.0), 2 => (2.3, 0.35), _ => (1.5, 2.4) };
    let mut pcm: Vec<u8> = Vec::new();
    for &(a, b, ms) in notes {
        let n = (22.05 * ms * len) as usize;
        let mut ph = 0.0f32;
        for i in 0..n {
            let t = i as f32 / n as f32;
            ph += (a + (b - a) * t) * pitch * 6.2832 / 22050.0;
            let v = if pack == 3 { 0.7 * ph.sin() + 0.3 * (ph * 2.0).sin() } else { ph.sin() };
            pcm.extend_from_slice(&((v * (t * 25.0).min(1.0) * (1.0 - t) * (1.0 - t) * 8000.0) as i16).to_le_bytes());
        }
    }
    let n = pcm.len() as u32;
    let mut f = b"RIFF".to_vec();
    f.extend_from_slice(&(36 + n).to_le_bytes()); f.extend_from_slice(b"WAVEfmt ");
    for x in [16u32, 0x0001_0001, 22050, 44100, 0x0010_0002] { f.extend_from_slice(&x.to_le_bytes()); }
    f.extend_from_slice(b"data"); f.extend_from_slice(&n.to_le_bytes()); f.append(&mut pcm);
    #[allow(static_mut_refs)]
    unsafe { PlaySoundW(ptr::null(), 0, 0); WAV = f; PlaySoundW(WAV.as_ptr(), 0, 7); }
}
unsafe fn pick_file_in(title: &str, filter: &str, initial_dir: Option<&str>) -> Option<String> {
    let mut f = [0u16; 520];
    let filt: Vec<u16> = filter.encode_utf16().collect();
    let t = w(title);
    let initial = initial_dir.map(w);
    let mut o: OfnW = mem::zeroed();
    o.l_struct_size = 152;
    o.hwnd_owner = st().hwnd;
    o.filter = filt.as_ptr();
    o.filter_index = 1;
    o.file = f.as_mut_ptr();
    o.max_file = 520;
    o.title = t.as_ptr();
    o.initial_dir = initial.as_ref().map(|path| path.as_ptr()).unwrap_or(ptr::null());
    o.flags = 0x81808;
    if GetOpenFileNameW(&mut o) != 0 { Some(from_w(&f)) } else { None }
}
unsafe fn pick_file(title: &str, filter: &str) -> Option<String> {
    pick_file_in(title, filter, None)
}
/// Popup menu at the cursor; returns the chosen index.
unsafe fn menu(items: &[String]) -> Option<usize> {
    if items.is_empty() { return None; }
    let m = CreatePopupMenu();
    for (i, it) in items.iter().enumerate().take(40) { AppendMenuW(m, 0, 100 + i, w(it).as_ptr()); }
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let r = TrackPopupMenu(m, 0x100 | 0x80, pt.x, pt.y, 0, st().hwnd, ptr::null());
    DestroyMenu(m);
    if r >= 100 { Some(r as usize - 100) } else { None }
}
fn fg_pid() -> u32 { unsafe { let mut p = 0u32; GetWindowThreadProcessId(GetForegroundWindow(), &mut p); p } }
fn running_apps() -> Vec<(u32, String, String)> {
    let mut v: Vec<(u32, String, String)> = procs().into_iter().filter_map(|p| {
        let m = proc_mem(p.pid)?; if m.ws < 80 * 1048576 { return None; }
        let path = proc_path(p.pid)?; if path.to_lowercase().contains("\\windows\\") { return None; }
        Some((p.pid, p.name, path))
    }).collect();
    v.sort_by(|a, b| a.1.cmp(&b.1)); v.dedup_by(|a, b| a.1 == b.1); v
}

// ---------------- game sessions ----------------
fn find_game(ps: &[Proc]) -> Option<(u32, String, usize, u64)> {
    let s = st();
    let fg = if opt(O_FOCUS) { Some(fg_pid()) } else { None };
    for p in ps {
        if fg.is_some_and(|f| f != p.pid) { continue; }
        let lname = p.name.to_lowercase();
        if !s.games.iter().any(|g| g.auto && g.exe() == lname) { continue; }
        // Capture process creation time during detection; boost_start rechecks it before applying.
        let Some((created, _)) = proc_times(p.pid) else { continue; };
        if restore::blocks_pid(&s.restore_holds, p.pid, Some(created)) { continue; }
        let path = proc_path(p.pid);
        if let Some(i) = s.games.iter().position(|g| g.auto && g.matches(path.as_deref(), &lname)) {
            return Some((p.pid, path.unwrap_or(lname), i, created));
        }
    }
    None
}
fn persist_restore_holds() {
    let encoded = restore::encode_holds(&st().restore_holds);
    st().kv.set("restore_holds", &encoded);
    save_kv();
}
/// Remove a hold only after an explicit boost successfully starts for that process identity.
fn clear_restore_hold_for(hold: RestoreHold) {
    if restore::remove_hold(&mut st().restore_holds, hold) {
        persist_restore_holds();
    }
}
/// Prune holds only after confirmed exit or PID reuse. Unknown process state remains held.
fn refresh_restore_hold() {
    let holds = st().restore_holds.clone();
    if holds.is_empty() { return; }
    let mut kept = Vec::with_capacity(holds.len());
    for hold in holds {
        let (liveness, created) = match proc_alive(hold.pid) {
            Alive::No => (ProcessLiveness::Exited, None),
            Alive::Yes => (ProcessLiveness::Running, proc_times(hold.pid).map(|t| t.0)),
            Alive::Unknown => (ProcessLiveness::Unknown, proc_times(hold.pid).map(|t| t.0)),
        };
        let observed = restore::observe(hold.created, liveness, created);
        if let Some(hold) = hold.after_observation(observed) { kept.push(hold); }
    }
    if kept != st().restore_holds {
        st().restore_holds = kept;
        persist_restore_holds();
    }
}
fn boost_start(pid: u32, path: &str, gi: Option<usize>, expected_created: Option<u64>) -> Option<RestoreHold> {
    let s = st();
    if s.boosted { return None; }
    let Some((created, _)) = proc_times(pid) else { say("Could not open that process."); return None; };
    if expected_created.is_some_and(|expected| expected != created) {
        say("The game process changed during detection. Try Boost now again.");
        return None;
    }
    let g = gi.and_then(|i| s.games.get(i).cloned());
    s.boosted = true; s.gpid = pid; s.gcreated = created; s.gpath = path.to_string();
    s.gname = g.as_ref().map(|g| g.display()).unwrap_or_else(|| path.rsplit('\\').next().unwrap_or(path).trim_end_matches(".exe").to_string());
    s.started_ms = now_ms(); s.started_unix = unix_now(); s.ring.clear(); s.pulse.clear(); s.pulse_logged = 0; s.sess.clear(); s.sess_n = 0; s.incident = None; s.prev_gcpu = None; s.prev_io = None; s.warned = false;
    let pairs: Vec<(u32, u32)> = procs().iter().map(|p| (p.pid, p.ppid)).collect();
    s.game_tree = autoclean::descendants(pid, &pairs);
    // Volume identity (V12.1.2): the game file's final volume GUID must match exactly one drive letter's volume GUID; otherwise UNKNOWN.
    let drive: Option<char> = game_volume_letter(path);
    s.gdrive = drive;
    s.pdh = Pdh::open(drive);
    s.pulse_hw = std::sync::Arc::new(pulse_hw(drive));
    let g2 = g.clone().unwrap_or_else(|| Game::new(path, "", "manual"));
    post(Job::BoostStart(worker::BoostReq { pid, created, path: path.to_string(), above_normal: g2.above_normal || opt(O_PRIO), high_perf: g2.high_perf || opt(O_POWER), lower_bg: g2.lower_bg || opt(O_BG), pause_search: opt(O_SEARCH), game_tree: s.game_tree.clone() }));
    if opt(O_RECORD) {
        let dir = format!("{}\\sessions", data_dir());
        let _ = fs::create_dir_all(&dir);
        s.sess_path = format!("{}\\{}-{}.csv", dir, file_stamp(), profiles::normalize(&s.gname).replace(|c: char| !c.is_ascii_alphanumeric(), "_"));
        s.sess_buf = format!("{}\n", Sample::HEADER);
    }
    sfx(3);
    balloon("Game session started", &format!("{} - Black Box recording. Ctrl+Alt+B marks a lag.", s.gname));
    log(&format!("session start {}", path));
    Some(RestoreHold::new(pid, created))
}
fn boost_stop(reason: &str) {
    let s = st();
    if !s.boosted { return; }
    s.boosted = false;
    post(Job::BoostStop);
    flush_session();
    let sm = diag::summarize(&s.sess);
    let mins = (now_ms() - s.started_ms) as f64 / 60000.0;
    if opt(O_RECORD) && sm.samples > 10 {
        let o = |v: Option<f64>| v.map(|x| format!("{:.1}", x)).unwrap_or_default();
        let o0 = |v: Option<f64>| v.map(|x| format!("{:.0}", x)).unwrap_or_default();
        post(Job::SessionEnd { row: vec![file_stamp(), s.started_unix.to_string(), unix_now().to_string(), s.gname.clone(), format!("{:.1}", mins), sm.samples.to_string(), o(sm.cpu_avg), o(sm.game_cpu_p95), o0(sm.avail_p5), o0(sm.commit_peak), sm.priv_peak_mb.map(|x| x.to_string()).unwrap_or_default(), sm.ws_peak_mb.map(|x| x.to_string()).unwrap_or_default(), o(sm.page_reads_p95), o(sm.disk_ms_p95), o(sm.gpu_avg), s.sess_path.clone()] });
    }
    let na = |v: Option<f64>, u: &str| v.map(|x| format!("{:.0}{}", x, u)).unwrap_or_else(|| "n/a".into());
    s.last_session = format!("Last session: {} · {:.0} min · lowest available RAM {} · peak commit {}", s.gname, mins, na(sm.avail_p5, " MB"), na(sm.commit_peak, "%"));
    if let Some((r, m)) = boostopia::core::trend::private_mem_slope(&s.sess) { s.last_session += &format!(" · game private memory {:+.0} MB/h over {} min", r, m); }
    s.pdh = None; s.gpid = 0; s.game_tree.clear(); s.mark_at = None; s.pulse.clear(); s.gdrive = None;
    if s.closing == 0 && s.ac.enabled && s.ac.on_game_exit { if let Some(p) = autoclean::evaluate(&s.ac, &mut s.acs, &ac_sample(false, true)) { run_ac(p, false); } }
    log(&format!("session end ({}). {}", reason, s.last_session));
    say(format!("Session ended ({}). Changes are being restored.", reason));
}
fn flush_session() {
    let s = st();
    if s.sess_buf.is_empty() || s.sess_path.is_empty() { return; }
    post(Job::SessionAppend { path: s.sess_path.clone(), text: mem::take(&mut s.sess_buf) });
}
fn load_sessions() {
    let s = st();
    s.sessions_txt.clear();
    let t = fs::read_to_string(format!("{}\\sessions.csv", data_dir())).unwrap_or_default();
    for l in t.lines().skip(1).collect::<Vec<_>>().into_iter().rev().take(8) {
        let f = parse::csv_split(l);
        if f.len() < 15 { continue; }
        s.sessions_txt.push(format!("{}  {}  {} min · CPU avg {}% · game CPU p95 {}% · min avail {} MB · hard faults p95 {}/s · disk p95 {} ms", f[0].get(..13).unwrap_or(&f[0]), f[3], f[4], f[6], f[7], f[8], f[12], f[13]));
    }
}
fn session_windows() -> Vec<(i64, i64, String)> {
    let t = fs::read_to_string(format!("{}\\sessions.csv", data_dir())).unwrap_or_default();
    t.lines().skip(1).filter_map(|l| { let f = parse::csv_split(l); Some((f.get(1)?.parse().ok()?, f.get(2)?.parse().ok()?, f.get(3)?.clone())) }).collect()
}

// ---------------- sampling ----------------
fn ac_sample(gaming: bool, exited: bool) -> autoclean::Sample {
    let s = st();
    let _ = exited;
    autoclean::Sample { now_ms: now_ms(), avail_mb: s.avail_mb, commit_pct: s.commit.map(|c| (c.0 * 100.0 / c.1.max(0.1)) as u32), standby_mb: s.lists.map(|l| l.standby_mb), free_mb: s.lists.map(|l| l.free_mb), page_reads: s.pdh_idle.as_ref().or(s.pdh.as_ref()).and_then(|p| p.value(p.page_reads)), gaming }
}
fn run_ac(plan: Plan, manual: bool) {
    let s = st();
    if s.ac_running { return; }
    s.ac_running = true;
    post(Job::AutoClean { plan, game_tree: s.game_tree.clone(), fg: fg_pid(), excl: s.excl.clone(), manual });
}
fn manual_plan(standby: Standby, trim: bool, temp: bool) -> Plan {
    Plan { trigger: Trigger::Manual, standby, trim, temp, bin: false, dns: false, reason: "you asked".into(), in_game: st().boosted }
}
/// None when GetSystemTimes fails: the caller must treat CPU as unavailable, not as 0 %.
fn sys_times() -> Option<(u64, u64, u64)> { unsafe { let (mut i, mut k, mut u) = (mem::zeroed(), mem::zeroed(), mem::zeroed()); if GetSystemTimes(&mut i, &mut k, &mut u) == 0 { return None; } Some((ft(i), ft(k), ft(u))) } }

fn on_tick() {
    let s = st();
    s.tick += 1;
    let visible = unsafe { IsWindowVisible(s.hwnd) != 0 && IsIconic(s.hwnd) == 0 };
    if s.theme_mode == 2 {
        let dark = system_dark();
        if dark != s.system_dark {
            s.system_dark = dark;
            unsafe { apply_caption(); }
            redraw();
        }
    }
    // CPU needs a successful read AND a baseline; otherwise it is unavailable this tick (never a made-up 0 %, never last tick's value).
    s.cpu = None;
    if let Some(t) = sys_times() {
        if let Some(p) = s.last_sys {
            let (di, dk, du) = (t.0.wrapping_sub(p.0), t.1.wrapping_sub(p.1), t.2.wrapping_sub(p.2));
            if dk + du > 0 { s.cpu = Some((((dk + du).saturating_sub(di)) as f32 * 100.0 / (dk + du) as f32).clamp(0.0, 100.0)); }
        }
        s.last_sys = Some(t);
    }
    // Memory / commit: a failed read invalidates the previous value instead of leaving it to look current.
    match mem_status() {
        Some(m) => { s.ram_total = m.total as f64 / 1073741824.0; s.avail_mb = Some(m.avail / 1048576); s.ram_used = m.total.saturating_sub(m.avail) as f64 / 1073741824.0; s.ram_pct = m.load; s.mem_raw = Some((m.total, m.load)); }
        None => { s.avail_mb = None; s.mem_raw = None; }
    }
    match perf_info() {
        Some(p) => { s.commit = Some((p.commit as f64 / 1073741824.0, p.limit as f64 / 1073741824.0)); s.commit_raw = Some((p.commit, p.limit)); s.page_size = p.page; }
        None => { s.commit = None; s.commit_raw = None; }
    }
    if visible || s.ac.enabled { s.lists = mem_lists(s.page_size); s.lists_ms = s.lists.map(|_| now_ms()); }
    let ps = if !s.boosted && (s.auto || opt(O_HEUR)) || (visible && s.tick % 3 == 1) { procs() } else { vec![] };
    // memory hogs, grouped by name (only when someone looks)
    if visible && s.tick % 3 == 1 && (s.page == 0 || s.page == 5) {
        let mut m: std::collections::HashMap<String, (u64, u64, u32)> = std::collections::HashMap::new();
        for p in &ps { if let Some(pm) = proc_mem(p.pid) { let e = m.entry(p.name.clone()).or_default(); e.0 += pm.ws; e.1 += pm.private; e.2 += 1; } }
        let mut v: Vec<(String, u64, u64, u32)> = m.into_iter().filter(|x| x.0 != "System" && x.0 != "Memory Compression" && x.0 != "Registry").map(|(k, x)| (k.to_lowercase(), x.0, x.1, x.2)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1)); v.truncate(8); s.hogs = v;
    }
    // A user-restored process stays unboosted until it exits. Unknown identity is kept held.
    refresh_restore_hold();
    // game detection
    if !s.boosted && s.auto {
        if let Some((pid, path, i, created)) = find_game(&ps) { let _ = boost_start(pid, &path, Some(i), Some(created)); }
        else if opt(O_HEUR) && s.heur.is_none() && s.tick % 5 == 0 { heuristic(); }
    }
    // in-session
    if s.boosted {
        match proc_alive(s.gpid) { Alive::No => { boost_stop("game closed"); } _ => { if !same_process(s.gpid, s.gcreated, &s.gpath) && matches!(proc_alive(s.gpid), Alive::No) { boost_stop("game closed"); } } }
    }
    if s.boosted { sample_game(); }
    // auto-clean policy (idle pdh for hard faults when needed)
    if s.ac.enabled {
        if s.ac.need_hardfaults && s.pdh_idle.is_none() && !s.boosted { s.pdh_idle = Pdh::open(None); }
        if let Some(p) = s.pdh_idle.as_ref() { p.collect(); }
        let smp = ac_sample(s.boosted, false);
        if let Some(plan) = autoclean::evaluate(&s.ac, &mut s.acs, &smp) { if !s.ac_running { run_ac(plan, false); } }
    } else if s.pdh_idle.is_some() { s.pdh_idle = None; }
    // adaptive timer: 1 s while gaming, 2 s visible, 5 s hidden (near-zero idle)
    let want: u32 = if s.boosted { 1000 } else if visible { 2000 } else { 5000 };
    unsafe { SetTimer(s.hwnd, 1, want, None); }
    if visible { redraw(); }
}
fn heuristic() {
    let s = st();
    unsafe {
        let hw = GetForegroundWindow();
        if hw == 0 || hw == s.hwnd { return; }
        let mut r: RECT = mem::zeroed();
        GetWindowRect(hw, &mut r);
        if r.right - r.left < GetSystemMetrics(0) || r.bottom - r.top < GetSystemMetrics(1) { return; }
        let pid = fg_pid();
        let Some(path) = proc_path(pid) else { return };
        let l = path.to_lowercase();
        if l.contains("\\windows\\") || BROWSERS.iter().any(|b| l.ends_with(b)) || s.ignore.contains(&l) || l.ends_with("explorer.exe") { return; }
        let exe = l.rsplit('\\').next().unwrap_or(&l);
        // Do not suggest a game that is already in the library, even if its Auto-Boost toggle is off.
        if s.games.iter().any(|g| g.matches(Some(&path), exe)) { return; }
        // A held process must not bypass Restore through the fullscreen-app heuristic.
        if s.restore_holds.iter().any(|h| h.pid == pid)
            && restore::blocks_pid(&s.restore_holds, pid, proc_times(pid).map(|t| t.0)) { return; }
        s.heur = Some((pid, path));
    }
}
fn sample_game() {
    let s = st();
    let now = now_ms();
    if let Some(p) = s.pdh.as_ref() { p.collect(); }
    let gt = proc_times(s.gpid);
    let game_cpu = match (gt, s.prev_gcpu) { (Some((_, c)), Some((pc, pt))) if now > pt => Some(((c.saturating_sub(pc)) as f64 / 10_000.0 / (now - pt) as f64 * 100.0 / s.ncpu as f64) as f32), _ => None };
    if let Some((_, c)) = gt { s.prev_gcpu = Some((c, now)); }
    let io = proc_io(s.gpid);
    let io_kbs = match (io, s.prev_io) { (Some((r, w2)), Some((pr, pt))) if now > pt => Some(((r + w2).saturating_sub(pr) as f64 / 1024.0 / ((now - pt) as f64 / 1000.0)) as f32), _ => None };
    if let Some((r, w2)) = io { s.prev_io = Some((r + w2, now)); }
    let pm = proc_mem(s.gpid);
    let pdh = s.pdh.as_ref();
    let fg = s.game_tree.contains(&fg_pid());
    // Busiest process outside the game (% of total CPU, delta since last sample). Only runs while a game session records.
    let top_other = {
        let dt = if s.prev_cpu_ms > 0 && now > s.prev_cpu_ms && now - s.prev_cpu_ms < 5000 { (now - s.prev_cpu_ms) as f64 } else { 0.0 };
        let me = std::process::id();
        let mut cur: std::collections::HashMap<u32, u64> = std::collections::HashMap::new();
        let mut best = 0f64;
        for p in procs() {
            if p.pid <= 4 || p.pid == me || s.game_tree.contains(&p.pid) { continue; }
            if let Some((_, c)) = proc_times(p.pid) {
                if dt > 0.0 { if let Some(&pc) = s.prev_cpu_map.get(&p.pid) { let pct = c.saturating_sub(pc) as f64 / 10_000.0 / dt * 100.0 / s.ncpu.max(1) as f64; if pct > best { best = pct; } } }
                cur.insert(p.pid, c);
            }
        }
        s.prev_cpu_map = cur; s.prev_cpu_ms = now;
        if dt > 0.0 { Some(best as f32) } else { None }
    };
    // V12.1.5 provenance: read each PDH metric ONCE as Result<value, ReadStatus>; the Sample keeps the value, `why` keeps the cause.
    let gpid = s.gpid;
    let rd = |f: &dyn Fn(&Pdh) -> Result<f64, ReadStatus>| -> Result<f64, ReadStatus> { match pdh { Some(p) => f(p), None => Err(ReadStatus::NotOpened) } };
    let (r_core, r_pr, r_dl, r_dq, r_dw) = (rd(&|p| p.max_core_st()), rd(&|p| p.value_st(p.page_reads)), rd(&|p| p.dvalue_st(p.disk_lat)), rd(&|p| p.dvalue_st(p.disk_q)), rd(&|p| p.dvalue_st(p.disk_wlat)));
    let (r_gpu, r_dpc, r_int) = (rd(&|p| p.gpu_3d_st(gpid)), rd(&|p| p.value_st(p.dpc)), rd(&|p| p.value_st(p.intr)));
    let mut why = Provenance::default();
    for (id, r) in [(MetricId::CpuMaxCorePct, &r_core), (MetricId::PageReadsPerSec, &r_pr), (MetricId::VolReadLatencyMs, &r_dl), (MetricId::VolQueueLength, &r_dq), (MetricId::VolWriteLatencyMs, &r_dw),
                    (MetricId::ProcGpu3dPct, &r_gpu), (MetricId::DpcTimePct, &r_dpc), (MetricId::InterruptTimePct, &r_int)] { why.note(id, r); }
    let mark = s.mark_next; s.mark_next = false;
    let smp = Sample {
        t_ms: now - s.started_ms, cpu: s.cpu, max_core: r_core.ok().map(|v| v as f32), game_cpu, avail_mb: s.avail_mb,
        commit_pct: s.commit.map(|c| (c.0 * 100.0 / c.1.max(0.1)) as f32), game_ws_mb: pm.map(|m| m.ws / 1048576), game_priv_mb: pm.map(|m| m.private / 1048576),
        page_reads: r_pr.ok().map(|v| v as f32), disk_lat_ms: r_dl.ok().map(|v| (v * 1000.0) as f32), disk_queue: r_dq.ok().map(|v| v as f32),
        gpu_util: r_gpu.ok().map(|v| v as f32), game_io_kbs: io_kbs, top_other_cpu: top_other, fg, mark,
        // V12.1: DPC/interrupt are system-wide PDH percentages; write latency is seconds -> ms like read latency; vol None = unknown drive.
        dpc_pct: r_dpc.ok().map(|v| v as f32), int_pct: r_int.ok().map(|v| v as f32),
        disk_write_ms: r_dw.ok().map(|v| (v * 1000.0) as f32), vol: if pdh.map_or(false, |p| p.drive_verified() == Some(true)) { s.gdrive } else { None },
    };
    s.ring.push(smp);
    pulse_snapshot(&smp, &why);
    s.sess_n += 1;
    if s.sess_n % s.sess_stride == 0 { s.sess.push(smp); if s.sess.len() > 7200 { s.sess = s.sess.iter().step_by(2).copied().collect(); s.sess_stride *= 2; } }
    if opt(O_RECORD) && !s.sess_path.is_empty() { s.sess_buf.push_str(&smp.csv()); s.sess_buf.push('\n'); if s.sess_n % 30 == 0 { flush_session(); } }
    if let Some((t, unix)) = s.mark_at { if s.tick >= t + 6 { s.mark_at = None; post(Job::Incident(worker::IncidentReq { samples: s.ring.last_n(66), game: s.gname.clone(), mark_unix: unix })); } }
    if s.tick % 5 == 0 { s.browsers_open = procs().iter().any(|p| BROWSERS.contains(&p.name.to_lowercase().as_str())); }
    if let (false, Some(a)) = (s.warned, s.avail_mb) { if a < 700 { s.warned = true; balloon("Memory is very low", &format!("Only {} MB available while playing. Close a browser or check Black Box.", a)); } }
}
/// V12.1 Pulse hardware facts (slow-changing). Unknown stays None; OS/CPU strings are not read here (registry work on the UI thread).
fn pulse_hw(drive: Option<char>) -> HardwareFacts {
    let s = st();
    let volumes = drive.map(|l| { let d = disk_free(&format!("{}:\\", l)); VolumeFacts { letter: l, total_bytes: d.map(|x| x.1), free_bytes: d.map(|x| x.0), rotational: None, hosts_pagefile: None } }).into_iter().collect();
    HardwareFacts { logical_cores: if s.ncpu > 0 { Some(s.ncpu) } else { None }, ram_total_bytes: s.mem_raw.map(|m| m.0), elevated: Some(s.elevated), volumes, ..Default::default() }
}
const PULSE_HIST: usize = 30;
/// Builds the canonical context for this tick from the live readers (Sample + same-tick Mem/Perf + Lists) and keeps a bounded history.
/// Observation only: nothing here decides or changes anything. Contradictions are logged (max 5 lines per session) for field verification.
fn pulse_snapshot(smp: &Sample, why: &Provenance) {
    let s = st();
    let lists = match (s.lists, s.lists_ms.and_then(|t| t.checked_sub(s.started_ms))) {
        (Some(l), Some(t)) => Some((t, l.free_mb << 20, l.standby_mb << 20, l.modified_mb << 20)),
        _ => None,
    };
    let x = Extras { mem_total: s.mem_raw.map(|m| m.0), mem_load_pct: s.mem_raw.map(|m| m.1), commit_used: s.commit_raw.map(|c| c.0), commit_limit: s.commit_raw.map(|c| c.1), lists };
    let ctx = boostopia::core::pulse::from_live_with(smp, Some((s.gpid, s.gcreated)), &x, why, s.pulse_hw.clone());
    let c = ctx.contradictions();
    if !c.is_empty() && s.pulse_logged < 5 { s.pulse_logged += 1; log(&format!("pulse: data-quality contradiction at {} s: {:?}", smp.t_ms / 1000, c)); }
    if s.pulse.len() >= PULSE_HIST { s.pulse.pop_front(); }
    s.pulse.push_back(ctx);
}
fn mark_lag() {
    let s = st();
    if !s.boosted { say("Black Box only records during a game session."); return; }
    if s.mark_at.is_some() { return; }
    s.mark_next = true;
    s.mark_at = Some((s.tick, unix_now()));
    sfx(0);
    say("Lag marked - analysing the last 60 s (+6 s after)…");
}
fn close_browsers() -> u32 {
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        let mut pid = 0u32; GetWindowThreadProcessId(h, &mut pid);
        let v = &mut *(lp as *mut (Vec<u32>, u32));
        if IsWindowVisible(h) != 0 && GetWindow(h, 4) == 0 && v.0.contains(&pid) { PostMessageW(h, 0x0010, 0, 0); v.1 += 1; }
        1
    }
    let pids: Vec<u32> = procs().into_iter().filter(|p| BROWSERS.contains(&p.name.to_lowercase().as_str())).map(|p| p.pid).collect();
    let mut data = (pids, 0u32);
    unsafe { EnumWindows(Some(cb), &mut data as *mut _ as isize); }
    data.1
}

// ---------------- Project Zomboid ----------------
fn pz_find() {
    let s = st();
    s.pz_checked = true;
    let mut libs = vec![];
    if let Some(sp) = reg_text(false, "Software\\Valve\\Steam", "SteamPath") {
        let sp = sp.replace('/', "\\");
        libs.push(sp.clone());
        if let Ok(v) = fs::read_to_string(format!("{}\\steamapps\\libraryfolders.vdf", sp)) { libs.extend(parse::steam_library_paths(&v)); }
    }
    for l in libs {
        let p = format!("{}\\steamapps\\common\\ProjectZomboid\\ProjectZomboid64.json", l.trim_end_matches('\\'));
        if let Ok(t) = fs::read_to_string(&p) {
            s.pz_path = p;
            if let Ok((a, b)) = parse::xmx_span(&t) { s.pz_cur = t[a..b].to_string(); if let Some(mb) = parse::xmx_mb(&s.pz_cur) { s.pz_gb = ((mb / 1024) as u32).clamp(1, 16); } }
            return;
        }
    }
}

// ---------------- actions ----------------
fn dispatch(a: Act) {
    if st().closing != 0 { return; } // shutting down: accept no new actions
    let s = st();
    match a {
        Act::Tab(i) => show_page(i),
        Act::Utilities => {
            s.drawer = if s.drawer == 1 { 0 } else { 1 };
            s.focus_point = None;
            redraw();
        }
        Act::QuickAccess => {
            s.drawer = if s.drawer == 2 { 0 } else { 2 };
            s.focus_point = None;
            redraw();
        }
        Act::DrawerClose => { s.drawer = 0; s.focus_point = None; redraw(); }
        Act::DrawerPage(page) => { s.drawer = 0; show_page(page); }
        Act::ActivateFocused => activate_focused(),
        Act::Back => {
            if s.drawer != 0 {
                s.drawer = 0;
                s.focus_point = None;
                redraw();
            } else {
                let current = s.page;
                let target = if s.previous_page != current && s.previous_page < shell::NAV_ITEMS.len() { s.previous_page } else { 0 };
                show_page(target);
            }
        }
        Act::Season(i) => {
            s.accent = 7;
            s.season_override = i.min(4) as u8;
            set("accent", "7");
            set("season_override", &s.season_override.to_string());
            unsafe { apply_caption(); }
            say(match s.season_override {
                1 => "Redline edition selected.",
                2 => "Christmas edition selected.",
                3 => "Halloween edition selected.",
                _ => "Harvest edition selected.",
            });
        }
        Act::FollowCalendar => {
            s.accent = 7;
            s.season_override = 0;
            set("accent", "7");
            set("season_override", "0");
            unsafe { apply_caption(); }
            say("Seasonal appearance now follows the local Windows calendar.");
        }
        Act::SeasonCycle => {
            s.accent = 7;
            s.season_override = (s.season_override % 4) + 1;
            set("accent", "7");
            set("season_override", &s.season_override.to_string());
            unsafe { apply_caption(); }
            say("Seasonal appearance changed.");
        }
        Act::SeasonRegion(i) => {
            s.season_region = i.min(1) as u8;
            set("season_region", &s.season_region.to_string());
            unsafe { apply_caption(); }
            say(if s.season_region == 0 {
                "US Thanksgiving calendar selected."
            } else {
                "Canadian Thanksgiving calendar selected."
            });
        }
        Act::FontStyle(i) => {
            s.font_style = i.min(3);
            set("font_style", &s.font_style.to_string());
            unsafe { apply_size(false); }
        }
        Act::MotionStyle(i) => {
            s.motion_style = i.min(2);
            set("motion_style", &s.motion_style.to_string());
        }
        Act::NavGroupToggle(group) => {
            if group < 6 {
                s.nav_collapsed ^= 1 << group;
                set("nav_collapsed", &s.nav_collapsed.to_string());
                unsafe { refresh_layout(s.hwnd); }
            }
        }
        Act::NavCompact => {
            s.nav_compact_user = !s.nav_compact_user;
            set("nav_compact", if s.nav_compact_user { "1" } else { "0" });
            s.nav_scroll = 0;
            unsafe { refresh_layout(s.hwnd); }
        }
        Act::Boost => {
            let ps = procs();
            if let Some((pid, path, i)) = s.games.iter().enumerate().find_map(|(i, g)| ps.iter().find(|p| p.name.to_lowercase() == g.exe()).and_then(|p| { let path = proc_path(p.pid); if g.matches(path.as_deref(), &p.name.to_lowercase()) { Some((p.pid, path.unwrap_or_default(), i)) } else { None } })) {
                if let Some(hold) = boost_start(pid, &path, Some(i), None) { clear_restore_hold_for(hold); }
            } else { unsafe { pick_running(true); } }
        }
        Act::Restore => {
            if s.boosted {
                let hold = RestoreHold::new(s.gpid, s.gcreated);
                if restore::add_hold(&mut s.restore_holds, hold) { persist_restore_holds(); }
            }
            s.heur = None;
            boost_stop("you pressed Restore");
        }
        Act::CloseBrowsers => { let n = close_browsers(); say(format!("Asked {} browser window(s) to close politely (tabs are restored next time).", n)); }
        Act::MarkLag => mark_lag(),
        Act::Auto => { s.auto = !s.auto; set("auto", if s.auto { "1" } else { "0" }); }
        Act::Focus(b) => { s.opts[O_FOCUS] = b; set(OPTS[O_FOCUS].0, if b { "1" } else { "0" }); }
        Act::AddGame => unsafe {
            if let Some(p) = pick_file("Pick your game's .exe", "Programs (*.exe)\0*.exe\0\0") {
                if !p.to_lowercase().ends_with(".exe") { msgbox("Please pick the game's .exe file."); return; }
                if profiles::add(&mut st().games, Game::new(&p, "", "manual")) { save_games(); say(format!("Added {}.", p.rsplit('\\').next().unwrap_or(&p))); } else { say("Already in your list."); }
            }
        },
        Act::ScanGames => {
            // Explicit rescan refreshes local artwork associations too.
            s.steam_artwork_paths.clear();
            say("Scanning Steam / Epic / GOG libraries…");
            post(Job::ScanGames);
        }
        Act::PickRunning => unsafe { pick_running(false); },
        // The click target carries the game's identity (hash of its normalized exe path), and the selection
        // is stored as that path: neither depends on the game's position in the list.
        Act::SelGame(id) => {
            if let Some(i) = gamegrid::find_by_id(&s.games, id) {
                s.sel_game = Some(gamegrid::key(&s.games[i]));
                if !s.reduced_motion {
                    s.library_anim_started = now_ms();
                    unsafe { SetTimer(s.hwnd, 3, 16, None); }
                } else {
                    s.library_anim_started = 0;
                }
            }
        }
        Act::LibraryMove(delta) => {
            if !s.games.is_empty() {
                let current = s.sel_game.as_deref()
                    .and_then(|k| gamegrid::find_by_key(&s.games, k))
                    .unwrap_or(0);
                let next = (current as i32 + delta as i32).clamp(0, s.games.len() as i32 - 1) as usize;
                s.sel_game = Some(gamegrid::key(&s.games[next]));
                let slots = s.library_page_size.max(1);
                let max_start = s.games.len().saturating_sub(slots);
                if next < s.library_offset {
                    s.library_offset = next;
                } else if next >= s.library_offset + slots {
                    s.library_offset = (next + 1 - slots).min(max_start);
                }
                if !s.reduced_motion {
                    s.library_anim_started = now_ms();
                    unsafe { SetTimer(s.hwnd, 3, 16, None); }
                } else {
                    s.library_anim_started = 0;
                }
            }
        }
        Act::LaunchGame(id) => unsafe {
            let Some(game) = s.games.iter().find(|g| gamegrid::id_of(g) == id).cloned() else { return; };
            if game.name_only() {
                say("This is a legacy name-only profile. Re-add it with the exact executable path before launching.");
                return;
            }
            if !std::path::Path::new(&game.path).is_file() {
                say("The registered executable could not be found. Re-add the game or check its install folder.");
                return;
            }
            let executable = w(&game.path);
            let working_dir = game.path.rsplit_once('\\').map(|(dir, _)| w(dir));
            let result = ShellExecuteW(
                s.hwnd,
                w("open").as_ptr(),
                executable.as_ptr(),
                ptr::null(),
                working_dir.as_ref().map(|v| v.as_ptr()).unwrap_or(ptr::null()),
                1,
            );
            if result as isize > 32 {
                say(format!("Started {} directly. Some store games may still require their original launcher.", game.display()));
            } else {
                say("Windows could not start this executable. Try launching it from its original store launcher.");
            }
        },
        Act::Artwork(id) => unsafe {
            if gamegrid::find_by_id(&s.games, id).is_none() {
                return;
            }
            if let Some(source) = pick_file("Choose a game cover (BMP)", "Bitmap images (*.bmp)\0*.bmp\0\0") {
                if !source.to_ascii_lowercase().ends_with(".bmp") {
                    say("Please choose a BMP image. PNG/JPEG artwork is not supported by this first local-cover importer.");
                    return;
                }
                match fs::metadata(&source) {
                    Ok(meta) if meta.len() > 25 * 1024 * 1024 => {
                        say("That cover is too large. Choose a BMP under 25 MB.");
                        return;
                    }
                    Ok(meta) if meta.len() > 0 => {}
                    _ => {
                        say("Could not read that image file.");
                        return;
                    }
                }
                let folder = format!("{}\\artwork", win::data_dir());
                let target = format!("{}\\{:016x}.bmp", folder, id);
                clear_artwork_cache_entry(id);
                if let Err(e) = fs::create_dir_all(&folder).and_then(|_| fs::copy(&source, &target).map(|_| ())) {
                    say(format!("Could not save cover art: {}", e));
                } else {
                    say("Game cover saved locally.");
                }
            }
        },
        Act::RemoveGame(i) => {
            if i < s.games.len() && confirm(&format!("Remove {} from your games?", s.games[i].display())) {
                let k = gamegrid::key(&s.games[i]);
                let id = gamegrid::id_of(&s.games[i]);
                s.games.remove(i);
                s.sel_game = gamegrid::after_remove(s.sel_game.take(), &k);
                clear_artwork_cache_entry(id);
                s.steam_artwork_paths.remove(&id);
                let cover_path = format!("{}\\artwork\\{:016x}.bmp", win::data_dir(), id);
                let _ = fs::remove_file(cover_path);
                save_games();
            }
        }
        Act::GameFlag(i, k) => {
            let Some(g) = s.games.get_mut(i) else { return };
            match k { 0 => g.auto = !g.auto, 1 => g.high_perf = !g.high_perf, 2 => g.above_normal = !g.above_normal, 3 => g.lower_bg = !g.lower_bg, _ => {
                if g.name_only() { say("Re-add this game with its exact .exe first."); return; }
                let on = !g.dumps;
                post(Job::Cmds(vec![Cmd::Wer { exe: g.exe().to_string(), on, folder: format!("{}\\dumps", data_dir()) }]));
                g.dumps = on;
            } }
            save_games();
        }
        Act::OpenGameFolder(i) => { if let Some(g) = s.games.get(i) { if let Some((d, _)) = g.path.rsplit_once('\\') { shell_open(d, None); } } }
        Act::HeurAdd => {
            if let Some((pid, p)) = s.heur.take() {
                profiles::add(&mut s.games, Game::new(&p, "", "running"));
                save_games();
                let normalized = profiles::normalize(&p);
                let i = s.games.iter().position(|g| g.path == normalized);
                if let Some(hold) = boost_start(pid, &p, i, None) { clear_restore_hold_for(hold); }
            }
        }
        Act::HeurIgnore => { if let Some((_, p)) = s.heur.take() { s.ignore.push(p.to_lowercase()); set("ignore", &s.ignore.join("|")); } }
        Act::PzDown => { s.pz_gb = s.pz_gb.saturating_sub(1).max(2); }
        Act::PzUp => { s.pz_gb = (s.pz_gb + 1).min(parse::pz_heap_max_gb(s.ram_total)); }
        Act::PzApply => { if !s.pz_path.is_empty() { post(Job::Cmds(vec![Cmd::Pz { path: s.pz_path.clone(), gb: s.pz_gb }])); s.pz_cur = format!("-Xmx{}g", s.pz_gb); s.pz_note = format!("Set to {} GB (backup + journal). Restart the game to use it.", s.pz_gb); } }
        Act::PzRestore => { post(Job::Cmds(vec![Cmd::PzRestore])); s.pz_note = "Restoring the original value…".into(); }
        Act::PzFind => pz_find(),
        Act::BbIncidents => { let d = format!("{}\\incidents", data_dir()); let _ = fs::create_dir_all(&d); shell_open(&d, None); }
        Act::BbSessions => { let d = format!("{}\\sessions", data_dir()); let _ = fs::create_dir_all(&d); shell_open(&d, None); }
        Act::BbImport(slot) => unsafe { if let Some(p) = pick_file("PresentMon CSV", "CSV (*.csv)\0*.csv\0\0") { s.frame_err.clear(); post(Job::PresentMon { path: p, slot }); } },
        Act::BbReport => { if let Some((_, p)) = &s.incident { shell_open(p, None); } }
        Act::AcToggle(k) => {
            let c = &mut s.ac;
            match k { 0 => c.enabled = !c.enabled, 1 => c.avail_on = !c.avail_on, 2 => c.commit_on = !c.commit_on, 3 => c.standby_on = !c.standby_on, 4 => c.on_game_exit = !c.on_game_exit, 5 => c.need_hardfaults = !c.need_hardfaults,
                6 => c.trim = !c.trim, 7 => c.temp = !c.temp, 8 => { if !c.bin && !confirm("Empty the Recycle Bin automatically? Deleted files can no longer be recovered from it.") { return; } c.bin = !c.bin }, 9 => c.dns = !c.dns, 10 => c.notify = !c.notify, _ => c.enabled = false }
            s.acs = Default::default();
            save_ac();
        }
        Act::AcStep(k, d) => {
            let c = &mut s.ac; let d = d as i64;
            let st = |v: &mut u32, step: i64, lo: i64, hi: i64| *v = (*v as i64 + step).clamp(lo, hi) as u32;
            match k { 0 => st(&mut c.avail_mb, d * 100, 300, 8000), 1 => st(&mut c.commit_pct, d * 5, 50, 98), 2 => st(&mut c.standby_mb, d * 256, 256, 16384), 3 => st(&mut c.standby_free_mb, d * 128, 128, 8192), 4 => st(&mut c.sustain_s, d * 5, 5, 300), 5 => st(&mut c.cooldown_min, d, 1, 240), _ => st(&mut c.hardfault_rate, d * 50, 50, 5000) }
            save_ac();
        }
        Act::AcMode(m) => { s.ac.game_mode = GameMode::from_u32(m as u32); save_ac(); }
        Act::AcStandby(m) => { s.ac.standby = Standby::from_u32(m as u32); save_ac(); }
        Act::AcPreset(p) => { let keep = (s.ac.trim, s.ac.temp, s.ac.dns); s.ac = Cfg::preset(p as u32); if p == 1 { s.ac.trim = keep.0; s.ac.temp = keep.1; s.ac.dns = keep.2; } s.acs = Default::default(); save_ac(); say(format!("Auto-Clean: {} preset on.", if p == 1 { "Gentle" } else { "Gamer" })); }
        Act::AcInterval(i) => { s.ac.interval_min = pages_b::INTERVALS[i as usize % 5]; s.acs = Default::default(); save_ac(); }
        Act::AcRunNow => { let c = s.ac.clone(); let p = Plan { trigger: Trigger::Manual, standby: if c.standby == Standby::Off { Standby::Low } else { c.standby }, trim: c.trim || !s.boosted, temp: c.temp, bin: false, dns: c.dns, reason: "you asked".into(), in_game: s.boosted }; say("Cleaning…"); run_ac(p, true); }
        Act::AcAddExcl => unsafe { let apps = running_apps(); let names: Vec<String> = apps.iter().map(|a| a.1.to_lowercase()).collect(); if let Some(i) = menu(&names) { if !s.excl.contains(&names[i]) { s.excl.push(names[i].clone()); save_ac(); } } },
        Act::AcRemoveExcl(i) => { if i < s.excl.len() { s.excl.remove(i); save_ac(); } }
        Act::CleanScan => { s.clean_busy = true; post(Job::CleanPreview); }
        Act::CleanSel(i) => { let id = boostopia::core::cleanup::CATS[i].id.to_string(); if let Some(p) = s.clean_sel.iter().position(|x| *x == id) { s.clean_sel.remove(p); } else { s.clean_sel.push(id); } set("clean_sel", &s.clean_sel.join("|")); }
        Act::CleanGo => {
            if s.clean_sel.is_empty() { say("Pick at least one category."); return; }
            if s.clean.is_empty() { say("Scan sizes first so you can see what will be deleted."); return; }
            let total: u64 = s.clean.iter().filter(|c| s.clean_sel.contains(&c.0)).map(|c| c.1).sum();
            if !confirm(&format!("Permanently delete {} from the selected categories? Files in use are skipped.", boostopia::core::cleanup::fmt_bytes(total))) { return; }
            s.clean_busy = true; post(Job::Cmds(vec![Cmd::Clean { cats: s.clean_sel.clone() }]));
        }
        Act::TrimNow => { run_ac(manual_plan(Standby::Off, true, false), true); say("Trimming background apps…"); }
        Act::PurgeNow => { run_ac(manual_plan(Standby::Full, false, false), true); say("Purging the standby list…"); }
        Act::Tw(i) => { let on = !s.tw.get(i).map(|v| v.owned).unwrap_or(false); s.busy += 1; post(Job::Cmds(vec![Cmd::Tweak { id: TWEAKS[i].id.into(), on }])); }
        Act::ApplyRec => {
            let cmds: Vec<Cmd> = TWEAKS.iter().enumerate().filter(|(i, t)| t.rec && !s.tw.get(*i).map(|v| v.owned || v.already).unwrap_or(false)).map(|(_, t)| Cmd::Tweak { id: t.id.into(), on: true }).collect();
            if cmds.is_empty() { say("All recommended settings are already in place."); return; }
            if confirm(&format!("Apply {} recommended change(s)? Each is journaled and can be undone exactly.", cmds.len())) { s.busy += 1; post(Job::Cmds(cmds)); }
        }
        Act::UndoAll => { if s.jv.active == 0 { say("Nothing to undo."); return; } if confirm("Undo every change Boostopia made? Values you changed yourself since are left alone.") { s.busy += 1; post(Job::Cmds(vec![Cmd::UndoAll])); } }
        Act::ForgetConflicts => { if confirm("Forget the conflicting entries? Boostopia will stop tracking them (your current values stay).") { post(Job::Cmds(vec![Cmd::ForgetConflicts])); } }
        Act::StartupLoad => { s.startup_loaded = false; post(Job::StartupList); }
        Act::StartupToggle(i) => { if let Some(it) = s.startup.get(i) { post(Job::Cmds(vec![Cmd::Startup { key: it.key.clone() }])); } }
        Act::StartupSettings => { shell_open("ms-settings:startupapps", None); }
        Act::EventsLoad => { s.busy += 1; s.events_loaded = false; post(Job::Events { sessions: session_windows() }); }
        Act::OpenDumps => { shell_open("C:\\Windows\\Minidump", None); let d = format!("{}\\dumps", data_dir()); let _ = fs::create_dir_all(&d); shell_open(&d, None); }
        Act::SysLoad => { s.sys_loading = true; post(Job::SysInfo { game_paths: s.games.iter().map(|g| g.path.clone()).collect() }); }
        Act::OpenCheck(k) => { if let Some(c) = s.sys.as_ref().and_then(|x| x.checks.get(k)) { shell_open(&c.uri, None); } }
        Act::RestorePoint => { say("Creating a restore point (can take a minute)…"); post(Job::Cmds(vec![Cmd::RestorePoint])); }
        Act::OpenRestore => { shell_open("rstrui.exe", None); }
        Act::OpenLog => { let _ = fs::create_dir_all(data_dir()); shell_open(&data_dir(), None); }
        Act::Export => { post(Job::Export { status: format!("RAM {} · auto-clean {} · games {}", s.avail_mb.map(|a| format!("{}% · avail {} MB", s.ram_pct, a)).unwrap_or_else(|| "unavailable".into()), if s.ac.enabled { "on" } else { "off" }, s.games.len()) }); say("Exporting report…"); }
        Act::SelfTest => self_test(),
        Act::RunAsAdmin => {
            if s.elevated { say("Already running in Privileged mode."); return; }
            let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
            unsafe { if ShellExecuteW(0, w("runas").as_ptr(), w(&exe).as_ptr(), w("--restarted").as_ptr(), ptr::null(), 1) as isize > 32 { begin_shutdown(); } }
        }
        Act::Startup(m) => { let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(); post(Job::Cmds(vec![Cmd::Task { mode: m as u32, exe }])); }
        Act::Opt(i) => {
            s.opts[i] = !s.opts[i]; set(OPTS[i].0, if s.opts[i] { "1" } else { "0" });
            if i == O_HOTKEY { hotkey(); }
            if i == O_HEUR && !s.opts[i] { s.heur = None; }
        }
        Act::Theme(i) => { s.cfg[0] = i; set("theme", &i.to_string()); unsafe { apply_caption(); } }
        Act::ThemeMode(i) => { s.theme_mode = i.min(2); set("theme_mode", &s.theme_mode.to_string()); unsafe { apply_caption(); } }
        Act::Accent(i) => { s.accent = i.min(7); set("accent", &s.accent.to_string()); unsafe { apply_caption(); } }
        Act::CustomAccent => unsafe {
            if let Some(value) = custom_hex_dialog(s.custom_accent) {
                s.custom_accent = value;
                s.accent = 5;
                set("custom_accent", &boostopia::core::theme::hex_rgb(value));
                set("accent", "5");
                say(format!("Custom accent applied: {}", boostopia::core::theme::hex_rgb(value)));
                apply_caption();
            }
        }
        Act::Sound(i) => { s.cfg[1] = i; set("sound", &i.to_string()); sfx(0); }
        Act::Size(i) => { s.cfg[2] = i; set("size", &i.to_string()); unsafe { apply_size(false); } }
        Act::Density(i) => { s.density = i.min(1); set("density", &s.density.to_string()); }
        Act::ReducedMotion => { s.reduced_motion = !s.reduced_motion; set("reduced_motion", if s.reduced_motion { "1" } else { "0" }); }
        Act::Mascot => { s.cfg[3] ^= 1; set("mascot", &s.cfg[3].to_string()); }
        Act::Welcome => { s.welcome = true; }
        Act::WelcomeDone => { s.welcome = false; set("welcomed", "1"); show_page(0); }
    }
}
unsafe fn pick_running(boost: bool) {
    let apps = running_apps();
    let items: Vec<String> = apps.iter().map(|a| a.1.clone()).collect();
    if items.is_empty() { say("No large running apps found."); return; }
    if let Some(i) = menu(&items) {
        let (pid, _, path) = apps[i].clone();
        let s = st();
        profiles::add(&mut s.games, Game::new(&path, "", "running"));
        save_games();
        let gi = s.games.iter().position(|g| g.path == profiles::normalize(&path));
        if boost {
            if let Some(hold) = boost_start(pid, &path, gi, None) { clear_restore_hold_for(hold); }
        } else { say(format!("Added {}.", apps[i].1)); }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XInputGamepad { buttons: u16, left_trigger: u8, right_trigger: u8, thumb_lx: i16, thumb_ly: i16, thumb_rx: i16, thumb_ry: i16 }
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XInputState { packet_number: u32, gamepad: XInputGamepad }
type XInputGetState = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
static XINPUT_GET_STATE: std::sync::OnceLock<Option<XInputGetState>> = std::sync::OnceLock::new();
const PAD_DPAD_UP: u16 = 0x0001;
const PAD_DPAD_DOWN: u16 = 0x0002;
const PAD_DPAD_LEFT: u16 = 0x0004;
const PAD_DPAD_RIGHT: u16 = 0x0008;
const PAD_A: u16 = 0x1000;
const PAD_B: u16 = 0x2000;
const PAD_X: u16 = 0x4000;
const PAD_Y: u16 = 0x8000;

fn gamepad_function() -> Option<XInputGetState> {
    *XINPUT_GET_STATE.get_or_init(|| unsafe {
        win::dynf::<XInputGetState>("xinput1_4.dll", "XInputGetState")
            .or_else(|| win::dynf::<XInputGetState>("xinput1_3.dll", "XInputGetState"))
            .or_else(|| win::dynf::<XInputGetState>("xinput9_1_0.dll", "XInputGetState"))
    })
}

fn move_focus(dx: i32, dy: i32) {
    let hits = st().hits.clone();
    if hits.is_empty() { return; }
    let current_point = st().focus_point.or_else(|| {
        let h = st().hot;
        (h >= 0).then(|| {
            let r = hits.get(h as usize).copied().unwrap_or(hits[0]);
            (r.0 + r.2 / 2, r.1 + r.3 / 2)
        })
    });
    let current = current_point.and_then(|(x, y)| hits.iter().rposition(|r| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3));
    let (cx, cy) = current.map(|i| (hits[i].0 + hits[i].2 / 2, hits[i].1 + hits[i].3 / 2)).unwrap_or((hits[0].0 + hits[0].2 / 2, hits[0].1 + hits[0].3 / 2));
    let candidate = hits.iter().enumerate().filter_map(|(i, r)| {
        let (x, y) = (r.0 + r.2 / 2, r.1 + r.3 / 2);
        let (primary, cross) = if dx != 0 { ((x - cx) * dx, (y - cy).abs()) } else { ((y - cy) * dy, (x - cx).abs()) };
        if primary <= 3 || current == Some(i) { return None; }
        Some((i, primary.saturating_mul(4).saturating_add(cross)))
    }).min_by_key(|x| x.1);
    let index = candidate.map(|x| x.0).or_else(|| current.map(|i| (i + 1) % hits.len())).unwrap_or(0);
    let r = hits[index];
    let s = st();
    s.focus_point = Some((r.0 + r.2 / 2, r.1 + r.3 / 2));
    s.hot = index as i32;
    redraw();
}

fn activate_focused() {
    let point = st().focus_point.or_else(|| {
        let s = st();
        if s.hot >= 0 {
            let r = s.hits.get(s.hot as usize).copied()?;
            Some((r.0 + r.2 / 2, r.1 + r.3 / 2))
        } else {
            let r = s.hits.first().copied()?;
            Some((r.0 + r.2 / 2, r.1 + r.3 / 2))
        }
    });
    let Some((x, y)) = point else { return; };
    let index = hit_at(x, y);
    if index >= 0 {
        let action = st().hits[index as usize].4;
        if !matches!(action, Act::Sound(_)) { sfx(0); }
        dispatch(action);
        redraw();
    }
}

fn poll_gamepad() {
    if unsafe { GetForegroundWindow() } != st().hwnd { return; }
    let Some(get_state) = gamepad_function() else { return; };
    let mut state = XInputState::default();
    let result = unsafe { get_state(0, &mut state) };
    if result != 0 {
        let s = st(); s.gamepad_connected = false; s.gamepad_buttons = 0; return;
    }
    let pressed = {
        let s = st();
        let buttons = state.gamepad.buttons;
        let pressed = buttons & !s.gamepad_buttons;
        s.gamepad_buttons = buttons;
        s.gamepad_connected = true;
        pressed
    };
    if pressed & PAD_DPAD_UP != 0 { move_focus(0, -1); }
    if pressed & PAD_DPAD_DOWN != 0 { move_focus(0, 1); }
    if pressed & PAD_DPAD_LEFT != 0 { move_focus(-1, 0); }
    if pressed & PAD_DPAD_RIGHT != 0 { move_focus(1, 0); }
    if pressed & PAD_A != 0 { activate_focused(); }
    if pressed & PAD_B != 0 { dispatch(Act::Back); }
    if pressed & PAD_X != 0 {
        let s = st();
        let (_, action) = page_x_action(s.page, s.boosted, s.welcome);
        dispatch(action);
    }
    if pressed & PAD_Y != 0 {
        let (_, action) = page_y_action(st().page);
        dispatch(action);
    }
}

fn self_test() {
    use boostopia::core::journal::RegVal;
    let p = "Software\\Boostopia\\SelfTest";
    let mut ok = vec![];
    let r1 = reg_write(false, p, "dw", &RegVal::dword(0xB005)).is_ok() && reg_dword(false, p, "dw") == Some(0xB005);
    ok.push(format!("DWORD write/read: {}", if r1 { "ok" } else { "FAILED" }));
    let r2 = reg_write(false, p, "sz", &RegVal::sz("boost")).is_ok() && reg_text(false, p, "sz").as_deref() == Some("boost");
    ok.push(format!("String write/read: {}", if r2 { "ok" } else { "FAILED" }));
    let r3 = reg_write(false, p, "dw", &RegVal::Absent).is_ok() && reg_write(false, p, "sz", &RegVal::Absent).is_ok() && reg_read(false, p, "dw").map(|v| v == RegVal::Absent).unwrap_or(true);
    ok.push(format!("Delete (restore 'absent'): {}", if r3 { "ok" } else { "FAILED" }));
    let _ = reg_delete_key_if_empty(false, p);
    let j = exec::load_journal();
    ok.push(format!("Journal readable: {} entries, {} bad line(s)", j.entries.len(), j.bad_lines));
    ok.push(format!("Memory lists API: {}", if mem_lists(st().page_size).is_some() { "available" } else { "unavailable (standby numbers hidden)" }));
    let m = ok.join("\n");
    log(&format!("self-test: {}", m.replace('\n', "; ")));
    msgbox(&format!("Self-test\n\n{}", m));
}
fn hotkey() { unsafe { UnregisterHotKey(st().hwnd, 1); if opt(O_HOTKEY) && RegisterHotKey(st().hwnd, 1, 0x4003, 0x42) == 0 { log("hotkey Ctrl+Alt+B is taken by another app"); } } }
fn show_page(i: usize) {
    let s = st();
    s.drawer = 0;
    let next = i.min(shell::NAV_ITEMS.len() - 1);
    if next != s.page {
        s.previous_page = s.page;
        s.nav_transition_from = s.page;
        s.nav_transition_to = next;
        s.focus_point = None;
        let duration = boostopia::core::presentation::transition_ms(s.motion_style, s.reduced_motion);
        if duration > 0 {
            s.nav_transition_started = now_ms();
            unsafe { SetTimer(s.hwnd, 4, 16, None); }
        } else {
            s.nav_transition_started = 0;
            unsafe { KillTimer(s.hwnd, 4); }
        }
    }
    s.welcome = false; s.page = next;
    match s.page {
        2 => load_sessions(),
        3 => { if s.clean.is_empty() && !s.clean_busy { s.clean_busy = true; post(Job::CleanPreview); } }
        5 => { if !s.startup_loaded { post(Job::StartupList); } }
        7 => { if s.sys.is_none() && !s.sys_loading { dispatch(Act::SysLoad); } }
        8 => post(Job::Refresh),
        _ => {}
    }
    redraw();
}

fn on_result(r: Res) {
    let s = st();
    match r {
        Res::Status(m) => { s.busy = s.busy.saturating_sub(1); s.clean_busy = false; say(m); }
        Res::Popup(m) => { s.busy = s.busy.saturating_sub(1); msgbox(&m); }
        Res::Journal(j) => s.jv = j,
        Res::Tweaks(t) => s.tw = t,
        Res::Task(t) => s.task_mode = t,
        Res::Boost(lines) => { if !lines.is_empty() { say(lines.join(" · ")); } s.boost_lines = lines; }
        Res::AutoClean(rec) => {
            s.ac_running = false;
            if let Some(t) = rec.trigger_kind { autoclean::report(&mut s.acs, t, rec.gain_mb); }
            if s.ac.notify || rec.trigger_kind == Some(Trigger::Manual) { let gain = rec.gain_mb.map(|g| format!("{:+} MB available", g)).unwrap_or_else(|| "available RAM change unavailable".into()); balloon(&format!("Auto-Clean: {}", gain), &rec.result); }
            say(format!("Cleaned: {}.", rec.gain_mb.map(|g| format!("{:+} MB available", g)).unwrap_or_else(|| "available RAM change unavailable".into())));
            s.ac_hist.push(rec); if s.ac_hist.len() > 50 { s.ac_hist.remove(0); }
        }
        Res::Games(c) => unsafe {
            if c.is_empty() {
                say("No installed Steam / Epic / GOG manifests were found. Check that the store libraries are accessible, then open Boostopia's log for scan diagnostics.");
                return;
            }

            // An exact executable path was already confirmed by the user when it was manually
            // added. Enrich that existing profile with its store/AppID provenance without
            // replacing any optimization flags or custom display name.
            let s = st();
            let mut linked = 0usize;
            for game in &c {
                let is_store_source = game.source.starts_with("steam:")
                    || game.source.starts_with("epic:")
                    || game.source.starts_with("gog:");
                if !is_store_source { continue; }
                for path in &game.paths {
                    let candidate = Game::new(path, &game.name, &game.source);
                    if let Some(saved) = s.games.iter_mut().find(|saved| saved.path == candidate.path) {
                        if matches!(saved.source.as_str(), "manual" | "running") {
                            saved.source = candidate.source.clone();
                            if saved.name.trim().is_empty() {
                                saved.name = candidate.name.clone();
                            }
                            linked += 1;
                        }
                    }
                }
            }
            if linked > 0 { save_games(); }

            let mut items = vec![];
            let mut map = vec![];
            for game in &c {
                if game.paths.is_empty() {
                    items.push(format!("{}  -  choose executable…", game.name));
                    map.push((game.name.clone(), game.source.clone(), String::new(), game.install_dir.clone()));
                } else {
                    for path in game.paths.iter().take(2) {
                        let identity = Game::new(path, &game.name, &game.source).path;
                        if s.games.iter().any(|saved| saved.path == identity) {
                            continue;
                        }
                        items.push(format!("{}  -  {}", game.name, path.rsplit('\\').next().unwrap_or(path)));
                        map.push((game.name.clone(), game.source.clone(), path.clone(), game.install_dir.clone()));
                    }
                }
            }

            if items.is_empty() {
                if linked > 0 {
                    say(format!("Linked {} existing game(s) to their local store entries. Existing tuning settings were preserved.", linked));
                } else {
                    say("All discovered games are already in your collection.");
                }
                return;
            }

            if linked > 0 {
                say(format!("Linked {} existing game(s) to their local store entries.", linked));
            }
            if let Some(i) = menu(&items) {
                let (name, source, candidate, install_dir) = &map[i];
                let selected_path = if candidate.is_empty() {
                    pick_file_in(
                        &format!("Choose {}'s game executable", name),
                        "Programs (*.exe)\0*.exe\0\0",
                        Some(install_dir),
                    )
                } else {
                    Some(candidate.clone())
                };
                if let Some(path) = selected_path {
                    if !path.to_ascii_lowercase().ends_with(".exe") {
                        say("Choose the game's .exe file to register it.");
                        return;
                    }
                    if profiles::add(&mut st().games, Game::new(&path, name, source)) {
                        save_games();
                        say(format!("Added {}.", name));
                    } else {
                        say(format!("{} is already in your collection.", name));
                    }
                }
            }
        },
        Res::Clean(v) => { s.clean = v; s.clean_busy = false; }
        Res::CleanDone(m) => { s.clean_busy = false; s.clean_msg = m; }
        Res::Startup(v) => { s.startup = v; s.startup_loaded = true; }
        Res::Events(v, note) => { s.busy = s.busy.saturating_sub(1); s.events = v; s.events_note = note; s.events_loaded = true; }
        Res::Sys(i) => { s.sys = Some(i); s.sys_loading = false; }
        Res::Incident { findings, path, events } => {
            let first = findings.first().map(|f| f.title).unwrap_or("No clear cause");
            balloon("Lag analysed", first);
            if !events.is_empty() { log(&format!("incident events: {}", events.join("; "))); }
            s.incident = Some((findings, path));
            say(format!("Lag analysed: {}", first));
        }
        Res::Exported(p) => { say(format!("Report saved: {}", p)); shell_open(&p, None); }
        Res::Frames { slot, res } => match res { Ok(x) => s.frames[slot.min(1)] = Some(x), Err(e) => s.frame_err = format!("Import failed: {}", e) },
        Res::Elevated(e) => s.elevated = e,
        Res::ShutdownDone { remaining, elevate } => {
            let hw = s.hwnd; let elevated = s.elevated;
            unsafe { KillTimer(hw, 2); }
            if remaining > 0 && !elevate && !elevated {
                let q = format!("{} temporary change(s) need administrator rights to undo, so they were NOT restored yet. They are kept safely in Boostopia's journal.\n\nRestore them now? Windows will ask for permission (UAC).\n\nYes = restore now\nNo = close now; Boostopia retries on the next start (or use Safety > Undo).", remaining);
                if confirm(&q) {
                    st().closing = 2;
                    post(Job::Shutdown { elevate: true });
                    unsafe { SetTimer(hw, 2, 120_000, None); }
                    return;
                }
                log(&format!("shutdown: user declined UAC restore; {} entr(ies) kept in journal", remaining));
            } else if remaining > 0 {
                log(&format!("shutdown: {} entr(ies) still in journal after restore", remaining));
                msgbox(&format!("{} temporary change(s) could not be restored automatically (a UAC prompt may have been declined, or a value was changed outside Boostopia). They are kept in Boostopia's journal. Open Boostopia > Safety to review or undo them.", remaining));
            }
            finish_exit();
        }
    }
    redraw();
}

/// Starts the orderly shutdown handshake. The window stays alive (message loop keeps running) until the
/// worker acknowledges; a bounded timer forces the exit if it never does (journal entries then stay for next start).
fn begin_shutdown() {
    if st().closing != 0 { return; }
    st().closing = 1;
    if st().boosted { boost_stop("Boostopia closed"); } // queues BoostStop + session flush ahead of Shutdown
    post(Job::Shutdown { elevate: false });
    say("Closing: restoring temporary changes...".to_string());
    unsafe { SetTimer(st().hwnd, 2, 15_000, None); }
    redraw();
}
fn shutdown_timeout() {
    log("shutdown: worker did not acknowledge in time; journal entries (if any) stay for recovery on next start");
    finish_exit();
}
fn finish_exit() {
    let hw = st().hwnd;
    unsafe { KillTimer(hw, 2); KillTimer(hw, 1); KillTimer(hw, 3); KillTimer(hw, 4); KillTimer(hw, 5); DestroyWindow(hw); }
}

unsafe fn save_window_placement(hw: HWND) {
    if let Some(full) = st().fullscreen {
        let s = st();
        for (key, value) in [
            ("window_x", full.normal_rect.0), ("window_y", full.normal_rect.1),
            ("window_w", full.normal_rect.2 - full.normal_rect.0), ("window_h", full.normal_rect.3 - full.normal_rect.1),
            ("window_show", full.show_cmd),
        ] { s.kv.set(key, &value.to_string()); }
        save_kv();
        return;
    }
    let mut p: WINDOWPLACEMENT = mem::zeroed();
    p.length = mem::size_of::<WINDOWPLACEMENT>() as u32;
    if GetWindowPlacement(hw, &mut p) == 0 { return; }
    let r = p.rcNormalPosition;
    let s = st();
    for (key, value) in [
        ("window_x", r.left), ("window_y", r.top),
        ("window_w", r.right - r.left), ("window_h", r.bottom - r.top),
        ("window_show", p.showCmd as i32),
    ] { s.kv.set(key, &value.to_string()); }
    save_kv();
}

unsafe fn restore_window_placement(hw: HWND) {
    let s = st();
    let parsed = |key: &str| s.kv.get(key).and_then(|v| v.parse::<i32>().ok());
    let (Some(mut x), Some(mut y), Some(mut w), Some(mut h)) =
        (parsed("window_x"), parsed("window_y"), parsed("window_w"), parsed("window_h")) else {
            let mut r: RECT = mem::zeroed();
            GetWindowRect(hw, &mut r);
            let monitor = MonitorFromWindow(hw, 2);
            let mut info: MONITORINFO = mem::zeroed();
            info.cbSize = mem::size_of::<MONITORINFO>() as u32;
            if monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0 {
                let work = info.rcWork;
                let work_w = (work.right - work.left).max(1);
                let work_h = (work.bottom - work.top).max(1);
                let win_w = (r.right - r.left).max(1).min(work_w);
                let win_h = (r.bottom - r.top).max(1).min(work_h);
                SetWindowPos(hw, 0, work.left + (work_w - win_w) / 2, work.top + (work_h - win_h) / 2, win_w, win_h, 0x14);
            } else {
                let sw = GetSystemMetrics(0); let sh = GetSystemMetrics(1);
                SetWindowPos(hw, 0, (sw - (r.right-r.left))/2, (sh - (r.bottom-r.top))/3, 0, 0, 0x15);
            }
            return;
        };
    w = w.clamp(shell::MIN_CLIENT_W, 5000);
    h = h.clamp(shell::MIN_CLIENT_H, 5000);
    let mut bounds = RECT { left: x, top: y, right: x + w, bottom: y + h };
    let mon = MonitorFromRect(&bounds, 2);
    let mut mi: MONITORINFO = mem::zeroed();
    mi.cbSize = mem::size_of::<MONITORINFO>() as u32;
    if mon != 0 && GetMonitorInfoW(mon, &mut mi) != 0 {
        let work = mi.rcWork;
        let ww = (work.right - work.left).max(1); let wh = (work.bottom - work.top).max(1);
        w = w.min(ww); h = h.min(wh);
        x = x.clamp(work.left - w + 96, work.right - 96);
        y = y.clamp(work.top - h + 64, work.bottom - 64);
        bounds = RECT { left: x, top: y, right: x + w, bottom: y + h };
    }
    let mut p: WINDOWPLACEMENT = mem::zeroed();
    p.length = mem::size_of::<WINDOWPLACEMENT>() as u32;
    p.showCmd = parsed("window_show").unwrap_or(SW_SHOWNORMAL as i32) as u32;
    p.rcNormalPosition = bounds;
    if SetWindowPlacement(hw, &p) == 0 {
        SetWindowPos(hw, 0, x, y, w, h, 0x14);
    }
}

unsafe fn enable_per_monitor_dpi_awareness() {
    // PER_MONITOR_AWARE_V2; resolve dynamically so older Windows versions still start.
    if let Some(set_context) = win::dynf::<unsafe extern "system" fn(isize) -> i32>(
        "user32.dll", "SetProcessDpiAwarenessContext"
    ) {
        let _ = set_context(-4isize);
    }
}

unsafe fn toggle_fullscreen(hw: HWND) {
    if let Some(snapshot) = st().fullscreen.take() {
        SetWindowLongPtrW(hw, -16, snapshot.style);
        SetWindowLongPtrW(hw, -20, snapshot.ex_style);
        let mut p: WINDOWPLACEMENT = mem::zeroed();
        p.length = mem::size_of::<WINDOWPLACEMENT>() as u32;
        p.showCmd = snapshot.show_cmd as u32;
        p.rcNormalPosition = RECT { left: snapshot.normal_rect.0, top: snapshot.normal_rect.1, right: snapshot.normal_rect.2, bottom: snapshot.normal_rect.3 };
        SetWindowPlacement(hw, &p);
        SetWindowPos(hw, 0, 0, 0, 0, 0, 0x27);
        ShowWindow(hw, if snapshot.show_cmd == SW_SHOWMAXIMIZED as i32 { SW_SHOWMAXIMIZED } else { SW_RESTORE });
        refresh_layout(hw);
        redraw();
        return;
    }
    let mut p: WINDOWPLACEMENT = mem::zeroed();
    p.length = mem::size_of::<WINDOWPLACEMENT>() as u32;
    if GetWindowPlacement(hw, &mut p) == 0 { return; }
    let style = GetWindowLongPtrW(hw, -16);
    let ex_style = GetWindowLongPtrW(hw, -20);
    let r = p.rcNormalPosition;
    st().fullscreen = Some(FullscreenSnapshot {
        style,
        ex_style,
        normal_rect: (r.left, r.top, r.right, r.bottom),
        show_cmd: p.showCmd as i32,
    });
    let monitor = MonitorFromWindow(hw, 2);
    let mut mi: MONITORINFO = mem::zeroed();
    mi.cbSize = mem::size_of::<MONITORINFO>() as u32;
    if monitor == 0 || GetMonitorInfoW(monitor, &mut mi) == 0 {
        st().fullscreen = None;
        return;
    }
    SetWindowLongPtrW(hw, -16, 0x8000_0000u32 as isize | 0x1000_0000u32 as isize);
    SetWindowPos(hw, 0, mi.rcMonitor.left, mi.rcMonitor.top,
        mi.rcMonitor.right - mi.rcMonitor.left, mi.rcMonitor.bottom - mi.rcMonitor.top,
        0x20 | 0x04 | 0x10);
    refresh_layout(hw);
    redraw();
}

unsafe extern "system" fn wndproc(hw: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        0x0005 => {
            refresh_layout(hw);
            if wp as u32 == SIZE_MAXIMIZED as u32 && st().fullscreen.is_none() { save_window_placement(hw); }
            redraw();
            0
        }
        0x0024 => {
            let mmi = &mut *(lp as *mut MINMAXINFO);
            let mut r = RECT { left: 0, top: 0, right: d(shell::MIN_CLIENT_W), bottom: d(shell::MIN_CLIENT_H) };
            AdjustWindowRectEx(&mut r, 0x00CF0000, 0, 0);
            mmi.ptMinTrackSize.x = r.right - r.left;
            mmi.ptMinTrackSize.y = r.bottom - r.top;
            0
        }
        0x02E0 => {
            let dpi = (wp & 0xFFFF) as i32;
            if dpi > 0 { st().sys_dpi = dpi; apply_size(false); }
            let suggested = &*(lp as *const RECT);
            SetWindowPos(hw, 0, suggested.left, suggested.top, suggested.right - suggested.left, suggested.bottom - suggested.top, 0x14);
            refresh_layout(hw);
            apply_caption();
            redraw();
            0
        }
        0x0006 => {
            if (wp & 0xFFFF) == 0 {
                KillTimer(hw, 5);
                let s = st(); s.gamepad_buttons = 0; s.gamepad_connected = false;
            } else if st().closing == 0 {
                SetTimer(hw, 5, 33, None);
            }
            0
        }
        0x007E => {
            if st().fullscreen.is_some() {
                let monitor = MonitorFromWindow(hw, 2);
                let mut info: MONITORINFO = mem::zeroed();
                info.cbSize = mem::size_of::<MONITORINFO>() as u32;
                if monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0 {
                    let r = info.rcMonitor;
                    SetWindowPos(hw, 0, r.left, r.top, r.right - r.left, r.bottom - r.top, 0x20 | 0x04 | 0x10);
                }
            }
            refresh_layout(hw);
            redraw();
            0
        }
        0x0232 => { save_window_placement(hw); refresh_layout(hw); 0 }
        0x000F => { paint(hw); 0 }
        0x0014 => 1,
        0x0113 => {
            if wp == 2 {
                shutdown_timeout();
            } else if wp == 3 {
                let s = st();
                if s.library_anim_started == 0 || now_ms().saturating_sub(s.library_anim_started) >= 260 {
                    s.library_anim_started = 0;
                    KillTimer(hw, 3);
                }
                redraw();
            } else if wp == 4 {
                let s = st();
                let duration = boostopia::core::presentation::transition_ms(s.motion_style, s.reduced_motion);
                if duration == 0 || s.nav_transition_started == 0 || now_ms().saturating_sub(s.nav_transition_started) >= duration {
                    s.nav_transition_started = 0;
                    KillTimer(hw, 4);
                }
                redraw();
            } else if wp == 5 {
                if st().closing == 0 { poll_gamepad(); }
            } else if st().closing == 0 {
                on_tick();
            }
            0
        }
        0x0312 => { if st().closing == 0 { mark_lag(); } 0 }
        x if x == worker::WM_RES => { let r = Box::from_raw(lp as *mut Res); on_result(*r); 0 }
        0x0200 => {
            let s = st();
            s.focus_point = None;
            s.mx = ((lp & 0xFFFF) as i16 as i32) * 96 / s.dpi; s.my = (((lp >> 16) & 0xFFFF) as i16 as i32) * 96 / s.dpi;
            if !s.tracking { let mut t = TRACKMOUSEEVENT { cbSize: mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: 2, hwndTrack: hw, dwHoverTime: 0 }; TrackMouseEvent(&mut t); s.tracking = true; }
            let h = hit_at(s.mx, s.my);
            if h != s.hot { s.hot = h; redraw(); }
            0
        }
        0x02A3 => { let s = st(); s.tracking = false; s.mx = -1000; s.my = -1000; s.hot = -1; s.focus_point = None; redraw(); 0 }
        0x0020 => { if (lp & 0xFFFF) == 1 && st().hot >= 0 { SetCursor(LoadCursorW(0, 32649 as *const u16)); 1 } else { DefWindowProcW(hw, m, wp, lp) } }
        0x0201 => {
            let s = st();
            s.focus_point = None;
            s.mx = ((lp & 0xFFFF) as i16 as i32) * 96 / s.dpi; s.my = (((lp >> 16) & 0xFFFF) as i16 as i32) * 96 / s.dpi;
            let i = hit_at(s.mx, s.my);
            if i >= 0 { let a = s.hits[i as usize].4; if !matches!(a, Act::Sound(_)) { sfx(0); } dispatch(a); }
            st().hot = -1; redraw(); 0
        }
        0x020A => {
            let delta = ((wp >> 16) & 0xFFFF) as i16 as i32 / 2;
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt); ScreenToClient(hw, &mut pt);
            let s = st();
            let x = pt.x * 96 / s.dpi.max(1); let y = pt.y * 96 / s.dpi.max(1);
            if x < s.layout.sidebar_w && y >= s.layout.nav_top && y < s.layout.nav_bottom {
                let nav_max = shell::nav_scroll_max(s.layout, 0);
                s.nav_scroll = (s.nav_scroll - delta).clamp(0, nav_max);
            } else {
                let pg = if s.welcome { P_WELCOME } else { s.page };
                s.scroll[pg] -= delta; clamp_scroll();
            }
            redraw(); 0
        }
        0x0100 => {
            let k = wp as u32;
            let repeated = (lp & (1isize << 30)) != 0;
            if k == 0x7A && !repeated { toggle_fullscreen(hw); }
            else if k == 0x1B && st().fullscreen.is_some() { toggle_fullscreen(hw); }
            else if k == 0x09 { move_focus(1, 0); }
            else if k == 0x0D { activate_focused(); }
            else if k == 0x1B { dispatch(Act::Back); }
            else if st().page == 1 && (k == 0x25 || k == 0x27) {
                dispatch(Act::LibraryMove(if k == 0x25 { -1 } else { 1 }));
                redraw();
            }
            else if (0x31..=0x35).contains(&k) { show_page([0usize, 1, 4, 2, 9][(k - 0x31) as usize]); }
            else if k == 0x55 { dispatch(Act::Utilities); }
            else if k == 0x51 { dispatch(Act::QuickAccess); }
            else if (0x25..=0x28).contains(&k) { move_focus(match k { 0x25 => -1, 0x27 => 1, _ => 0 }, match k { 0x26 => -1, 0x28 => 1, _ => 0 }); }
            else if k == 0x22 || k == 0x21 { let s = st(); let pg = if s.welcome { P_WELCOME } else { s.page }; s.scroll[pg] += if k == 0x22 { 400 } else { -400 }; clamp_scroll(); redraw(); }
            0
        }
        0x0111 => {
            match (wp & 0xFFFF) as i32 {
                9001 => { ShowWindow(hw, SW_SHOW); ShowWindow(hw, SW_RESTORE); SetForegroundWindow(hw); }
                9002 => dispatch(Act::AcRunNow),
                9003 => { begin_shutdown(); }
                9004 => dispatch(Act::CloseBrowsers),
                9005 => dispatch(Act::Restore),
                9006 => dispatch(Act::MarkLag),
                _ => {}
            }
            redraw(); 0
        }
        x if x == WM_TRAY => {
            if lp as u32 == 0x205 {
                let mu = CreatePopupMenu();
                AppendMenuW(mu, 0, 9001, w("Open Boostopia").as_ptr());
                AppendMenuW(mu, 0, 9002, w("Clean now").as_ptr());
                if st().boosted { AppendMenuW(mu, 0, 9006, w("Mark lag (Ctrl+Alt+B)").as_ptr()); AppendMenuW(mu, 0, 9004, w("Close browsers").as_ptr()); AppendMenuW(mu, 0, 9005, w("Restore normal").as_ptr()); }
                AppendMenuW(mu, 0, 9003, w("Quit Boostopia").as_ptr());
                let mut pt = POINT { x: 0, y: 0 }; GetCursorPos(&mut pt); SetForegroundWindow(hw);
                TrackPopupMenu(mu, 0, pt.x, pt.y, 0, hw, ptr::null()); DestroyMenu(mu);
            } else if lp as u32 == 0x203 || lp as u32 == 0x202 { SendMessageW(hw, 0x111, 9001, 0); }
            0
        }
        0x0010 => { if st().closing == 0 { save_window_placement(hw); if opt(O_TRAYMIN) { ShowWindow(hw, SW_HIDE); } else { begin_shutdown(); } } 0 }
        0x0002 => {
            if st().closing == 0 { log("window destroyed without the shutdown handshake"); }
            let mut n: NOTIFYICONDATAW = mem::zeroed(); n.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = hw; n.uID = 1; Shell_NotifyIconW(2, &n);
            PostQuitMessage(0); 0
        }
        _ => DefWindowProcW(hw, m, wp, lp),
    }
}

fn load_settings() {
    let s = st();
    s.kv = Kv::parse(&fs::read_to_string(settings_path()).unwrap_or_default());
    s.restore_holds = restore::decode_holds(s.kv.get("restore_holds").unwrap_or(""));
    s.auto = s.kv.bool_or("auto", true);
    for (i, o) in OPTS.iter().enumerate() { s.opts[i] = s.kv.bool_or(o.0, o.1); }
    for (i, k) in ["theme", "sound", "size", "mascot"].iter().enumerate() { s.cfg[i] = s.kv.u32_or(k, s.cfg[i] as u32) as usize; }
    s.theme_mode = match s.kv.get("theme_mode") {
        Some(v) => v.parse::<usize>().unwrap_or(2).min(2),
        None if s.kv.get("theme").is_some() => if s.kv.u32_or("theme", 0) == 1 { 1 } else { 0 },
        None => 2,
    };
    s.accent = s.kv.u32_or("accent", 6).min(7) as usize;
    s.season_region = s.kv.u32_or("season_region", 0).min(1) as u8;
    s.settings_tab = s.kv.u32_or("settings_tab", 0).min(5) as usize;
    s.season_override = s.kv.u32_or("season_override", 0).min(4) as u8;
    s.custom_accent = s.kv.get("custom_accent").and_then(|v| boostopia::core::theme::parse_hex(v)).unwrap_or(0x00CC66CC);
    s.density = s.kv.u32_or("density", 0).min(1) as usize;
    s.reduced_motion = s.kv.bool_or("reduced_motion", false);
    s.font_style = s.kv.u32_or("font_style", 0).min(3) as usize;
    s.motion_style = s.kv.u32_or("motion_style", 1).min(2) as usize;
    s.nav_collapsed = (s.kv.u32_or("nav_collapsed", 0) as u8) & 0x3f;
    s.nav_compact_user = s.kv.bool_or("nav_compact", true);
    s.system_dark = system_dark();
    let kv = s.kv.clone();
    s.ac = Cfg::from_lookup(|k| kv.get(k).map(|v| v.to_string()));
    s.excl = kv.get("ac_excl").unwrap_or("").split('|').filter(|x| !x.is_empty()).map(String::from).collect();
    s.ignore = kv.get("ignore").unwrap_or("").split('|').filter(|x| !x.is_empty()).map(String::from).collect();
    if let Some(c) = kv.get("clean_sel") { s.clean_sel = c.split('|').filter(|x| !x.is_empty()).map(String::from).collect(); }
    s.welcome = !s.kv.bool_or("welcomed", false);
    match fs::read_to_string(games_path()) {
        Ok(t) => s.games = profiles::parse(&t),
        Err(_) => {
            // migrate v0.5's comma list (C:\ProgramData\Boostopia\settings.ini, key "custom")
            let old = Kv::parse(&fs::read_to_string("C:\\ProgramData\\Boostopia\\settings.ini").unwrap_or_default());
            s.games = profiles::migrate_legacy(old.get("custom").unwrap_or(""));
            if !s.games.is_empty() { save_games(); }
        }
    }
}

struct InstGuard(isize);
impl Drop for InstGuard { fn drop(&mut self) { if self.0 != 0 { unsafe { CloseHandle(self.0); } } } }

/// Brings the already-running instance forward. Never exits silently when that is impossible.
unsafe fn activate_existing(denied: bool, quiet: bool) {
    let h = FindWindowW(w("BoostopiaWnd").as_ptr(), ptr::null());
    let mut shown = false;
    if h != 0 { ShowWindow(h, SW_SHOW); ShowWindow(h, SW_RESTORE); shown = SetForegroundWindow(h) != 0; }
    if quiet || shown { return; }
    let m = if h == 0 { "Boostopia is already running, but its window could not be found. Look for its tray icon, or end boostopia.exe in Task Manager." }
            else if denied { "Boostopia is already running with administrator rights. Open it from its tray icon." }
            else { "Boostopia is already running. Open it from its tray icon." };
    MessageBoxW(0, w(m).as_ptr(), w("Boostopia").as_ptr(), 0x40);
}

fn main() {
    unsafe { enable_per_monitor_dpi_awareness(); }
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--helper") { std::process::exit(exec::helper_main(args.get(i + 1).map(|s| s.as_str()).unwrap_or(""))); }
    std::panic::set_hook(Box::new(|i| log(&format!("PANIC: {}", i))));
    let _ = fs::create_dir_all(data_dir());
    log(&format!("Boostopia v{} start", env!("CARGO_PKG_VERSION")));
    let tray_only = args.iter().any(|a| a == "--tray");
    let restarted = args.iter().any(|a| a == "--restarted");
    let mut _inst = InstGuard(0); // held for the whole process lifetime, closed on drop
    unsafe {
        // single instance. --restarted (UAC handoff) must WAIT for the previous instance to finish
        // its orderly shutdown (up to 20 s) instead of bypassing the check.
        let mut tries = 0;
        loop {
            SetLastError(0);
            let h = CreateMutexW(ptr::null(), 0, w("Local\\BoostopiaSingleInstance").as_ptr());
            let err = GetLastError();
            let out = classify_mutex(h == 0, err);
            match out {
                MutexOutcome::Owner => { _inst.0 = h; break; }
                MutexOutcome::AlreadyRunning | MutexOutcome::ExistsButDenied => {
                    if h != 0 { CloseHandle(h); }
                    if restarted && tries < 80 { tries += 1; Sleep(250); continue; }
                    log(&format!("another instance is running ({:?}); activating it", out));
                    activate_existing(out == MutexOutcome::ExistsButDenied, tray_only);
                    return;
                }
                MutexOutcome::Failed(e) => {
                    log(&format!("single-instance mutex creation failed: error {}", e));
                    MessageBoxW(0, w(&format!("Boostopia could not start: the single-instance check failed (Windows error {}). Nothing was changed.", e)).as_ptr(), w("Boostopia").as_ptr(), 0x10);
                    return;
                }
            }
        }
        SetPriorityClass(GetCurrentProcess(), 0x4000);
    }
    let _ = enable_priv("SeProfileSingleProcessPrivilege");
    init_state(St::new());
    load_settings();
    {
        let previous = st().kv.u32_or("last_intro_index", u32::MAX) as usize;
        let seed = now_ms().wrapping_add(unix_now() as u64).wrapping_add(std::process::id() as u64);
        let copy = boostopia::core::presentation::launch_copy(seed, previous);
        st().sidebar_tagline = copy.sidebar.to_string();
        st().welcome_greeting = copy.greeting.to_string();
        st().welcome_detail = copy.support.to_string();
        set("last_intro_index", &copy.index.to_string());
    }
    unsafe {
        let s = st();
        let mut si: windows_sys::Win32::System::SystemInformation::SYSTEM_INFO = mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetSystemInfo(&mut si);
        s.ncpu = si.dwNumberOfProcessors.max(1);
        let sdc = GetDC(0); s.sys_dpi = GetDeviceCaps(sdc, 88).max(96); ReleaseDC(0, sdc);
        let hi = GetModuleHandleW(ptr::null());
        s.icon = LoadIconW(hi, 102 as *const u16);
        let cls = w("BoostopiaWnd");
        let wc = WNDCLASSW { style: 0, lpfnWndProc: Some(wndproc), cbClsExtra: 0, cbWndExtra: 0, hInstance: hi, hIcon: LoadIconW(hi, 101 as *const u16), hCursor: LoadCursorW(0, IDC_ARROW), hbrBackground: 0, lpszMenuName: ptr::null(), lpszClassName: cls.as_ptr() };
        RegisterClassW(&wc);
        let window_style = 0x00CF0000;
        let mut initial = RECT { left: 0, top: 0, right: d(W), bottom: d(H) };
        AdjustWindowRectEx(&mut initial, window_style, 0, 0);
        let hw = CreateWindowExW(0, cls.as_ptr(), w("Boostopia").as_ptr(), window_style, 80, 60, initial.right - initial.left, initial.bottom - initial.top, 0, 0, hi, ptr::null());
        s.hwnd = hw;
        worker::HWND_UI.store(hw, std::sync::atomic::Ordering::SeqCst);
        apply_size(false);
        restore_window_placement(hw);
        let small = LoadImageW(hi, 101 as *const u16, 1, GetSystemMetrics(49), GetSystemMetrics(50), 0);
        SendMessageW(hw, 0x80, 0, small);
        apply_caption();
        worker::spawn();
        post(Job::Init);
        let mut n: NOTIFYICONDATAW = mem::zeroed();
        n.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = hw; n.uID = 1; n.uFlags = 7; n.uCallbackMessage = WM_TRAY; n.hIcon = small;
        for (i, c) in "Boostopia".encode_utf16().enumerate() { n.szTip[i] = c; }
        Shell_NotifyIconW(0, &n);
        hotkey();
        on_tick();
        pz_find();
        s.pz_gb = s.pz_gb.min(parse::pz_heap_max_gb(s.ram_total).max(2));
        SetTimer(hw, 1, 2000, None);
        if let Some(p) = args.iter().position(|a| a == "--page") { if let Some(n) = args.get(p + 1).and_then(|v| v.parse::<usize>().ok()) { s.welcome = n == P_WELCOME; if n < shell::NAV_ITEMS.len() { show_page(n); } } }
        ShowWindow(hw, if tray_only { SW_HIDE } else { SW_SHOW });
        let mut msg: MSG = mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
    }
}
