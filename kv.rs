//! Escaped tab-separated records and a tiny key=value settings store.
//! Escaping makes commas, tabs, newlines, '=' and backslashes in names/paths safe (v0.5 used raw comma lists).

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '\t' => o.push_str("\\t"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '=' => o.push_str("\\e"),
            _ => o.push(c),
        }
    }
    o
}

pub fn unesc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' { o.push(c); continue; }
        match it.next() {
            Some('\\') => o.push('\\'),
            Some('t') => o.push('\t'),
            Some('n') => o.push('\n'),
            Some('r') => o.push('\r'),
            Some('e') => o.push('='),
            Some(x) => { o.push('\\'); o.push(x); }
            None => o.push('\\'),
        }
    }
    o
}

pub fn join(fields: &[String]) -> String { fields.iter().map(|f| esc(f)).collect::<Vec<_>>().join("\t") }
pub fn split(line: &str) -> Vec<String> { line.split('\t').map(unesc).collect() }

pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{:02x}", x)).collect() }
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 { return None; }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

pub const KV_HEADER: &str = "#boostopia-kv 2";
/// key=value store; keys and values escaped.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Kv { pub items: Vec<(String, String)> }
impl Kv {
    /// Files written by v1.0 start with the header and are escaped; older v0.x files are raw
    /// `key=value` lines (so `c:\new\x.exe` must NOT be unescaped into a newline).
    pub fn parse(t: &str) -> Kv {
        let escaped = t.lines().next() == Some(KV_HEADER);
        let mut items: Vec<(String, String)> = vec![];
        for l in t.lines() {
            if l.starts_with('#') || l.trim().is_empty() { continue; }
            let pair = if escaped { l.split_once('=').map(|(a, b)| (unesc(a), unesc(b))) } else { l.rsplit_once('=').map(|(a, b)| (a.to_string(), b.to_string())) };
            if let Some((k, v)) = pair {
                items.retain(|x| x.0 != k);
                items.push((k, v));
            }
        }
        Kv { items }
    }
    pub fn text(&self) -> String { format!("{}\n{}", KV_HEADER, self.items.iter().map(|(k, v)| format!("{}={}\n", esc(k), esc(v))).collect::<String>()) }
    pub fn get(&self, k: &str) -> Option<&str> { self.items.iter().find(|x| x.0 == k).map(|x| x.1.as_str()) }
    pub fn set(&mut self, k: &str, v: &str) {
        if let Some(x) = self.items.iter_mut().find(|x| x.0 == k) { x.1 = v.to_string(); } else { self.items.push((k.to_string(), v.to_string())); }
    }
    pub fn del(&mut self, k: &str) { self.items.retain(|x| x.0 != k); }
    pub fn bool_or(&self, k: &str, d: bool) -> bool { self.get(k).map(|v| v == "1").unwrap_or(d) }
    pub fn u32_or(&self, k: &str, d: u32) -> u32 { self.get(k).and_then(|v| v.parse().ok()).unwrap_or(d) }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn roundtrip_escape() {
        for s in ["", "a,b", "C:\\Games\\My, Game\\x.exe", "tab\there", "nl\nx", "k=v", "\\t literal", "ünïcödé 游戏"] {
            assert_eq!(unesc(&esc(s)), s);
            assert!(!esc(s).contains('\t') && !esc(s).contains('\n') && !esc(s).contains('='));
        }
        let f = vec!["a\tb".to_string(), "c=d".into(), "".into()];
        assert_eq!(split(&join(&f)), f);
    }
    #[test]
    fn hex_rt() {
        let b = vec![0u8, 1, 255, 16];
        assert_eq!(unhex(&hex(&b)).unwrap(), b);
        assert!(unhex("abc").is_none());
        assert!(unhex("zz").is_none());
    }
    #[test]
    fn kv_store() {
        let mut k = Kv::default();
        k.set("custom", "C:\\a,b\\game.exe");
        k.set("x", "1");
        k.set("x", "2");
        let t = k.text();
        let p = Kv::parse(&t);
        assert_eq!(p.get("custom"), Some("C:\\a,b\\game.exe"));
        assert_eq!(p.get("x"), Some("2"));
        assert_eq!(p.u32_or("x", 9), 2);
        assert!(p.bool_or("missing", true));
        // legacy v0.5 settings.ini lines (unescaped) still load
        let legacy = Kv::parse("auto=1\ncustom=projectzomboid64.exe, c:\\new games\\x.exe\n");
        assert_eq!(legacy.get("custom"), Some("projectzomboid64.exe, c:\\new games\\x.exe"));
    }
}
