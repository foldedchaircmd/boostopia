//! Disk cleanup: category catalogue + a bounded walker that previews sizes and deletes only
//! files (older than a minimum age), skipping anything locked, reparse points and the roots.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, Debug)]
pub struct Cat {
    pub id: &'static str,
    pub name: &'static str,
    pub note: &'static str,
    pub admin: bool,
    /// shown unticked by default and needs explicit opt-in
    pub opt_in: bool,
    /// only files older than this many hours are removed
    pub min_age_h: u64,
    /// path templates; %VAR% expanded from the environment, '*' as last segment = glob prefix
    pub paths: &'static [&'static str],
}

pub const CATS: &[Cat] = &[
    Cat { id: "utemp", name: "Your temp files", note: "Files older than 24 h in %TEMP%.", admin: false, opt_in: false, min_age_h: 24, paths: &["%TEMP%"] },
    Cat { id: "wtemp", name: "Windows temp files", note: "C:\\Windows\\Temp, older than 24 h.", admin: true, opt_in: false, min_age_h: 24, paths: &["%SystemRoot%\\Temp"] },
    Cat { id: "dumps", name: "Crash dumps & error reports", note: "Old app crash dumps and Windows Error Reporting archives. Keep them if you are still debugging a crash.", admin: false, opt_in: false, min_age_h: 72, paths: &["%LOCALAPPDATA%\\CrashDumps", "%LOCALAPPDATA%\\Microsoft\\Windows\\WER\\ReportArchive", "%LOCALAPPDATA%\\Microsoft\\Windows\\WER\\ReportQueue"] },
    Cat { id: "sysdumps", name: "System crash dumps", note: "Minidumps + WER reports for all users. Needed to analyse blue screens; keep if unsolved.", admin: true, opt_in: true, min_age_h: 72, paths: &["%SystemRoot%\\Minidump", "%ProgramData%\\Microsoft\\Windows\\WER\\ReportArchive", "%ProgramData%\\Microsoft\\Windows\\WER\\ReportQueue"] },
    Cat { id: "wu", name: "Windows Update download cache", note: "Already-installed update downloads. Windows re-downloads if needed.", admin: true, opt_in: false, min_age_h: 72, paths: &["%SystemRoot%\\SoftwareDistribution\\Download"] },
    Cat { id: "do", name: "Delivery Optimization cache", note: "Update pieces shared with other PCs.", admin: true, opt_in: false, min_age_h: 24, paths: &["%SystemRoot%\\ServiceProfiles\\NetworkService\\AppData\\Local\\Microsoft\\Windows\\DeliveryOptimization\\Cache"] },
    Cat { id: "thumbs", name: "Thumbnail cache", note: "Explorer rebuilds thumbnails; files in use are skipped.", admin: false, opt_in: false, min_age_h: 0, paths: &["%LOCALAPPDATA%\\Microsoft\\Windows\\Explorer\\thumbcache_*", "%LOCALAPPDATA%\\Microsoft\\Windows\\Explorer\\iconcache_*"] },
    Cat { id: "shader", name: "GPU shader caches", note: "DirectX/AMD/NVIDIA/Intel caches. Games recompile shaders next launch (first minutes may stutter). Best after a driver update.", admin: false, opt_in: true, min_age_h: 0, paths: &["%LOCALAPPDATA%\\D3DSCache", "%LOCALAPPDATA%\\AMD\\DxCache", "%LOCALAPPDATA%\\AMD\\DxcCache", "%LOCALAPPDATA%\\AMD\\GLCache", "%LOCALAPPDATA%\\AMD\\VkCache", "%LOCALAPPDATA%\\NVIDIA\\DXCache", "%LOCALAPPDATA%\\NVIDIA\\GLCache", "%LOCALAPPDATA%\\Intel\\ShaderCache"] },
    Cat { id: "browser", name: "Browser caches", note: "Chrome, Edge, Brave, Firefox caches (not passwords, cookies or history). Close browsers first; open ones are skipped.", admin: false, opt_in: true, min_age_h: 0, paths: &["%LOCALAPPDATA%\\Google\\Chrome\\User Data\\Default\\Cache", "%LOCALAPPDATA%\\Google\\Chrome\\User Data\\Default\\Code Cache", "%LOCALAPPDATA%\\Microsoft\\Edge\\User Data\\Default\\Cache", "%LOCALAPPDATA%\\Microsoft\\Edge\\User Data\\Default\\Code Cache", "%LOCALAPPDATA%\\BraveSoftware\\Brave-Browser\\User Data\\Default\\Cache", "%LOCALAPPDATA%\\Mozilla\\Firefox\\Profiles\\*"] },
    Cat { id: "bin", name: "Recycle Bin", note: "Permanently deletes what is in the Recycle Bin.", admin: false, opt_in: true, min_age_h: 0, paths: &[] },
];

pub fn cat(id: &str) -> Option<&'static Cat> { CATS.iter().find(|c| c.id == id) }

/// Expands %VAR% using `env`. Returns None when a variable is missing (never guess a root!).
pub fn expand(t: &str, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let r = &rest[i + 1..];
        let j = r.find('%')?;
        let v = env(&r[..j])?;
        if v.trim().len() < 3 { return None; }
        out.push_str(v.trim_end_matches('\\'));
        rest = &r[j + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// Root resolution keeps optional missing paths quiet but reports variables or directories that
/// could not be inspected. Wildcard expansion uses the same path rules as the original walker.
#[derive(Clone, Debug, Default)]
pub struct RootReport {
    pub roots: Vec<PathBuf>,
    pub unavailable_roots: u64,
    pub read_errors: u64,
}
pub fn roots_report(c: &Cat, env: &dyn Fn(&str) -> Option<String>) -> RootReport {
    let mut report = RootReport::default();
    for template in c.paths {
        let Some(path) = expand(template, env) else {
            report.unavailable_roots += 1;
            continue;
        };
        if let Some(prefix_path) = path.strip_suffix('*') {
            let pp = Path::new(prefix_path);
            let (dir, prefix) = match (pp.parent(), pp.file_name()) {
                (Some(d), Some(f)) => (d.to_path_buf(), f.to_string_lossy().to_lowercase()),
                (Some(d), None) => (d.to_path_buf(), String::new()),
                _ => { report.read_errors += 1; continue; }
            };
            // "...\\Profiles\\*" means every profile's cache2 folder; "...\\thumbcache_*" means matching files.
            let profiles = prefix.is_empty() || prefix_path.ends_with('\\') || prefix_path.ends_with('/');
            let dir = if profiles { pp.to_path_buf() } else { dir };
            match fs::read_dir(&dir) {
                Ok(entries) => for entry in entries {
                    let entry = match entry { Ok(entry) => entry, Err(_) => { report.read_errors += 1; continue; } };
                    let name = entry.file_name().to_string_lossy().to_lowercase();
                    if profiles {
                        match fs::symlink_metadata(entry.path()) {
                            Ok(md) if md.is_dir() => {
                                let cache = entry.path().join("cache2");
                                match fs::symlink_metadata(&cache) {
                                    Ok(cache_md) if cache_md.is_dir() => report.roots.push(cache),
                                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
                                    Err(_) => report.read_errors += 1,
                                    _ => {}
                                }
                            }
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
                            Err(_) => report.read_errors += 1,
                            _ => {}
                        }
                    } else if name.starts_with(&prefix) {
                        report.roots.push(entry.path());
                    }
                },
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
                Err(_) => { report.unavailable_roots += 1; report.read_errors += 1; }
            }
        } else {
            match fs::symlink_metadata(&path) {
                Ok(_) => report.roots.push(PathBuf::from(path)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
                Err(_) => { report.unavailable_roots += 1; report.read_errors += 1; }
            }
        }
    }
    report
}
pub fn roots(c: &Cat, env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    roots_report(c, env).roots
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub files: u64,
    pub bytes: u64,
    pub failed: u64,
    pub failed_bytes: u64,
    pub unavailable_roots: u64,
    pub read_errors: u64,
    pub truncated: bool,
}

fn old_enough(md: &fs::Metadata, min_age_h: u64, now: SystemTime) -> bool {
    if min_age_h == 0 { return true; }
    let t = md.modified().ok().into_iter().chain(md.created().ok()).max();
    match t { Some(t) => now.duration_since(t).map(|d| d >= Duration::from_secs(min_age_h * 3600)).unwrap_or(false), None => false }
}
fn is_link(md: &fs::Metadata) -> bool {
    if md.file_type().is_symlink() { return true; }
    #[cfg(windows)]
    { use std::os::windows::fs::MetadataExt; if md.file_attributes() & 0x400 != 0 { return true; } }
    false
}

/// Walks (and optionally deletes) eligible files under `root`, at most `max_files` entries.
/// Directories left empty are removed (never the root itself). Links/junctions are not followed.
pub fn walk(root: &Path, min_age_h: u64, delete: bool, max_files: u64, now: SystemTime) -> Tally {
    let mut t = Tally::default();
    let rmd = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound { t.unavailable_roots += 1; t.read_errors += 1; }
            return t;
        }
    };
    if is_link(&rmd) { return t; }
    if rmd.is_file() {
        if old_enough(&rmd, min_age_h, now) { t.files = 1; t.bytes = rmd.len(); if delete && fs::remove_file(root).is_err() { t.failed = 1; t.failed_bytes = rmd.len(); } }
        return t;
    }
    let mut stack = vec![root.to_path_buf()];
    let mut dirs: Vec<PathBuf> = vec![];
    let mut seen = 0u64;
    while let Some(d) = stack.pop() {
        let rd = match fs::read_dir(&d) {
            Ok(entries) => entries,
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound { t.unavailable_roots += 1; t.read_errors += 1; }
                continue;
            }
        };
        for entry in rd {
            let e = match entry { Ok(entry) => entry, Err(_) => { t.read_errors += 1; continue; } };
            seen += 1;
            if seen > max_files { t.truncated = true; return t; }
            let md = match fs::symlink_metadata(e.path()) { Ok(metadata) => metadata, Err(_) => { t.read_errors += 1; continue; } };
            if is_link(&md) { continue; }
            if md.is_dir() { stack.push(e.path()); dirs.push(e.path()); continue; }
            if !old_enough(&md, min_age_h, now) { continue; }
            t.files += 1;
            t.bytes += md.len();
            if delete && fs::remove_file(e.path()).is_err() { t.failed += 1; t.failed_bytes += md.len(); }
        }
    }
    if delete { dirs.sort_by_key(|p| std::cmp::Reverse(p.components().count())); for d in dirs { let _ = fs::remove_dir(&d); } }
    t
}

pub fn fmt_bytes(b: u64) -> String {
    if b >= 1 << 30 { format!("{:.2} GB", b as f64 / 1073741824.0) } else if b >= 1 << 20 { format!("{:.0} MB", b as f64 / 1048576.0) } else if b >= 1024 { format!("{:.0} KB", b as f64 / 1024.0) } else { format!("{} B", b) }
}

#[cfg(test)]
mod t {
    use super::*;
    use std::io::Write;
    fn tmp(name: &str) -> PathBuf { let p = std::env::temp_dir().join(format!("boostopia-test-{}-{}", name, std::process::id())); let _ = fs::remove_dir_all(&p); fs::create_dir_all(&p).unwrap(); p }
    fn file(p: &Path, n: usize) { let mut f = fs::File::create(p).unwrap(); f.write_all(&vec![7u8; n]).unwrap(); }

    #[test]
    fn expand_vars() {
        let env = |k: &str| match k { "TEMP" => Some("C:\\Users\\a\\AppData\\Local\\Temp\\".to_string()), "EMPTY" => Some("".into()), _ => None };
        assert_eq!(expand("%TEMP%\\x", &env).as_deref(), Some("C:\\Users\\a\\AppData\\Local\\Temp\\x"));
        assert_eq!(expand("%NOPE%\\x", &env), None);
        assert_eq!(expand("%EMPTY%\\Windows", &env), None); // never turn into "\\Windows"
        assert_eq!(expand("plain", &env).as_deref(), Some("plain"));
    }
    #[test]
    fn preview_then_delete() {
        let r = tmp("walk");
        fs::create_dir_all(r.join("a/b")).unwrap();
        file(&r.join("one.tmp"), 1000);
        file(&r.join("a/two.tmp"), 2000);
        file(&r.join("a/b/three.tmp"), 3000);
        let now = SystemTime::now();
        let prev = walk(&r, 0, false, 10_000, now);
        assert_eq!(prev, Tally { files: 3, bytes: 6000, failed: 0, failed_bytes: 0, unavailable_roots: 0, read_errors: 0, truncated: false });
        assert!(r.join("a/b/three.tmp").exists()); // preview deletes nothing
        // min age: files are brand new, so a 24 h filter keeps them all
        assert_eq!(walk(&r, 24, true, 10_000, now).files, 0);
        assert!(r.join("one.tmp").exists());
        // pretend it is 2 days later
        let later = now + Duration::from_secs(48 * 3600);
        let del = walk(&r, 24, true, 10_000, later);
        assert_eq!(del.files, 3);
        assert_eq!(del.failed, 0);
        assert!(r.exists(), "root must survive");
        assert!(!r.join("a").exists(), "empty dirs removed");
        let _ = fs::remove_dir_all(&r);
    }
    #[test]
    fn bounded_walk_marks_truncation() {
        let r = tmp("bounded");
        file(&r.join("one.tmp"), 10);
        file(&r.join("two.tmp"), 20);
        let tally = walk(&r, 0, false, 1, SystemTime::now());
        assert!(tally.truncated);
        assert_eq!(tally.files, 1);
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn absent_root_is_not_reported_as_an_access_failure() {
        let missing = std::env::temp_dir().join(format!("boostopia-missing-{}", std::process::id()));
        let tally = walk(&missing, 0, false, 10, SystemTime::now());
        assert_eq!(tally.unavailable_roots, 0);
        assert_eq!(tally.read_errors, 0);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_not_followed() {
        let r = tmp("link");
        let outside = tmp("outside");
        file(&outside.join("precious.txt"), 10);
        std::os::unix::fs::symlink(&outside, r.join("lnk")).unwrap();
        let t = walk(&r, 0, true, 1000, SystemTime::now());
        assert_eq!(t.files, 0);
        assert!(outside.join("precious.txt").exists());
        let _ = fs::remove_dir_all(&r);
        let _ = fs::remove_dir_all(&outside);
    }
    #[test]
    fn glob_roots_and_profiles() {
        let r = tmp("glob");
        let ex = r.join("Explorer");
        fs::create_dir_all(&ex).unwrap();
        file(&ex.join("thumbcache_256.db"), 50);
        file(&ex.join("thumbcache_idx.db"), 50);
        file(&ex.join("keep.db"), 50);
        let prof = r.join("Profiles");
        fs::create_dir_all(prof.join("abc.default/cache2")).unwrap();
        fs::create_dir_all(prof.join("nocache.default")).unwrap();
        let base = r.to_string_lossy().to_string();
        let env = move |k: &str| if k == "BASE" { Some(base.clone()) } else { None };
        let c = Cat { id: "x", name: "", note: "", admin: false, opt_in: false, min_age_h: 0, paths: &["%BASE%\\Explorer\\thumbcache_*"] };
        let c2 = Cat { paths: &["%BASE%\\Profiles\\*"], ..c };
        #[cfg(unix)]
        {
            // on the Linux test host, backslashes are not separators; translate for the check
            let envu = |k: &str| env(k);
            let cu = Cat { paths: &["%BASE%/Explorer/thumbcache_*"], ..c };
            assert_eq!(roots(&cu, &envu).len(), 2);
            let cu2 = Cat { paths: &["%BASE%/Profiles/*"], ..c2 };
            let r2 = roots(&cu2, &envu);
            assert_eq!(r2.len(), 1);
            assert!(r2[0].ends_with("cache2"));
        }
        #[cfg(windows)]
        { assert_eq!(roots(&c, &env).len(), 2); assert_eq!(roots(&c2, &env).len(), 1); }
        let _ = fs::remove_dir_all(&r);
    }
    #[test]
    fn bounded() {
        let r = tmp("bound");
        for i in 0..50 { file(&r.join(format!("f{}", i)), 1); }
        assert!(walk(&r, 0, false, 10, SystemTime::now()).files <= 10);
        let _ = fs::remove_dir_all(&r);
    }
    #[test]
    fn catalogue_sane() {
        for c in CATS { assert!(c.paths.iter().all(|p| p.starts_with('%')), "{} must be rooted in a known folder", c.id); }
        assert!(cat("bin").unwrap().opt_in && cat("shader").unwrap().opt_in && cat("browser").unwrap().opt_in);
        assert_eq!(fmt_bytes(1536), "2 KB");
        assert_eq!(fmt_bytes(3 * 1073741824), "3.00 GB");
    }
}
