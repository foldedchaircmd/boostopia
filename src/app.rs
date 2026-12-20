//! UI-thread state. Only the UI thread touches `St`; workers send owned results (worker::Res).
use crate::exec::{StartItem, TwView};
use crate::win::{Lists, Pdh};
use crate::worker::{AcRecord, Ev, JView, SysInfo};
use boostopia::core::autoclean::{AcState, Cfg};
use boostopia::core::diag::{Finding, FrameStats, Ring, Sample};
use boostopia::core::kv::Kv;
use boostopia::core::profiles::Game;
use boostopia::core::restore::RestoreHold;
use boostopia::core::shell::Layout;
use boostopia::core::pulse::{HardwareFacts, PulseContext};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

pub const W: i32 = 1240;
pub const H: i32 = 720;
pub const HEAD: i32 = boostopia::core::shell::HEADER_H;
pub const SIDE: i32 = boostopia::core::shell::NAV_WIDTH;
pub const CX: i32 = boostopia::core::shell::BASE_CONTENT_X;
pub const CW: i32 = boostopia::core::shell::BASE_CONTENT_W;
pub const CT: i32 = boostopia::core::shell::CONTENT_TOP;

pub const P_WELCOME: usize = 11;

/// (key, default, title, description)
pub const OPTS: [(&str, bool, &str, &str); 11] = [
    ("o_power", false, "High-performance plan while gaming", "A/B experiment. Your plan comes back afterwards (only if you didn't change it)."),
    ("o_search", false, "Pause Windows Search while gaming", "Needs Privileged mode. Restarted only if it was running before."),
    ("o_bg", false, "Lower browser/launcher priority while gaming", "Restored when the game closes; identity-checked so no wrong process is touched."),
    ("o_prio", false, "Game at Above Normal priority (experiment)", "Compare frame times with it off. Never High or Realtime."),
    ("o_heur", false, "Suggest unknown fullscreen apps as games", "Asks first. Off = only your game list is detected."),
    ("o_notify", true, "Tray notifications", "Boost started, lag marked, auto-clean results."),
    ("o_hotkey", true, "Ctrl+Alt+B marks a lag moment", "Global hotkey; turn off if a game uses it."),
    ("o_record", true, "Record a session CSV while gaming", "1 sample/s, local only, last 30 sessions kept."),
    ("o_focus", false, "Auto-boost only when the game is in front", "Off = boost as soon as a listed game is running."),
    ("o_closeb", true, "Offer to close browsers during games", "Polite close request only, never automatic."),
    ("o_traymin", false, "Close button minimizes to tray", "Off = the X button quits Boostopia after restoring temporary changes. On = Boostopia keeps running in the tray."),
];
pub const O_POWER: usize = 0; pub const O_SEARCH: usize = 1; pub const O_BG: usize = 2; pub const O_PRIO: usize = 3; pub const O_HEUR: usize = 4;
pub const O_NOTIFY: usize = 5; pub const O_HOTKEY: usize = 6; pub const O_RECORD: usize = 7; pub const O_FOCUS: usize = 8; pub const O_CLOSEB: usize = 9; pub const O_TRAYMIN: usize = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Tab(usize), Boost, Restore, CloseBrowsers, MarkLag,
    NavGroupToggle(u8), NavCompact,
    Auto, Focus(bool), AddGame, ScanGames, PickRunning, SelGame(u64), Artwork(u64), LibraryMove(i8), LaunchGame(u64), RemoveGame(usize), GameFlag(usize, u8), OpenGameFolder(usize), HeurAdd, HeurIgnore,
    PzDown, PzUp, PzApply, PzRestore, PzFind,
    BbIncidents, BbSessions, BbImport(usize), BbReport,
    AcToggle(u8), AcStep(u8, i8), AcMode(u8), AcStandby(u8), AcPreset(u8), AcInterval(u8), AcRunNow, AcAddExcl, AcRemoveExcl(usize),
    CleanScan, CleanSel(usize), CleanGo, TrimNow, PurgeNow,
    Tw(usize), ApplyRec, UndoAll, ForgetConflicts,
    StartupLoad, StartupToggle(usize), StartupSettings,
    EventsLoad, OpenDumps,
    SysLoad, OpenCheck(usize),
    RestorePoint, OpenRestore, OpenLog, Export, SelfTest, RunAsAdmin, Startup(u8),
    Opt(usize), Theme(usize), ThemeMode(usize), Accent(usize), CustomAccent, Sound(usize), Size(usize), Density(usize), ReducedMotion, Mascot, Welcome, WelcomeDone,
    Back, FontStyle(usize), MotionStyle(usize), Utilities, QuickAccess, ActivateFocused,
    DrawerClose, DrawerPage(usize), Season(usize), SeasonRegion(usize), FollowCalendar, SeasonCycle,
    SettingsTab(usize), GreetingNext,
}

#[derive(Clone, Copy)]
pub struct FullscreenSnapshot {
    pub style: isize,
    pub ex_style: isize,
    pub normal_rect: (i32, i32, i32, i32),
    pub show_cmd: i32,
}

#[derive(Clone, Debug)]
pub struct ArtworkCacheEntry {
    pub path: String,
    pub stamp: u128,
    pub bitmap: isize,
    pub width: i32,
    pub height: i32,
    pub premultiplied_alpha: bool,
}

pub struct St {

    pub hwnd: isize, pub dpi: i32, pub sys_dpi: i32, pub fonts: [isize; 7], pub icon: isize, pub brand_icon: isize,
    pub page: usize, pub scroll: [i32; 12], pub content_h: i32, pub hits: Vec<(i32, i32, i32, i32, Act)>, pub clip: Option<(i32, i32)>,
    pub layout: Layout, pub content_transform: bool, pub nav_scroll: i32, pub nav_collapsed: u8, pub nav_compact_user: bool,
    pub fullscreen: Option<FullscreenSnapshot>, pub placement_show_cmd: i32,
    pub mx: i32, pub my: i32, pub hot: i32, pub tracking: bool,
    pub focus_point: Option<(i32, i32)>, pub gamepad_buttons: u16, pub gamepad_connected: bool,
    /// 0 = closed, 1 = Utilities drawer, 2 = Quick Access drawer.
    pub drawer: u8, pub season_override: u8, pub season_region: u8, pub settings_tab: usize,
    pub previous_page: usize, pub nav_transition_started: u64, pub nav_transition_from: usize, pub nav_transition_to: usize,
    pub sidebar_tagline: String, pub welcome_greeting: String, pub welcome_detail: String,
    pub font_style: usize, pub motion_style: usize,
    pub kv: Kv, pub opts: [bool; 11], pub cfg: [usize; 4],
    // V11 design tokens: mode, accent, custom RGB, density, reduced motion.
    pub theme_mode: usize, pub accent: usize, pub custom_accent: u32, pub density: usize, pub reduced_motion: bool, pub system_dark: bool,
    /// Resolved once at the start of each paint; sentinel lookups never rebuild the theme.
    pub resolved_theme: boostopia::core::theme::Tokens,
    // live
    pub tick: u64, pub last_sys: Option<(u64, u64, u64)>, pub cpu: Option<f32>, pub ram_total: f64, pub ram_used: f64, pub ram_pct: u32, pub avail_mb: Option<u64>,
    // V12.1 Pulse: same-tick raw readings (None = the read failed this tick), game volume, bounded context history
    pub mem_raw: Option<(u64, u32)>, pub commit_raw: Option<(u64, u64)>, pub lists_ms: Option<u64>, pub gdrive: Option<char>,
    pub pulse: VecDeque<PulseContext>, pub pulse_hw: Arc<HardwareFacts>, pub pulse_logged: u32,
    pub commit: Option<(f64, f64)>, pub page_size: u64, pub lists: Option<Lists>, pub hogs: Vec<(String, u64, u64, u32)>, pub ncpu: u32,
    pub msg: String, pub msg_until: u64, pub elevated: bool, pub task_mode: u32,
    // games
    pub games: Vec<Game>, pub auto: bool, pub sel_game: Option<String>,
    pub artwork_cache: HashMap<u64, ArtworkCacheEntry>, pub steam_artwork_paths: HashMap<u64, Option<String>>,
    pub library_offset: usize, pub library_page_size: usize, pub library_anim_started: u64, pub heur: Option<(u32, String)>, pub ignore: Vec<String>, pub last_session: String,
    // boost
    pub boosted: bool, pub gpid: u32, pub gcreated: u64, pub gpath: String, pub gname: String, pub started_ms: u64, pub started_unix: i64,
    /// Processes explicitly restored by the user; held independently across app restarts.
    pub restore_holds: Vec<RestoreHold>,
    pub boost_lines: Vec<String>, pub browsers_open: bool, pub warned: bool, pub muted: u32, pub unknown_alive: u32, pub game_tree: Vec<u32>,
    // black box
    pub ring: Ring, pub pdh: Option<Pdh>, pub pdh_idle: Option<Pdh>, pub prev_gcpu: Option<(u64, u64)>, pub prev_io: Option<(u64, u64)>,
    pub mark_at: Option<(u64, i64)>, pub mark_next: bool, pub incident: Option<(Vec<Finding>, String)>, pub sess: Vec<Sample>, pub sess_stride: u64, pub sess_n: u64,
    pub sess_path: String, pub sess_buf: String, pub top_other: Option<f32>, pub prev_cpu_map: HashMap<u32, u64>, pub prev_cpu_ms: u64,
    pub frames: [Option<(FrameStats, String)>; 2], pub frame_err: String, pub sessions_txt: Vec<String>,
    // auto-clean
    pub ac: Cfg, pub acs: AcState, pub ac_hist: Vec<AcRecord>, pub ac_running: bool, pub excl: Vec<String>,
    // cleanup
    pub clean: Vec<(String, u64, u64)>, pub clean_sel: Vec<String>, pub clean_busy: bool, pub clean_msg: String,
    // journal / tweaks / startup / events / system
    pub tw: Vec<TwView>, pub jv: JView, pub busy: u32,
    pub startup: Vec<StartItem>, pub startup_loaded: bool,
    pub events: Vec<Ev>, pub events_note: String, pub events_loaded: bool,
    pub sys: Option<SysInfo>, pub sys_loading: bool,
    // Project Zomboid
    pub pz_path: String, pub pz_cur: String, pub pz_gb: u32, pub pz_checked: bool, pub pz_note: String,
    pub welcome: bool,
    /// 0 = running, 1 = shutdown handshake in progress, 2 = waiting for the elevated restore
    pub closing: u8,
}

static mut S: Option<St> = None;
#[allow(static_mut_refs)]
pub fn st() -> &'static mut St { unsafe { S.as_mut().expect("state") } }
#[allow(static_mut_refs)]
pub fn init_state(s: St) { unsafe { S = Some(s); } }

impl St {
    /// Status-bar text: a failed read shows n/a, never a stale or zero value.
    pub fn ram_txt(&self) -> String { if self.avail_mb.is_some() { format!("{}%", self.ram_pct) } else { "n/a".into() } }
    pub fn cpu_txt(&self) -> String { self.cpu.map(|c| format!("{:.0}%", c)).unwrap_or_else(|| "n/a".into()) }
    pub fn new() -> St {
        St {
            hwnd: 0, dpi: 96, sys_dpi: 96, fonts: [0; 7], icon: 0, brand_icon: 0, page: 0, scroll: [0; 12], content_h: 0, hits: vec![], clip: None,
            layout: Layout::new(W, H, false), content_transform: false, nav_scroll: 0, nav_collapsed: 0, nav_compact_user: true, fullscreen: None, placement_show_cmd: 1,
            mx: -1000, my: -1000, hot: -1, tracking: false, focus_point: None, gamepad_buttons: 0, gamepad_connected: false,
            drawer: 0, season_override: 0, season_region: 0, settings_tab: 0,
            previous_page: 0, nav_transition_started: 0, nav_transition_from: 0, nav_transition_to: 0,
            sidebar_tagline: "LUNAR CORPS!".into(), welcome_greeting: "WELCOME BACK.".into(), welcome_detail: "Let's make those frames behave.".into(),
            font_style: 0, motion_style: 1,
            kv: Kv::default(), opts: [false; 11], cfg: [0, 0, 0, 1], theme_mode: 2, accent: 6, custom_accent: 0x00CC66CC, density: 0, reduced_motion: false, system_dark: false,
            resolved_theme: boostopia::core::theme::tokens(boostopia::core::theme::Mode::FollowSystem, boostopia::core::theme::Accent::Reisen, 0x00CC66CC, false),
            tick: 0, last_sys: None, cpu: None, ram_total: 0.0, ram_used: 0.0, ram_pct: 0, avail_mb: None, mem_raw: None, commit_raw: None, lists_ms: None, gdrive: None,
            pulse: VecDeque::new(), pulse_hw: Arc::new(HardwareFacts::default()), pulse_logged: 0, commit: None, page_size: 4096, lists: None, hogs: vec![], ncpu: 1,
            msg: String::new(), msg_until: 0, elevated: false, task_mode: 0,
            games: vec![], auto: true, sel_game: None, artwork_cache: HashMap::new(),
            steam_artwork_paths: HashMap::new(), library_offset: 0, library_page_size: 4, library_anim_started: 0, heur: None, ignore: vec![], last_session: String::new(),
            boosted: false, gpid: 0, gcreated: 0, gpath: String::new(), gname: String::new(), started_ms: 0, started_unix: 0, restore_holds: vec![], boost_lines: vec![], browsers_open: false, warned: false, muted: 0, unknown_alive: 0, game_tree: vec![],
            ring: Ring::new(90), pdh: None, pdh_idle: None, prev_gcpu: None, prev_io: None, mark_at: None, mark_next: false, incident: None, sess: vec![], sess_stride: 1, sess_n: 0,
            sess_path: String::new(), sess_buf: String::new(), top_other: None, prev_cpu_map: HashMap::new(), prev_cpu_ms: 0, frames: [None, None], frame_err: String::new(), sessions_txt: vec![],
            ac: Cfg::default(), acs: AcState::default(), ac_hist: vec![], ac_running: false, excl: vec![],
            clean: vec![], clean_sel: vec!["utemp".into(), "dumps".into(), "thumbs".into()], clean_busy: false, clean_msg: String::new(),
            tw: vec![], jv: JView::default(), busy: 0, startup: vec![], startup_loaded: false, events: vec![], events_note: String::new(), events_loaded: false, sys: None, sys_loading: false,
            pz_path: String::new(), pz_cur: String::new(), pz_gb: 6, pz_checked: false, pz_note: String::new(), welcome: false, closing: 0,
        }
    }
}
/// Context-sensitive footer action, shared by the dock button and controller X.
pub fn page_x_action(page: usize, boosted: bool, welcome: bool) -> (&'static str, Act) {
    if welcome { return ("DONE", Act::WelcomeDone); }
    match page {
        0 => if boosted { ("RESTORE", Act::Restore) } else { ("BOOST NOW", Act::Boost) },
        1 => ("ADD GAME", Act::AddGame),
        2 => ("MARK LAG", Act::MarkLag),
        3 => ("SCAN SIZES", Act::CleanScan),
        4 => ("APPLY", Act::ApplyRec),
        5 => ("LOAD", Act::StartupLoad),
        6 => ("SCAN CRASHES", Act::EventsLoad),
        7 => ("REFRESH", Act::SysLoad),
        8 => ("UNDO", Act::UndoAll),
        9 => ("SELF-TEST", Act::SelfTest),
        10 => ("CYCLE THEME", Act::SeasonCycle),
        _ => ("UTILITIES", Act::Utilities),
    }
}

/// Context-sensitive Y action, shared by the dock hints and controller Y.
pub fn page_y_action(page: usize) -> (&'static str, Act) {
    match page {
        0 => ("UTILITIES", Act::Utilities),
        1 => ("SCAN", Act::ScanGames),
        2 => ("EXPORT", Act::Export),
        3 => ("LOGS", Act::OpenLog),
        4 => ("UNDO", Act::UndoAll),
        5 => ("WINDOWS", Act::StartupSettings),
        6 => ("DUMPS", Act::OpenDumps),
        7 => ("SELF-TEST", Act::SelfTest),
        8 => ("DATA", Act::OpenLog),
        9 => ("ADMIN", Act::RunAsAdmin),
        10 => ("FOLLOW CALENDAR", Act::FollowCalendar),
        _ => ("UTILITIES", Act::Utilities),
    }
}

pub fn opt(i: usize) -> bool { st().opts[i] }
pub fn cfg(i: usize) -> usize { st().cfg[i] }
