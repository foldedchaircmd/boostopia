//! Thin, checked wrappers over Win32. Every call that can fail returns Option/Result; nothing
//! renders a failed read as a valid zero. Rarely-needed or version-dependent DLL functions are
//! resolved at runtime so a missing export degrades a feature instead of preventing start-up.
#![allow(clippy::missing_safety_doc)]
use boostopia::core::journal::{RegVal, SvcState};
use boostopia::core::parse;
use std::{fs, io::Write, mem, path::PathBuf, ptr};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::ProcessStatus::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::*;

pub fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
pub fn from_w(b: &[u16]) -> String { let n = b.iter().position(|&c| c == 0).unwrap_or(b.len()); String::from_utf16_lossy(&b[..n]) }

pub mod ffi {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct Guid { pub d1: u32, pub d2: u16, pub d3: u16, pub d4: [u8; 8] }
    #[repr(C)]
    pub struct RbInfo { pub cb: u32, pub size: i64, pub items: i64 }
    #[link(name = "advapi32")]
    extern "system" {
        pub fn OpenSCManagerW(m: *const u16, db: *const u16, acc: u32) -> isize;
        pub fn OpenServiceW(scm: isize, name: *const u16, acc: u32) -> isize;
        pub fn CloseServiceHandle(h: isize) -> i32;
        pub fn QueryServiceConfigW(h: isize, cfg: *mut u8, size: u32, needed: *mut u32) -> i32;
        pub fn QueryServiceConfig2W(h: isize, level: u32, buf: *mut u8, size: u32, needed: *mut u32) -> i32;
        pub fn ChangeServiceConfigW(h: isize, ty: u32, start: u32, err: u32, bin: *const u16, group: *const u16, tag: *mut u32, deps: *const u16, start_name: *const u16, pwd: *const u16, display: *const u16) -> i32;
        pub fn ChangeServiceConfig2W(h: isize, level: u32, info: *const u32) -> i32;
        pub fn QueryServiceStatus(h: isize, st: *mut [u32; 7]) -> i32;
        pub fn ControlService(h: isize, ctl: u32, st: *mut [u32; 7]) -> i32;
        pub fn StartServiceW(h: isize, n: u32, args: *const *const u16) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn LocalFree(h: isize) -> isize;
        pub fn GetProcessIoCounters(h: isize, io: *mut [u64; 6]) -> i32;
        pub fn DeviceIoControl(h: isize, code: u32, inb: *const u8, insz: u32, outb: *mut u8, outsz: u32, ret: *mut u32, ov: *mut u8) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        pub fn SHQueryRecycleBinW(root: *const u16, info: *mut RbInfo) -> i32;
        pub fn SHEmptyRecycleBinW(hwnd: isize, root: *const u16, flags: u32) -> i32;
    }
}

/// Resolve `name` from `dll` at runtime. T must be an `unsafe extern "system" fn` type.
pub unsafe fn dynf<T: Copy>(dll: &str, name: &str) -> Option<T> {
    debug_assert_eq!(mem::size_of::<T>(), mem::size_of::<usize>());
    let h = LoadLibraryW(w(dll).as_ptr());
    if h == 0 { return None; }
    let n = format!("{}\0", name);
    let p = GetProcAddress(h, n.as_ptr())?;
    Some(mem::transmute_copy(&p))
}

// ---------------- logging (thread-safe, rotated, profile paths redacted) ----------------
static LOG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub fn data_dir() -> String {
    std::env::var("LOCALAPPDATA").map(|p| format!("{}\\Boostopia", p.trim_end_matches('\\'))).unwrap_or_else(|_| "C:\\ProgramData\\Boostopia".into())
}
pub fn user_name() -> String { std::env::var("USERNAME").unwrap_or_default() }
pub fn local_time() -> SYSTEMTIME { unsafe { let mut t: SYSTEMTIME = mem::zeroed(); GetLocalTime(&mut t); t } }
pub fn stamp() -> String { let t = local_time(); format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond) }
pub fn file_stamp() -> String { let t = local_time(); format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond) }
pub fn unix_now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }
pub fn log(m: &str) {
    let _g = LOG_LOCK.lock();
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let lp = format!("{}\\log.txt", dir);
    if fs::metadata(&lp).map(|m| m.len() > 1_000_000).unwrap_or(false) { let _ = fs::rename(&lp, format!("{}.old", lp)); }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&lp) {
        let _ = writeln!(f, "{} [{}] {}", stamp(), std::process::id(), parse::redact(m, &user_name()));
    }
}

/// temp file + flush to disk + atomic replace (MoveFileEx WRITE_THROUGH).
pub fn atomic_write(path: &str, data: &[u8]) -> Result<(), String> {
    let tmp = format!("{}.tmp{}", path, std::process::id());
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("create temp: {}", e))?;
        f.write_all(data).map_err(|e| format!("write: {}", e))?;
        f.sync_all().map_err(|e| format!("flush: {}", e))?;
    }
    let ok = unsafe { MoveFileExW(w(&tmp).as_ptr(), w(path).as_ptr(), 1 | 8) };
    if ok == 0 { let e = unsafe { GetLastError() }; let _ = fs::remove_file(&tmp); return Err(format!("replace failed (error {})", e)); }
    Ok(())
}

// ---------------- registry (typed, exact bytes) ----------------
fn root(hklm: bool) -> HKEY { if hklm { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER } }
const WOW64_64: u32 = 0x0100;
pub fn reg_read(hklm: bool, path: &str, name: &str) -> Result<RegVal, u32> {
    unsafe {
        let mut k: HKEY = 0;
        let r = RegOpenKeyExW(root(hklm), w(path).as_ptr(), 0, KEY_READ | WOW64_64, &mut k);
        if r == ERROR_FILE_NOT_FOUND { return Ok(RegVal::Absent); }
        if r != 0 { return Err(r); }
        let wn = w(name);
        let mut out = Err(0);
        for _ in 0..4 {
            let (mut ty, mut sz) = (0u32, 0u32);
            let r = RegQueryValueExW(k, wn.as_ptr(), ptr::null(), &mut ty, ptr::null_mut(), &mut sz);
            if r == ERROR_FILE_NOT_FOUND { out = Ok(RegVal::Absent); break; }
            if r != 0 { out = Err(r); break; }
            let mut buf = vec![0u8; sz as usize + 2];
            let mut sz2 = sz;
            let r = RegQueryValueExW(k, wn.as_ptr(), ptr::null(), &mut ty, buf.as_mut_ptr(), &mut sz2);
            if r == ERROR_MORE_DATA { continue; }
            if r != 0 { out = Err(r); break; }
            buf.truncate(sz2 as usize);
            out = Ok(RegVal::Val { ty, data: buf });
            break;
        }
        RegCloseKey(k);
        out
    }
}
pub fn key_exists(hklm: bool, path: &str) -> bool {
    unsafe { let mut k: HKEY = 0; if RegOpenKeyExW(root(hklm), w(path).as_ptr(), 0, KEY_READ | WOW64_64, &mut k) == 0 { RegCloseKey(k); true } else { false } }
}
/// Writes or deletes a value. Returns Ok(true) if the key had to be created.
pub fn reg_write(hklm: bool, path: &str, name: &str, v: &RegVal) -> Result<bool, u32> {
    unsafe {
        let mut k: HKEY = 0;
        match v {
            RegVal::Absent => {
                let r = RegOpenKeyExW(root(hklm), w(path).as_ptr(), 0, KEY_SET_VALUE | WOW64_64, &mut k);
                if r == ERROR_FILE_NOT_FOUND { return Ok(false); }
                if r != 0 { return Err(r); }
                let r = RegDeleteValueW(k, w(name).as_ptr());
                RegCloseKey(k);
                if r == 0 || r == ERROR_FILE_NOT_FOUND { Ok(false) } else { Err(r) }
            }
            RegVal::Val { ty, data } => {
                let mut disp = 0u32;
                let r = RegCreateKeyExW(root(hklm), w(path).as_ptr(), 0, ptr::null(), 0, KEY_SET_VALUE | KEY_QUERY_VALUE | WOW64_64, ptr::null(), &mut k, &mut disp);
                if r != 0 { return Err(r); }
                let r = RegSetValueExW(k, w(name).as_ptr(), 0, *ty, data.as_ptr(), data.len() as u32);
                RegCloseKey(k);
                if r == 0 { Ok(disp == 1) } else { Err(r) }
            }
        }
    }
}
pub fn reg_delete_key_if_empty(hklm: bool, path: &str) -> Result<bool, u32> {
    unsafe {
        let mut k: HKEY = 0;
        let r = RegOpenKeyExW(root(hklm), w(path).as_ptr(), 0, KEY_READ | WOW64_64, &mut k);
        if r == ERROR_FILE_NOT_FOUND { return Ok(true); }
        if r != 0 { return Err(r); }
        let (mut subs, mut vals) = (0u32, 0u32);
        let r = RegQueryInfoKeyW(k, ptr::null_mut(), ptr::null_mut(), ptr::null(), &mut subs, ptr::null_mut(), ptr::null_mut(), &mut vals, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
        RegCloseKey(k);
        if r != 0 { return Err(r); }
        if subs != 0 || vals != 0 { return Ok(false); }
        let r = RegDeleteKeyW(root(hklm), w(path).as_ptr());
        if r == 0 || r == ERROR_FILE_NOT_FOUND { Ok(true) } else { Err(r) }
    }
}
pub fn reg_dword(hklm: bool, path: &str, name: &str) -> Option<u32> { reg_read(hklm, path, name).ok()?.as_dword() }
pub fn reg_text(hklm: bool, path: &str, name: &str) -> Option<String> { reg_read(hklm, path, name).ok()?.as_text() }

fn reg_text_32(hklm: bool, path: &str, name: &str) -> Option<String> {
    unsafe {
        let mut key: HKEY = 0;
        if RegOpenKeyExW(root(hklm), w(path).as_ptr(), 0, KEY_READ | 0x0200, &mut key) != 0 {
            return None;
        }
        let value_name = w(name);
        let mut ty = 0u32;
        let mut size = 0u32;
        if RegQueryValueExW(key, value_name.as_ptr(), ptr::null(), &mut ty, ptr::null_mut(), &mut size) != 0 {
            RegCloseKey(key);
            return None;
        }
        let mut data = vec![0u8; size as usize + 2];
        let mut actual = size;
        let result = RegQueryValueExW(key, value_name.as_ptr(), ptr::null(), &mut ty, data.as_mut_ptr(), &mut actual);
        RegCloseKey(key);
        if result != 0 { return None; }
        data.truncate(actual as usize);
        RegVal::Val { ty, data }.as_text()
    }
}

fn push_steam_root(roots: &mut Vec<PathBuf>, raw: &str) {
    let value = raw.trim().trim_matches('"').replace('/', "\\");
    if value.is_empty() { return; }
    let mut path = PathBuf::from(value);
    if path.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("steam.exe")).unwrap_or(false) {
        path.pop();
    }
    if !path.is_dir() { return; }
    let key = path.to_string_lossy().into_owned();
    if !roots.iter().any(|p| p.to_string_lossy().eq_ignore_ascii_case(&key)) {
        roots.push(path);
    }
}

/// Locate Steam installations and all configured library roots, using both registry views,
/// conventional per-user locations and the running Steam process. Results are local-only.
pub fn steam_library_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for (hklm, key) in [
        (false, "Software\\Valve\\Steam"),
        (true, "Software\\Valve\\Steam"),
        (true, "SOFTWARE\\WOW6432Node\\Valve\\Steam"),
    ] {
        for value in ["SteamPath", "InstallPath", "SteamExe"] {
            if let Some(path) = reg_text(hklm, key, value).or_else(|| reg_text_32(hklm, key, value)) {
                push_steam_root(&mut roots, &path);
            }
        }
    }

    for variable in ["PROGRAMFILES(X86)", "PROGRAMFILES", "ProgramW6432"] {
        if let Ok(base) = std::env::var(variable) {
            push_steam_root(&mut roots, &format!("{}\\Steam", base.trim_end_matches(['\\', '/'])));
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        push_steam_root(&mut roots, &format!("{}\\Steam", local.trim_end_matches(['\\', '/'])));
    }
    if let Some(process) = procs().into_iter().find(|p| p.name.eq_ignore_ascii_case("steam.exe")) {
        if let Some(exe) = proc_path(process.pid) { push_steam_root(&mut roots, &exe); }
    }
    push_steam_root(&mut roots, r"C:\Program Files (x86)\Steam");

    let known_roots = roots.clone();
    for root in known_roots {
        let library_file = root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(contents) = fs::read_to_string(library_file) {
            for raw in parse::steam_library_paths(&contents) {
                let candidate = PathBuf::from(raw.replace('/', "\\"));
                if candidate.join("steamapps").is_dir() {
                    push_steam_root(&mut roots, &candidate.to_string_lossy());
                }
            }
        }
    }
    roots
}
/// Returns the Windows application theme. Missing/unreadable values use the light default.
/// AppsUseLightTheme=0 means dark application surfaces; 1 means light surfaces.
pub fn system_dark() -> bool {
    reg_dword(false, "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme") == Some(0)
}
pub fn reg_multi(hklm: bool, path: &str, name: &str) -> Vec<String> {
    match reg_read(hklm, path, name) {
        Ok(RegVal::Val { ty: 7, data }) => {
            let u: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u).split('\0').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect()
        }
        _ => vec![],
    }
}
/// (name, value) pairs of a key, at most 512.
pub fn reg_values(hklm: bool, path: &str) -> Vec<(String, RegVal)> {
    let mut v = vec![];
    unsafe {
        let mut k: HKEY = 0;
        if RegOpenKeyExW(root(hklm), w(path).as_ptr(), 0, KEY_READ | WOW64_64, &mut k) != 0 { return v; }
        for i in 0..512u32 {
            let mut name = [0u16; 512];
            let mut nl = 512u32;
            let mut data = vec![0u8; 8192];
            let mut dl = 8192u32;
            let mut ty = 0u32;
            let r = RegEnumValueW(k, i, name.as_mut_ptr(), &mut nl, ptr::null(), &mut ty, data.as_mut_ptr(), &mut dl);
            if r == ERROR_NO_MORE_ITEMS { break; }
            if r != 0 { continue; }
            data.truncate(dl as usize);
            v.push((String::from_utf16_lossy(&name[..nl as usize]), RegVal::Val { ty, data }));
        }
        RegCloseKey(k);
    }
    v
}
pub fn reg_subkeys(hklm: bool, path: &str) -> Vec<String> {
    let mut v = vec![];
    unsafe {
        let mut k: HKEY = 0;
        if RegOpenKeyExW(root(hklm), w(path).as_ptr(), 0, KEY_READ | WOW64_64, &mut k) != 0 { return v; }
        for i in 0..1000u32 {
            let mut n = [0u16; 256];
            let mut len = 256u32;
            if RegEnumKeyExW(k, i, n.as_mut_ptr(), &mut len, ptr::null(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut()) != 0 { break; }
            v.push(String::from_utf16_lossy(&n[..len as usize]));
        }
        RegCloseKey(k);
    }
    v
}
/// Tell running apps the user environment changed (for WEBVIEW2_* variables).
pub fn broadcast_env() {
    unsafe { let mut r = 0usize; windows_sys::Win32::UI::WindowsAndMessaging::SendMessageTimeoutW(0xFFFF, 0x1A, 0, w("Environment").as_ptr() as isize, 2, 2000, &mut r); }
}

// ---------------- services (SCM API, checked) ----------------
struct Sc(isize);
impl Drop for Sc { fn drop(&mut self) { if self.0 != 0 { unsafe { ffi::CloseServiceHandle(self.0); } } } }
fn svc_open(name: &str, acc: u32) -> Result<(Sc, Sc), String> {
    unsafe {
        let m = Sc(ffi::OpenSCManagerW(ptr::null(), ptr::null(), 1));
        if m.0 == 0 { return Err(format!("service manager unavailable (error {})", GetLastError())); }
        let s = Sc(ffi::OpenServiceW(m.0, w(name).as_ptr(), acc));
        if s.0 == 0 { let e = GetLastError(); return Err(if e == 5 { "access denied (needs administrator)".into() } else if e == 1060 { "service not installed".into() } else { format!("cannot open service (error {})", e) }); }
        Ok((m, s))
    }
}
pub fn svc_get(name: &str) -> Result<SvcState, String> {
    unsafe {
        let (_m, s) = svc_open(name, 1 | 4)?;
        let mut buf = vec![0u8; 8192];
        let mut need = 0u32;
        if ffi::QueryServiceConfigW(s.0, buf.as_mut_ptr(), 8192, &mut need) == 0 { return Err(format!("query config failed (error {})", GetLastError())); }
        let start = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let mut d = [0u8; 16];
        let delayed = ffi::QueryServiceConfig2W(s.0, 3, d.as_mut_ptr(), 16, &mut need) != 0 && d[0] != 0;
        let mut st = [0u32; 7];
        if ffi::QueryServiceStatus(s.0, &mut st) == 0 { return Err(format!("query status failed (error {})", GetLastError())); }
        Ok(SvcState { start, delayed: delayed && start == 2, running: st[1] == 4 || st[1] == 2 })
    }
}
pub fn svc_set_config(name: &str, start: u32, delayed: bool) -> Result<(), String> {
    unsafe {
        let (_m, s) = svc_open(name, 2 | 1)?;
        if ffi::ChangeServiceConfigW(s.0, 0xFFFF_FFFF, start, 0xFFFF_FFFF, ptr::null(), ptr::null(), ptr::null_mut(), ptr::null(), ptr::null(), ptr::null(), ptr::null()) == 0 {
            return Err(format!("change start type failed (error {})", GetLastError()));
        }
        if start == 2 { let v: u32 = delayed as u32; if ffi::ChangeServiceConfig2W(s.0, 3, &v) == 0 { return Err(format!("set delayed start failed (error {})", GetLastError())); } }
        Ok(())
    }
}
fn svc_wait(s: isize, want: u32) -> bool {
    for _ in 0..50 {
        let mut st = [0u32; 7];
        unsafe { if ffi::QueryServiceStatus(s, &mut st) == 0 { return false; } }
        if st[1] == want { return true; }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    false
}
pub fn svc_stop(name: &str) -> Result<(), String> {
    unsafe {
        let (_m, s) = svc_open(name, 0x20 | 4)?;
        let mut st = [0u32; 7];
        if ffi::ControlService(s.0, 1, &mut st) == 0 { let e = GetLastError(); if e != 1062 { return Err(format!("stop failed (error {})", e)); } }
        if svc_wait(s.0, 1) { Ok(()) } else { Err("did not stop within 10 s".into()) }
    }
}
pub fn svc_start(name: &str) -> Result<(), String> {
    unsafe {
        let (_m, s) = svc_open(name, 0x10 | 4)?;
        if ffi::StartServiceW(s.0, 0, ptr::null()) == 0 { let e = GetLastError(); if e != 1056 { return Err(format!("start failed (error {})", e)); } }
        if svc_wait(s.0, 4) { Ok(()) } else { Err("did not start within 10 s".into()) }
    }
}

// ---------------- power (powrprof, resolved at runtime) ----------------
pub const SCHEME_HIGH: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const SUB_DISK: &str = "0012ee47-9041-4b5d-9b77-535fba8b1442";
pub const DISKIDLE: &str = "6738e2c4-e8a5-4a42-b16a-e040e769756e";
fn guid(s: &str) -> Option<ffi::Guid> { let (d1, d2, d3, d4) = parse::guid_parse(s)?; Some(ffi::Guid { d1, d2, d3, d4 }) }
pub fn scheme_active() -> Option<String> {
    unsafe {
        let f: unsafe extern "system" fn(isize, *mut *mut ffi::Guid) -> u32 = dynf("powrprof.dll", "PowerGetActiveScheme")?;
        let mut p: *mut ffi::Guid = ptr::null_mut();
        if f(0, &mut p) != 0 || p.is_null() { return None; }
        let g = *p;
        ffi::LocalFree(p as isize);
        Some(parse::guid_fmt(g.d1, g.d2, g.d3, g.d4))
    }
}
pub fn scheme_set(g: &str) -> Result<(), String> {
    unsafe {
        let f: unsafe extern "system" fn(isize, *const ffi::Guid) -> u32 = dynf("powrprof.dll", "PowerSetActiveScheme").ok_or("power API unavailable")?;
        let gg = guid(g).ok_or("bad plan id")?;
        match f(0, &gg) { 0 => Ok(()), e => Err(format!("switching plan failed (error {})", e)) }
    }
}
pub fn scheme_name(g: &str) -> Option<String> {
    unsafe {
        let f: unsafe extern "system" fn(isize, *const ffi::Guid, *const ffi::Guid, *const ffi::Guid, *mut u8, *mut u32) -> u32 = dynf("powrprof.dll", "PowerReadFriendlyName")?;
        let gg = guid(g)?;
        let mut buf = [0u16; 256];
        let mut sz = 512u32;
        if f(0, &gg, ptr::null(), ptr::null(), buf.as_mut_ptr() as *mut u8, &mut sz) != 0 { return None; }
        Some(from_w(&buf))
    }
}
pub fn pval_read(scheme: &str, sub: &str, setting: &str) -> Option<u32> {
    unsafe {
        let f: unsafe extern "system" fn(isize, *const ffi::Guid, *const ffi::Guid, *const ffi::Guid, *mut u32) -> u32 = dynf("powrprof.dll", "PowerReadACValueIndex")?;
        let (a, b, c) = (guid(scheme)?, guid(sub)?, guid(setting)?);
        let mut v = 0u32;
        if f(0, &a, &b, &c, &mut v) != 0 { return None; }
        Some(v)
    }
}
pub fn pval_write(scheme: &str, sub: &str, setting: &str, v: u32) -> Result<(), String> {
    unsafe {
        let f: unsafe extern "system" fn(isize, *const ffi::Guid, *const ffi::Guid, *const ffi::Guid, u32) -> u32 = dynf("powrprof.dll", "PowerWriteACValueIndex").ok_or("power API unavailable")?;
        let (a, b, c) = (guid(scheme).ok_or("bad id")?, guid(sub).ok_or("bad id")?, guid(setting).ok_or("bad id")?);
        match f(0, &a, &b, &c, v) { 0 => Ok(()), e => Err(format!("write power setting failed (error {})", e)) }
    }
}

// ---------------- processes ----------------
#[derive(Clone, Debug)]
pub struct Proc { pub pid: u32, pub ppid: u32, pub name: String }
pub fn procs() -> Vec<Proc> {
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        let mut v = vec![];
        if s == INVALID_HANDLE_VALUE { return v; }
        let mut e: PROCESSENTRY32W = mem::zeroed();
        e.dwSize = mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(s, &mut e) != 0 {
            loop {
                v.push(Proc { pid: e.th32ProcessID, ppid: e.th32ParentProcessID, name: from_w(&e.szExeFile).to_lowercase() });
                if Process32NextW(s, &mut e) == 0 { break; }
            }
        }
        CloseHandle(s);
        v
    }
}
struct H(HANDLE);
impl Drop for H { fn drop(&mut self) { if self.0 != 0 { unsafe { CloseHandle(self.0); } } } }
const QLIM: u32 = 0x1000;
fn open(pid: u32, acc: u32) -> Option<H> { let h = unsafe { OpenProcess(acc, 0, pid) }; if h == 0 { None } else { Some(H(h)) } }
pub fn proc_path(pid: u32) -> Option<String> {
    let h = open(pid, QLIM)?;
    let mut buf = [0u16; 1024];
    let mut len = 1024u32;
    if unsafe { QueryFullProcessImageNameW(h.0, 0, buf.as_mut_ptr(), &mut len) } == 0 { return None; }
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}
pub fn ft(f: FILETIME) -> u64 { ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64 }
/// (creation FILETIME, kernel+user 100ns)
pub fn proc_times(pid: u32) -> Option<(u64, u64)> {
    let h = open(pid, QLIM)?;
    unsafe {
        let (mut c, mut e, mut k, mut u) = (mem::zeroed(), mem::zeroed(), mem::zeroed(), mem::zeroed());
        if GetProcessTimes(h.0, &mut c, &mut e, &mut k, &mut u) == 0 { return None; }
        Some((ft(c), ft(k) + ft(u)))
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct PMem { pub ws: u64, pub private: u64, pub peak_ws: u64, pub faults: u32 }
pub fn proc_mem(pid: u32) -> Option<PMem> {
    let h = open(pid, QLIM)?;
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS_EX = mem::zeroed();
        c.cb = mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        if K32GetProcessMemoryInfo(h.0, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, c.cb) == 0 { return None; }
        Some(PMem { ws: c.WorkingSetSize as u64, private: c.PrivateUsage as u64, peak_ws: c.PeakWorkingSetSize as u64, faults: c.PageFaultCount })
    }
}
/// (read bytes, write bytes)
pub fn proc_io(pid: u32) -> Option<(u64, u64)> {
    let h = open(pid, QLIM)?;
    let mut io = [0u64; 6];
    if unsafe { ffi::GetProcessIoCounters(h.0, &mut io) } == 0 { return None; }
    Some((io[3], io[4]))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alive { Yes, No, Unknown }
pub fn proc_alive(pid: u32) -> Alive {
    unsafe {
        let h = OpenProcess(0x0010_0000 | QLIM, 0, pid);
        if h == 0 { return if GetLastError() == ERROR_INVALID_PARAMETER { Alive::No } else { Alive::Unknown }; }
        let r = WaitForSingleObject(h, 0);
        CloseHandle(h);
        match r { 258 => Alive::Yes, 0 => Alive::No, _ => Alive::Unknown }
    }
}
pub fn prio_get(pid: u32) -> Option<u32> { let h = open(pid, QLIM)?; let p = unsafe { GetPriorityClass(h.0) }; if p == 0 { None } else { Some(p) } }
pub fn prio_set(pid: u32, p: u32) -> bool { match open(pid, 0x0200 | QLIM) { Some(h) => unsafe { SetPriorityClass(h.0, p) != 0 }, None => false } }
/// Identity check before touching a process again: same creation time and image path.
pub fn same_process(pid: u32, created: u64, path: &str) -> bool {
    proc_times(pid).map(|t| t.0) == Some(created) && proc_path(pid).map(|p| boostopia::core::profiles::normalize(&p)) == Some(boostopia::core::profiles::normalize(path))
}
/// Empties one process working set. Returns (ws before, ws after).
pub fn trim_pid(pid: u32) -> Option<(u64, u64)> {
    let before = proc_mem(pid)?.ws;
    let h = open(pid, QLIM | 0x0100)?;
    if unsafe { K32EmptyWorkingSet(h.0) } == 0 { return None; }
    drop(h);
    Some((before, proc_mem(pid).map(|m| m.ws).unwrap_or(before)))
}
pub fn trim_self() { unsafe { K32EmptyWorkingSet(GetCurrentProcess()); } }

// ---------------- memory ----------------
#[derive(Clone, Copy, Debug, Default)]
pub struct Mem { pub total: u64, pub avail: u64, pub load: u32 }
pub fn mem_status() -> Option<Mem> {
    unsafe {
        let mut m: MEMORYSTATUSEX = mem::zeroed();
        m.dwLength = mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) == 0 { return None; }
        Some(Mem { total: m.ullTotalPhys, avail: m.ullAvailPhys, load: m.dwMemoryLoad })
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Perf { pub commit: u64, pub limit: u64, pub peak: u64, pub page: u64, pub cache: u64, pub kpaged: u64, pub knonpaged: u64, pub procs: u32, pub threads: u32, pub handles: u32 }
pub fn perf_info() -> Option<Perf> {
    unsafe {
        let mut p: PERFORMANCE_INFORMATION = mem::zeroed();
        p.cb = mem::size_of::<PERFORMANCE_INFORMATION>() as u32;
        if K32GetPerformanceInfo(&mut p, p.cb) == 0 || p.PageSize == 0 { return None; }
        let b = |n: usize| n as u64 * p.PageSize as u64;
        Some(Perf { commit: b(p.CommitTotal), limit: b(p.CommitLimit), peak: b(p.CommitPeak), page: p.PageSize as u64, cache: b(p.SystemCache), kpaged: b(p.KernelPaged), knonpaged: b(p.KernelNonpaged), procs: p.ProcessCount, threads: p.ThreadCount, handles: p.HandleCount })
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Lists { pub free_mb: u64, pub standby_mb: u64, pub modified_mb: u64, pub standby_low_mb: u64 }
/// SystemMemoryListInformation (class 80): internal, so resolved at runtime and fully validated.
pub fn mem_lists(page: u64) -> Option<Lists> {
    unsafe {
        let f: unsafe extern "system" fn(u32, *mut usize, u32, *mut u32) -> i32 = dynf("ntdll.dll", "NtQuerySystemInformation")?;
        let mut b = [0usize; 22];
        let mut ret = 0u32;
        if f(80, b.as_mut_ptr(), 176, &mut ret) != 0 || ret < 176 { return None; }
        let mb = |p: usize| p as u64 * page / 1048576;
        let standby: usize = b[5..13].iter().sum();
        let total = b[0] + b[1] + b[2] + standby;
        if total == 0 { return None; }
        Some(Lists { free_mb: mb(b[0] + b[1]), standby_mb: mb(standby), modified_mb: mb(b[2]), standby_low_mb: mb(b[5] + b[6] + b[7] + b[8] + b[9]) })
    }
}
pub fn enable_priv(name: &str) -> Result<(), String> {
    unsafe {
        let mut t: HANDLE = 0;
        if OpenProcessToken(GetCurrentProcess(), 0x28, &mut t) == 0 { return Err(format!("cannot open token (error {})", GetLastError())); }
        let t = H(t);
        let mut luid: LUID = mem::zeroed();
        if LookupPrivilegeValueW(ptr::null(), w(name).as_ptr(), &mut luid) == 0 { return Err(format!("unknown privilege (error {})", GetLastError())); }
        let tp = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: 2 }] };
        SetLastError(0);
        if AdjustTokenPrivileges(t.0, 0, &tp, 0, ptr::null_mut(), ptr::null_mut()) == 0 { return Err(format!("adjust failed (error {})", GetLastError())); }
        if GetLastError() == 1300 { return Err("privilege not held (needs administrator)".into()); }
        Ok(())
    }
}
/// 4 = whole standby list, 5 = low-priority standby only. Returns checked NTSTATUS.
pub fn purge_standby(low_only: bool) -> Result<(), String> {
    enable_priv("SeProfileSingleProcessPrivilege")?;
    unsafe {
        let f: unsafe extern "system" fn(u32, *mut i32, u32) -> i32 = dynf("ntdll.dll", "NtSetSystemInformation").ok_or("not supported on this Windows")?;
        let mut cmd: i32 = if low_only { 5 } else { 4 };
        match f(80, &mut cmd, 4) {
            0 => Ok(()),
            s if s as u32 == 0xC000_0061 || s as u32 == 0xC000_0022 => Err("permission denied (needs administrator)".into()),
            s if s as u32 == 0xC000_0003 || s as u32 == 0xC000_0002 => Err("not supported on this Windows build".into()),
            s => Err(format!("failed (NTSTATUS 0x{:08X})", s as u32)),
        }
    }
}
pub fn is_elevated() -> bool {
    unsafe {
        let mut t: HANDLE = 0;
        if OpenProcessToken(GetCurrentProcess(), 8, &mut t) == 0 { return false; }
        let t = H(t);
        let mut e = 0u32;
        let mut n = 0u32;
        GetTokenInformation(t.0, 20, &mut e as *mut u32 as *mut _, 4, &mut n) != 0 && e != 0
    }
}

// ---------------- shell / processes we start ----------------
pub fn shell_open(target: &str, args: Option<&str>) -> bool {
    let a = args.map(w);
    unsafe { ShellExecuteW(0, w("open").as_ptr(), w(target).as_ptr(), a.as_ref().map(|x| x.as_ptr()).unwrap_or(ptr::null()), ptr::null(), 1) as isize > 32 }
}
/// Starts `exe args` elevated (UAC) and waits. Err when the user declines or it cannot start.
pub fn run_elevated_wait(exe: &str, args: &str, timeout_ms: u32) -> Result<u32, String> {
    unsafe {
        let (verb, file, params) = (w("runas"), w(exe), w(args));
        let mut i: SHELLEXECUTEINFOW = mem::zeroed();
        i.cbSize = mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        i.fMask = 0x40 | 0x400; // NOCLOSEPROCESS | NOASYNC
        i.lpVerb = verb.as_ptr(); i.lpFile = file.as_ptr(); i.lpParameters = params.as_ptr(); i.nShow = 0;
        if ShellExecuteExW(&mut i) == 0 { let e = GetLastError(); return Err(if e == 1223 { "cancelled at the Windows admin prompt".into() } else { format!("could not start the admin helper (error {})", e) }); }
        if i.hProcess == 0 { return Err("admin helper did not start".into()); }
        let h = H(i.hProcess);
        if WaitForSingleObject(h.0, timeout_ms) != 0 { return Err("admin helper timed out".into()); }
        let mut code = 0u32;
        GetExitCodeProcess(h.0, &mut code);
        Ok(code)
    }
}
pub const NOWIN: u32 = 0x0800_0000;
/// Runs a system tool hidden; returns (exit code, combined output). Exit codes are always checked by callers.
pub fn run(exe: &str, args: &[&str]) -> (i32, String) {
    use std::os::windows::process::CommandExt;
    match std::process::Command::new(exe).args(args).creation_flags(NOWIN).output() {
        Ok(o) => (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))),
        Err(e) => (-1, e.to_string()),
    }
}

/// Runs a hidden system tool with a hard deadline. Stdout and stderr are drained on
/// separate reader threads so a full pipe cannot deadlock the child while we poll it.
/// Exit code -2 means Boostopia terminated the process after the timeout.
pub fn run_timeout(exe: &str, args: &[&str], timeout_ms: u32) -> (i32, String) {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let mut child = match std::process::Command::new(exe)
        .args(args)
        .creation_flags(NOWIN)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => return (-1, error.to_string()),
    };

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stdout_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = stdout { let _ = pipe.read_to_end(&mut bytes); }
        bytes
    });
    let stderr_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = stderr { let _ = pipe.read_to_end(&mut bytes); }
        bytes
    });

    let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
    let (exit_code, timed_out) = loop {
        match child.try_wait() {
            Ok(Some(status)) => break (status.code().unwrap_or(-1), false),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(40)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                break (-2, true);
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                let out = stdout_reader.join().unwrap_or_default();
                let err = stderr_reader.join().unwrap_or_default();
                return (-1, format!("{}{}process wait failed: {}", String::from_utf8_lossy(&out), String::from_utf8_lossy(&err), error));
            }
        }
    };

    let out = stdout_reader.join().unwrap_or_default();
    let err = stderr_reader.join().unwrap_or_default();
    let mut combined = format!("{}{}", String::from_utf8_lossy(&out), String::from_utf8_lossy(&err));
    if timed_out {
        combined.push_str(&format!("\nBoostopia stopped the command after {} ms.", timeout_ms));
    }
    (exit_code, combined)
}

// ---------------- storage ----------------
pub fn disk_free(root_path: &str) -> Option<(u64, u64)> {
    unsafe { let (mut a, mut t, mut f) = (0u64, 0u64, 0u64); if GetDiskFreeSpaceExW(w(root_path).as_ptr(), &mut a, &mut t, &mut f) == 0 { None } else { Some((a, t)) } }
}
pub fn drive_type(letter: char) -> u32 { unsafe { GetDriveTypeW(w(&format!("{}:\\", letter)).as_ptr()) } }
/// V12.1.2: GUID path ("\\?\Volume{..}\") of the volume that really holds `path`; CreateFileW + GetFinalPathNameByHandleW(VOLUME_NAME_GUID=1)
/// follows symlinks/junctions/mount points. None if it cannot be resolved.
pub fn volume_guid_of_path(path: &str) -> Option<String> {
    unsafe {
        let h = CreateFileW(w(path).as_ptr(), 0, 7, ptr::null(), 3, 0x0200_0000, 0); // share R/W/D, OPEN_EXISTING, BACKUP_SEMANTICS
        if h == INVALID_HANDLE_VALUE { return None; }
        let mut buf = [0u16; 1024];
        let n = GetFinalPathNameByHandleW(h, buf.as_mut_ptr(), buf.len() as u32, 1);
        CloseHandle(h);
        if n == 0 || n as usize >= buf.len() { return None; }
        let s = String::from_utf16_lossy(&buf[..n as usize]);
        let end = s.find('}')?;
        Some(format!("{}\\", &s[..=end]))
    }
}
pub fn volume_guid_of_letter(letter: char) -> Option<String> {
    unsafe {
        let mut buf = [0u16; 64];
        if GetVolumeNameForVolumeMountPointW(w(&format!("{}:\\", letter)).as_ptr(), buf.as_mut_ptr(), buf.len() as u32) == 0 { return None; }
        let n = buf.iter().position(|&c| c == 0)?;
        Some(String::from_utf16_lossy(&buf[..n]))
    }
}
/// Drive letter of the game's volume, or None when it cannot be proven (directory mount, UNC, unresolved, ambiguous).
pub fn game_volume_letter(path: &str) -> Option<char> {
    let g = volume_guid_of_path(path)?;
    let letters: Vec<(char, Option<String>)> = drives().into_iter().map(|l| (l, volume_guid_of_letter(l))).collect();
    boostopia::core::pulse::prove_volume_letter(Some(&g), &letters)
}
pub fn drives() -> Vec<char> { let m = unsafe { GetLogicalDrives() }; (0..26).filter(|i| m & (1 << i) != 0).map(|i| (b'A' + i as u8) as char).collect() }
/// IOCTL_STORAGE_QUERY_PROPERTY / StorageDeviceSeekPenaltyProperty. None = not reported.
pub fn seek_penalty(letter: char) -> Option<bool> {
    unsafe {
        let h = CreateFileW(w(&format!("\\\\.\\{}:", letter)).as_ptr(), 0, 3, ptr::null(), 3, 0, 0);
        if h == INVALID_HANDLE_VALUE { return None; }
        let h = H(h);
        let q: [u32; 3] = [7, 0, 0];
        let mut out = [0u8; 12];
        let mut ret = 0u32;
        if ffi::DeviceIoControl(h.0, 0x002D_1400, q.as_ptr() as *const u8, 12, out.as_mut_ptr(), 12, &mut ret, ptr::null_mut()) == 0 || ret < 9 { return None; }
        Some(out[8] != 0)
    }
}

// ---------------- recycle bin / dns ----------------
pub fn recycle_bin() -> Option<(u64, u64)> {
    unsafe { let mut i = ffi::RbInfo { cb: mem::size_of::<ffi::RbInfo>() as u32, size: 0, items: 0 }; if ffi::SHQueryRecycleBinW(ptr::null(), &mut i) != 0 { None } else { Some((i.size.max(0) as u64, i.items.max(0) as u64)) } }
}
pub fn empty_recycle_bin() -> Result<(), String> {
    match unsafe { ffi::SHEmptyRecycleBinW(0, ptr::null(), 1 | 2 | 4) } { 0 => Ok(()), h if h as u32 == 0x8000_FFFF => Ok(()), h => Err(format!("failed (0x{:08X})", h as u32)) }
}
pub fn flush_dns() -> Result<(), String> {
    unsafe {
        match dynf::<unsafe extern "system" fn() -> i32>("dnsapi.dll", "DnsFlushResolverCache") {
            Some(f) => if f() != 0 { Ok(()) } else { Err("DNS flush reported failure".into()) },
            None => { let (c, _) = run("ipconfig", &["/flushdns"]); if c == 0 { Ok(()) } else { Err(format!("ipconfig /flushdns exit {}", c)) } }
        }
    }
}

// ---------------- GPU adapters (DXGI via raw vtable; no COM crate) ----------------
#[derive(Clone, Debug, Default)]
pub struct Adapter { pub name: String, pub vendor: u32, pub dedicated: u64, pub shared: u64, pub software: bool }
pub fn adapters() -> Vec<Adapter> {
    let mut v = vec![];
    unsafe {
        let Some(create) = dynf::<unsafe extern "system" fn(*const ffi::Guid, *mut *mut usize) -> i32>("dxgi.dll", "CreateDXGIFactory1") else { return v };
        let iid = ffi::Guid { d1: 0x770aae78, d2: 0xf26f, d3: 0x4dba, d4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87] };
        let mut fac: *mut usize = ptr::null_mut();
        if create(&iid, &mut fac) != 0 || fac.is_null() { return v; }
        let fvt = *(fac as *const *const usize);
        let enum1: unsafe extern "system" fn(*mut usize, u32, *mut *mut usize) -> i32 = mem::transmute(*fvt.add(12));
        let frel: unsafe extern "system" fn(*mut usize) -> u32 = mem::transmute(*fvt.add(2));
        for i in 0..8u32 {
            let mut ad: *mut usize = ptr::null_mut();
            if enum1(fac, i, &mut ad) != 0 || ad.is_null() { break; }
            let avt = *(ad as *const *const usize);
            let desc1: unsafe extern "system" fn(*mut usize, *mut u8) -> i32 = mem::transmute(*avt.add(10));
            let arel: unsafe extern "system" fn(*mut usize) -> u32 = mem::transmute(*avt.add(2));
            let mut d = [0u8; 320]; // DXGI_ADAPTER_DESC1 is 312 bytes on x64
            if desc1(ad, d.as_mut_ptr()) == 0 {
                let name: Vec<u16> = d[..256].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                let u32at = |o: usize| u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]);
                let u64at = |o: usize| u64::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3], d[o + 4], d[o + 5], d[o + 6], d[o + 7]]);
                v.push(Adapter { name: from_w(&name), vendor: u32at(256), dedicated: u64at(272), shared: u64at(288), software: u32at(304) & 2 != 0 });
            }
            arel(ad);
        }
        frel(fac);
    }
    v
}

// ---------------- PDH (persistent query; only opened while a game/session is active) ----------------
#[repr(C)]
struct FmtVal { status: u32, pad: u32, v: f64 }
use boostopia::core::collect::ReadStatus;
type PdhOpen = unsafe extern "system" fn(*const u16, usize, *mut isize) -> u32;
type PdhAdd = unsafe extern "system" fn(isize, *const u16, usize, *mut isize) -> u32;
type PdhCollect = unsafe extern "system" fn(isize) -> u32;
type PdhGet = unsafe extern "system" fn(isize, u32, *mut u32, *mut FmtVal) -> u32;
type PdhArr = unsafe extern "system" fn(isize, u32, *mut u32, *mut u32, *mut u8) -> u32;
type PdhClose = unsafe extern "system" fn(isize) -> u32;
pub struct Pdh { q: isize, get: PdhGet, arr: PdhArr, collect: PdhCollect, close: PdhClose, pub page_reads: isize, pub disk_lat: isize, pub disk_q: isize, pub disk_wlat: isize, pub dpc: isize, pub intr: isize, pub cores: isize, pub gpu: isize, pub drive: Option<char>, disk_inst: isize, t0: std::time::Instant, cs: std::sync::Mutex<boostopia::core::collect::CollectState>, inst_ok: std::sync::atomic::AtomicBool }
impl Pdh {
    /// `drive` None = volume unknown: no LogicalDisk counter is added (never defaults to C:).
    pub fn open(drive: Option<char>) -> Option<Pdh> {
        unsafe {
            let open: PdhOpen = dynf("pdh.dll", "PdhOpenQueryW")?;
            let add: PdhAdd = dynf("pdh.dll", "PdhAddEnglishCounterW")?;
            // Resolve every PDH entry point first so a late failure cannot leak an opened query.
            let (get_fn, arr_fn, collect_fn, close_fn): (PdhGet, PdhArr, PdhCollect, PdhClose) = (dynf("pdh.dll", "PdhGetFormattedCounterValue")?, dynf("pdh.dll", "PdhGetFormattedCounterArrayW")?, dynf("pdh.dll", "PdhCollectQueryData")?, dynf("pdh.dll", "PdhCloseQuery")?);
            let mut q = 0isize;
            if open(ptr::null(), 0, &mut q) != 0 { return None; }
            let c = |path: &str| -> isize { let mut h = 0isize; if add(q, w(path).as_ptr(), 0, &mut h) == 0 { h } else { 0 } };
            let dc = |name: &str| -> isize { match drive { Some(d) => c(&format!("\\LogicalDisk({}:)\\{}", d, name)), None => 0 } };
            let p = Pdh {
                q, get: get_fn, arr: arr_fn, collect: collect_fn, close: close_fn,
                page_reads: c("\\Memory\\Page Reads/sec"),
                disk_lat: dc("Avg. Disk sec/Read"),
                disk_wlat: dc("Avg. Disk sec/Write"),
                disk_q: dc("Current Disk Queue Length"),
                dpc: c("\\Processor(_Total)\\% DPC Time"),
                intr: c("\\Processor(_Total)\\% Interrupt Time"),
                cores: c("\\Processor(*)\\% Processor Time"),
                gpu: c("\\GPU Engine(*)\\Utilization Percentage"),
                drive,
                disk_inst: match drive { Some(_) => c("\\LogicalDisk(*)\\Avg. Disk sec/Write"), None => 0 },
                t0: std::time::Instant::now(), cs: Default::default(), inst_ok: Default::default(),
            };
            p.collect(); // priming collection; a failure here simply leaves the state unprimed (all values unavailable)
            Some(p)
        }
    }
    /// Runs PdhCollectQueryData and records the outcome (with its raw status code). Returns false on failure; a failure invalidates all values until re-primed.
    pub fn collect(&self) -> bool {
        let r = unsafe { (self.collect)(self.q) }; // 0 = ERROR_SUCCESS
        let now = self.t0.elapsed().as_millis() as u64;
        self.cs.lock().unwrap_or_else(|e| e.into_inner()).record_code(now, if r == 0 { None } else { Some(r) });
        r == 0
    }
    /// True only when the last two collections both succeeded (no failure since) and were >= MIN_INTERVAL_MS apart.
    pub fn interval_ok(&self) -> bool { self.cs.lock().unwrap_or_else(|e| e.into_inner()).interval_ok() }
    /// Actual interval between the last two successful collections.
    pub fn last_interval_ms(&self) -> Option<u64> { self.cs.lock().unwrap_or_else(|e| e.into_inner()).last_interval_ms() }
    /// Why counter `h` cannot be read now: NotOpened (handle 0), else the collection state (Priming / CollectFailed / AccessDenied).
    fn gate(&self, h: isize) -> Result<(), ReadStatus> {
        if h == 0 { return Err(ReadStatus::NotOpened); }
        self.cs.lock().unwrap_or_else(|e| e.into_inner()).gate()
    }
    /// Ok once the LogicalDisk instance "X:" is seen in the live PDH instance list. Err says why not (UnknownVolume, NotOpened, Priming, CollectFailed, AccessDenied, InstanceUnverified, ...).
    pub fn volume_gate(&self) -> Result<(), ReadStatus> {
        use std::sync::atomic::Ordering::Relaxed;
        let d = self.drive.ok_or(ReadStatus::UnknownVolume)?;
        self.gate(self.disk_inst)?; // failed/unprimed collection: nothing is verified or fresh
        if self.inst_ok.load(Relaxed) { return Ok(()); }
        let names = self.array_st(self.disk_inst).map_err(|e| if e == ReadStatus::NoInstances { ReadStatus::InstanceUnverified } else { e })?;
        let want = format!("{}:", d);
        if names.iter().any(|(n, _)| n.eq_ignore_ascii_case(&want)) { self.inst_ok.store(true, Relaxed); Ok(()) } else { Err(ReadStatus::InstanceUnverified) }
    }
    /// Some(true) = verified; Some(false) = instance list read but the drive is absent; None = not determinable now (see `volume_gate` for why).
    pub fn drive_verified(&self) -> Option<bool> {
        match self.volume_gate() { Ok(()) => Some(true), Err(ReadStatus::InstanceUnverified) => Some(false), Err(_) => None }
    }
    /// LogicalDisk counter value, only when the drive's PDH instance is verified.
    pub fn dvalue_st(&self, h: isize) -> Result<f64, ReadStatus> { self.volume_gate()?; self.value_st(h) }
    pub fn dvalue(&self, h: isize) -> Option<f64> { self.dvalue_st(h).ok() }
    pub fn value_st(&self, h: isize) -> Result<f64, ReadStatus> {
        self.gate(h)?;
        unsafe {
            let mut v = FmtVal { status: 0, pad: 0, v: 0.0 }; let mut t = 0u32;
            let r = (self.get)(h, 0x200, &mut t, &mut v);
            boostopia::core::collect::classify_read(r, v.status)?;
            Ok(v.v)
        }
    }
    pub fn value(&self, h: isize) -> Option<f64> { self.value_st(h).ok() }
    /// (instance name, value) for wildcard counters. Err carries the cause; instances with an unusable CStatus are skipped (all unusable -> InvalidCStatus).
    pub fn array_st(&self, h: isize) -> Result<Vec<(String, f64)>, ReadStatus> {
        self.gate(h)?;
        unsafe {
            let (mut sz, mut n) = (0u32, 0u32);
            let r = (self.arr)(h, 0x200, &mut sz, &mut n, ptr::null_mut());
            if r == 0 { return Err(ReadStatus::NoInstances); }
            if r != 0x8000_07D2 { return Err(boostopia::core::collect::classify_ret(r)); } // PDH_MORE_DATA is the expected answer to a size query
            if sz == 0 { return Err(ReadStatus::NoInstances); }
            let mut buf = vec![0u8; sz as usize + 64];
            let r2 = (self.arr)(h, 0x200, &mut sz, &mut n, buf.as_mut_ptr());
            if r2 != 0 { return Err(boostopia::core::collect::classify_ret(r2)); }
            if n == 0 { return Err(ReadStatus::NoInstances); }
            let mut v = Vec::with_capacity(n as usize);
            let mut bad: Option<u32> = None;
            for i in 0..n as usize {
                let item = buf.as_ptr().add(i * 24);
                let name_ptr = *(item as *const *const u16);
                let fv = &*(item.add(8) as *const FmtVal);
                let mut len = 0usize;
                while !name_ptr.is_null() && *name_ptr.add(len) != 0 && len < 512 { len += 1; }
                let name = if name_ptr.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(name_ptr, len)) };
                if boostopia::core::collect::cstatus_usable(fv.status) { v.push((name, fv.v)); } else if bad.is_none() { bad = Some(fv.status); }
            }
            if v.is_empty() { return Err(ReadStatus::InvalidCStatus(bad.unwrap_or(0))); }
            Ok(v)
        }
    }
    pub fn array(&self, h: isize) -> Option<Vec<(String, f64)>> { self.array_st(h).ok() }
    pub fn max_core_st(&self) -> Result<f64, ReadStatus> {
        self.array_st(self.cores)?.into_iter().filter(|(n, _)| !n.contains("_Total")).map(|x| x.1).fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b)))).ok_or(ReadStatus::NoInstances)
    }
    pub fn max_core(&self) -> Option<f64> { self.max_core_st().ok() }
    /// Sum of 3D-engine utilisation for one PID (GPU Engine instances "pid_1234_..._engtype_3D").
    pub fn gpu_3d_st(&self, pid: u32) -> Result<f64, ReadStatus> {
        let tag = format!("pid_{}_", pid);
        let v = self.array_st(self.gpu)?;
        Ok(v.iter().filter(|(n, _)| n.contains(&tag) && n.to_lowercase().contains("engtype_3d")).map(|x| x.1).sum::<f64>().min(100.0))
    }
    pub fn gpu_3d(&self, pid: u32) -> Option<f64> { self.gpu_3d_st(pid).ok() }
}
impl Drop for Pdh { fn drop(&mut self) { unsafe { (self.close)(self.q); } } }

// ---------------- event log (wevtapi at runtime, wevtutil fallback) ----------------
/// Returns raw event XML strings, newest first, at most `max`.
pub fn query_events(channel: &str, xpath: &str, max: usize) -> Result<Vec<String>, String> {
    unsafe {
        type Q = unsafe extern "system" fn(isize, *const u16, *const u16, u32) -> isize;
        type N = unsafe extern "system" fn(isize, u32, *mut isize, u32, u32, *mut u32) -> i32;
        type R = unsafe extern "system" fn(isize, isize, u32, u32, *mut u16, *mut u32, *mut u32) -> i32;
        type C = unsafe extern "system" fn(isize) -> i32;
        if let (Some(q), Some(n), Some(r), Some(c)) = (dynf::<Q>("wevtapi.dll", "EvtQuery"), dynf::<N>("wevtapi.dll", "EvtNext"), dynf::<R>("wevtapi.dll", "EvtRender"), dynf::<C>("wevtapi.dll", "EvtClose")) {
            let rs = q(0, w(channel).as_ptr(), w(xpath).as_ptr(), 1 | 0x200);
            if rs != 0 {
                let mut out = vec![];
                'outer: while out.len() < max {
                    let mut evs = [0isize; 16];
                    let mut got = 0u32;
                    if n(rs, 16, evs.as_mut_ptr(), 2000, 0, &mut got) == 0 { break; }
                    for &e in &evs[..got as usize] {
                        let mut buf = vec![0u16; 16384];
                        let (mut used, mut props) = (0u32, 0u32);
                        if r(0, e, 1, (buf.len() * 2) as u32, buf.as_mut_ptr(), &mut used, &mut props) != 0 { out.push(from_w(&buf)); }
                        c(e);
                        if out.len() >= max { break 'outer; }
                    }
                }
                c(rs);
                return Ok(out);
            }
        }
    }
    // Fallback: one bounded wevtutil call (manual action only, never polled).
    let (code, out) = run_timeout("wevtutil", &["qe", channel, &format!("/q:{}", xpath), &format!("/c:{}", max), "/rd:true", "/f:xml"], 12_000);
    if code != 0 { return Err(format!("event log query failed ({})", out.trim().chars().take(120).collect::<String>())); }
    Ok(parse::split_events(&out).into_iter().map(|s| s.to_string()).collect())
}

// ---------------- misc system facts ----------------
pub fn os_text() -> String {
    let p = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let build: u32 = reg_text(true, p, "CurrentBuild").and_then(|b| b.parse().ok()).unwrap_or(0);
    let ubr = reg_dword(true, p, "UBR").unwrap_or(0);
    let disp = reg_text(true, p, "DisplayVersion").unwrap_or_default();
    let name = reg_text(true, p, "ProductName").unwrap_or_else(|| "Windows".into());
    let name = if build >= 22000 { name.replace("Windows 10", "Windows 11") } else { name };
    format!("{} {} (build {}.{})", name, disp, build, ubr)
}
pub fn os_build() -> u32 { reg_text(true, "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuild").and_then(|b| b.parse().ok()).unwrap_or(0) }
pub fn cpu_text() -> String {
    let n = reg_text(true, "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString").unwrap_or_else(|| "Unknown CPU".into());
    format!("{} · {} threads", n.trim(), std::thread::available_parallelism().map(|x| x.get()).unwrap_or(0))
}
/// (adapter name, driver version, driver date) from the display class key.
pub fn gpu_drivers() -> Vec<(String, String, String)> {
    let base = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
    reg_subkeys(true, base).into_iter().filter(|k| k.len() == 4 && k.chars().all(|c| c.is_ascii_digit())).filter_map(|k| {
        let p = format!("{}\\{}", base, k);
        Some((reg_text(true, &p, "DriverDesc")?, reg_text(true, &p, "DriverVersion").unwrap_or_default(), reg_text(true, &p, "DriverDate").unwrap_or_default()))
    }).collect()
}
pub fn display_mode() -> Option<(u32, u32, u32)> {
    unsafe {
        use windows_sys::Win32::Graphics::Gdi::*;
        let mut d: DEVMODEW = mem::zeroed();
        d.dmSize = mem::size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(ptr::null(), ENUM_CURRENT_SETTINGS, &mut d) == 0 { return None; }
        Some((d.dmPelsWidth, d.dmPelsHeight, d.dmDisplayFrequency))
    }
}
pub fn known(var: &str) -> Option<String> { std::env::var(var).ok().filter(|v| !v.trim().is_empty()) }
