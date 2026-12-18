//! Per-game profiles keyed by normalized full executable path (or a legacy bare name).
//! Stored as an escaped, versioned TSV - names/paths with commas, tabs or '=' are safe.
use super::kv::{join, split};

pub const HEADER: &str = "BOOSTOPIA-GAMES\t1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    /// lower-case full path ("c:\\games\\pz\\projectzomboid64.exe") or legacy bare "x.exe"
    pub path: String,
    pub name: String,
    /// "manual", "steam:<appid>", "epic:<id>", "gog:<id>", "running", "legacy"
    pub source: String,
    pub auto: bool,
    pub above_normal: bool,
    pub high_perf: bool,
    pub lower_bg: bool,
    pub dumps: bool,
}
impl Game {
    pub fn new(path: &str, name: &str, source: &str) -> Game {
        Game { path: normalize(path), name: name.to_string(), source: source.to_string(), auto: true, above_normal: false, high_perf: false, lower_bg: false, dumps: false }
    }
    pub fn exe(&self) -> &str { self.path.rsplit('\\').next().unwrap_or(&self.path) }
    pub fn name_only(&self) -> bool { !self.path.contains('\\') }
    /// Exact full-path match; legacy name-only entries match by basename.
    pub fn matches(&self, proc_path: Option<&str>, proc_name: &str) -> bool {
        if self.name_only() { return self.path.eq_ignore_ascii_case(proc_name); }
        match proc_path { Some(p) => normalize(p) == self.path, None => false }
    }
    pub fn display(&self) -> String { if self.name.is_empty() { self.exe().trim_end_matches(".exe").to_string() } else { self.name.clone() } }
}

/// Lower-case, backslashes, no "\\?\" prefix, no "\.\" segments, no trailing spaces.
pub fn normalize(p: &str) -> String {
    let mut s = p.trim().trim_matches('"').replace('/', "\\").to_lowercase();
    if let Some(r) = s.strip_prefix("\\\\?\\") { s = r.to_string(); }
    while s.contains("\\.\\") { s = s.replace("\\.\\", "\\"); }
    while s.contains("\\\\") && !s.starts_with("\\\\") { s = s.replacen("\\\\", "\\", 1); }
    s
}

pub fn parse(t: &str) -> Vec<Game> {
    let mut v: Vec<Game> = vec![];
    let mut lines = t.lines();
    if lines.next() != Some(HEADER) { return v; }
    for l in lines {
        let f = split(l);
        if f.len() < 8 || f[0].is_empty() { continue; }
        let b = |i: usize| f.get(i).map(|x| x == "1").unwrap_or(false);
        let g = Game { path: normalize(&f[0]), name: f[1].clone(), source: f[2].clone(), auto: b(3), above_normal: b(4), high_perf: b(5), lower_bg: b(6), dumps: b(7) };
        if !v.iter().any(|x| x.path == g.path) { v.push(g); }
    }
    v
}
pub fn text(v: &[Game]) -> String {
    let b = |x: bool| if x { "1".to_string() } else { "0".to_string() };
    let mut s = String::from(HEADER);
    s.push('\n');
    for g in v {
        s.push_str(&join(&[g.path.clone(), g.name.clone(), g.source.clone(), b(g.auto), b(g.above_normal), b(g.high_perf), b(g.lower_bg), b(g.dumps)]));
        s.push('\n');
    }
    s
}
/// v0.3-v0.5 stored `custom=` as a comma-separated list of names/paths.
pub fn migrate_legacy(custom: &str) -> Vec<Game> {
    let mut v: Vec<Game> = vec![];
    for e in custom.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let g = Game::new(e, "", "legacy");
        if !v.iter().any(|x| x.path == g.path) { v.push(g); }
    }
    v
}
pub fn add(v: &mut Vec<Game>, g: Game) -> bool {
    if v.iter().any(|x| x.path == g.path) { return false; }
    // a full path replaces an older name-only entry for the same exe
    let exe = g.exe().to_string();
    if !g.name_only() { v.retain(|x| !(x.name_only() && x.path == exe)); }
    v.push(g);
    true
}
/// Allowed exe names for registry keys (WER LocalDumps): no path separators or odd chars.
pub fn safe_exe_name(n: &str) -> bool {
    let l = n.to_ascii_lowercase();
    l.ends_with(".exe") && l.len() <= 128 && l.chars().all(|c| c.is_ascii_alphanumeric() || " ._-+()".contains(c)) && !l.starts_with('.')
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn roundtrip_with_hostile_names() {
        let mut v = vec![];
        add(&mut v, Game::new("C:\\Games\\My, Game\t=\\Game.exe", "My, Game = 2", "manual"));
        add(&mut v, Game::new("D:/SteamLibrary/steamapps/common/ProjectZomboid/ProjectZomboid64.exe", "Project Zomboid", "steam:108600"));
        v[1].dumps = true; v[1].above_normal = true;
        let p = parse(&text(&v));
        assert_eq!(p, v);
        assert_eq!(p[1].path, "d:\\steamlibrary\\steamapps\\common\\projectzomboid\\projectzomboid64.exe");
    }
    #[test]
    fn same_basename_different_folders() {
        let a = Game::new("C:\\A\\game.exe", "", "manual");
        let b = Game::new("D:\\B\\game.exe", "", "manual");
        assert!(a.matches(Some("C:\\A\\GAME.EXE"), "game.exe"));
        assert!(!a.matches(Some("D:\\B\\game.exe"), "game.exe"));
        assert!(b.matches(Some("\\\\?\\D:\\B\\game.exe"), "game.exe"));
        assert!(!a.matches(None, "game.exe")); // cannot read path -> no match (no guessing)
        let legacy = Game::new("game.exe", "", "legacy");
        assert!(legacy.matches(None, "game.exe"));
    }
    #[test]
    fn migrate_and_upgrade() {
        let mut v = migrate_legacy("projectzomboid64.exe, c:\\games\\x.exe,, projectzomboid64.exe");
        assert_eq!(v.len(), 2);
        assert!(v[0].name_only());
        assert!(add(&mut v, Game::new("D:\\S\\ProjectZomboid64.exe", "PZ", "steam:108600")));
        assert_eq!(v.len(), 2); // name-only replaced by full path
        assert!(!add(&mut v, Game::new("d:\\s\\projectzomboid64.exe", "", "manual")));
        assert!(parse("garbage").is_empty());
    }
    #[test]
    fn exe_names() {
        assert!(safe_exe_name("ProjectZomboid64.exe"));
        assert!(safe_exe_name("Game (x64).exe"));
        assert!(!safe_exe_name("..\\evil.exe"));
        assert!(!safe_exe_name("a\\b.exe"));
        assert!(!safe_exe_name("game.dll"));
    }
    #[test]
    fn normalize_paths() {
        assert_eq!(normalize("\"C:\\Games\\.\\X.exe\" "), "c:\\games\\x.exe");
        assert_eq!(normalize("C:\\\\Games\\\\X.exe"), "c:\\games\\x.exe");
    }
}
