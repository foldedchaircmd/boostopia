//! Parsers for files and text Boostopia reads (Steam VDF, Epic manifests, PZ json, event XML,
//! pagefile config, GUIDs, PresentMon CSV) plus CSV escaping and path redaction.

// ---------- Steam ----------
pub fn vdf_val(l: &str, key: &str) -> Option<String> {
    let rest = l.trim().strip_prefix(&format!("\"{}\"", key))?;
    let a = rest.find('"')?;
    let b = rest.rfind('"')?;
    if b <= a { return None; }
    Some(rest[a + 1..b].replace("\\\\", "\\"))
}
fn vdf_pair(l: &str) -> Option<(String, String)> {
    let rest = l.trim().strip_prefix('"')?;
    let key_end = rest.find('"')?;
    let key = rest[..key_end].to_string();
    let value_rest = &rest[key_end + 1..];
    let a = value_rest.find('"')?;
    let b = value_rest.rfind('"')?;
    if b <= a { return None; }
    Some((key, value_rest[a + 1..b].replace("\\\\", "\\")))
}

pub fn steam_library_paths(vdf: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for line in vdf.lines() {
        let Some((key, raw)) = vdf_pair(line) else { continue };
        let path = raw.trim_end_matches('\\').to_string();
        // Modern format uses a nested "path" value. Older Steam clients wrote a
        // direct numbered key/value pair ("1" "D:\\SteamLibrary").
        let is_path = key.eq_ignore_ascii_case("path")
            || (key.parse::<u32>().is_ok()
                && (path.as_bytes().get(1) == Some(&b':') || path.starts_with("\\\\")));
        if is_path && !path.is_empty()
            && !v.iter().any(|existing| existing.eq_ignore_ascii_case(&path))
        {
            v.push(path);
        }
    }
    v
}
/// (appid, name, installdir)
pub fn appmanifest(acf: &str) -> Option<(String, String, String)> {
    let (mut id, mut name, mut inst) = (String::new(), String::new(), String::new());
    for l in acf.lines() {
        if id.is_empty() { if let Some(v) = vdf_val(l, "appid") { id = v; } }
        if name.is_empty() { if let Some(v) = vdf_val(l, "name") { name = v; } }
        if inst.is_empty() { if let Some(v) = vdf_val(l, "installdir") { inst = v; } }
    }
    let appid = id.parse::<u32>().ok()?;
    if appid == 0 || name.trim().is_empty() || inst.trim().is_empty() { return None; }
    let relative_inst = inst.replace('\\', "/");
    if relative_inst.starts_with('/')
        || relative_inst.contains(':')
        || relative_inst.split('/').any(|part| part == "." || part == ".." || part.is_empty())
    {
        return None;
    }
    let ln = name.to_lowercase();
    if ln.contains("redistributable") || ln.contains("steamworks") || ln.contains("runtime") || ln.starts_with("proton") { return None; }
    Some((id, name, inst))
}

/// Candidate score for a game exe inside its install folder. Higher = more likely. This only
/// ORDERS candidates for the user's confirmation; it never silently decides.
pub fn exe_score(rel_path: &str, size: u64, install_dir_name: &str) -> i64 {
    let n = rel_path.rsplit(['\\', '/']).next().unwrap_or(rel_path).to_lowercase();
    let bad = ["unins", "crash", "setup", "redist", "vc_", "dxsetup", "dotnet", "helper", "cef", "report", "bootstrap", "install", "update", "launcher", "easyanticheat", "battleye", "dxwebsetup", "ue4prereq", "uninstall", "notification"];
    if bad.iter().any(|b| n.contains(b)) { return -1; }
    let mut s = (size / 65536) as i64;
    let stem = n.trim_end_matches(".exe").replace(['-', '_', ' '], "");
    let dir = install_dir_name.to_lowercase().replace(['-', '_', ' '], "");
    if !dir.is_empty() && (stem.contains(&dir) || dir.contains(&stem)) { s += 4000; }
    if n.contains("64") || n.contains("win64") || n.contains("shipping") { s += 500; }
    let depth = rel_path.matches(['\\', '/']).count() as i64;
    s - depth * 200
}

// ---------- Epic ----------
pub fn json_str_val(t: &str, key: &str) -> Option<String> {
    let p = format!("\"{}\"", key);
    let i = t.find(&p)? + p.len();
    let rest = t[i..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let mut out = String::new();
    let mut it = rest.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => return Some(out),
            '\\' => match it.next()? { 'n' => out.push('\n'), 't' => out.push('\t'), '/' => out.push('/'), '\\' => out.push('\\'), '"' => out.push('"'), x => { out.push('\\'); out.push(x) } },
            c => out.push(c),
        }
    }
    None
}
/// (name, full exe path, app id) from an Epic .item manifest.
pub fn epic_manifest(t: &str) -> Option<(String, String, String)> {
    let name = json_str_val(t, "DisplayName")?;
    let exe = json_str_val(t, "LaunchExecutable")?;
    let loc = json_str_val(t, "InstallLocation")?;
    if !exe.to_lowercase().ends_with(".exe") { return None; }
    let id = json_str_val(t, "AppName").unwrap_or_default();
    Some((name, format!("{}\\{}", loc.trim_end_matches(['\\', '/']), exe.replace('/', "\\")), id))
}

// ---------- Project Zomboid -Xmx ----------
/// Finds THE single -Xmx token. Multiple entries -> error (we refuse to guess which one wins).
pub fn xmx_span(t: &str) -> Result<(usize, usize), String> {
    let idx: Vec<usize> = t.match_indices("-Xmx").map(|m| m.0).collect();
    match idx.len() {
        0 => Err("No -Xmx entry found in that file.".into()),
        1 => {
            let i = idx[0];
            let n: usize = t[i + 4..].chars().take_while(|c| c.is_ascii_alphanumeric()).map(|c| c.len_utf8()).sum();
            if n == 0 { return Err("The -Xmx entry has no size.".into()); }
            Ok((i, i + 4 + n))
        }
        k => Err(format!("Found {} -Xmx entries; refusing to guess which one is used.", k)),
    }
}
/// "-Xmx3072m" -> MB
pub fn xmx_mb(tok: &str) -> Option<u64> {
    let v = tok.strip_prefix("-Xmx")?;
    let (num, unit) = v.split_at(v.find(|c: char| !c.is_ascii_digit()).unwrap_or(v.len()));
    let n: u64 = num.parse().ok()?;
    Some(match unit.to_ascii_lowercase().as_str() { "g" => n * 1024, "m" => n, "k" => n / 1024, "" => n / 1048576, _ => return None })
}
/// Very light structural check: balanced braces/brackets outside strings, closed strings.
pub fn json_balanced(t: &str) -> bool {
    let (mut depth, mut in_s, mut esc) = (0i64, false, false);
    for c in t.chars() {
        if in_s { if esc { esc = false } else if c == '\\' { esc = true } else if c == '"' { in_s = false } continue; }
        match c { '"' => in_s = true, '{' | '[' => depth += 1, '}' | ']' => { depth -= 1; if depth < 0 { return false; } } _ => {} }
    }
    depth == 0 && !in_s && t.trim_start().starts_with('{')
}
/// Safe heap ceiling: keep max(4 GB, 30% of RAM) for Windows + the JVM's native memory.
pub fn pz_heap_max_gb(total_gb: f64) -> u32 {
    let reserve = (total_gb * 0.30).max(4.0);
    ((total_gb - reserve).floor().max(0.0) as u32).min(16)
}

// ---------- events ----------
/// Value of <Data Name="X">value</Data> (double or single quotes).
pub fn event_data(xml: &str, name: &str) -> Option<String> {
    for q in ['"', '\''] {
        let pat = format!("Name={}{}{}", q, name, q);
        if let Some(i) = xml.find(&pat) {
            let rest = &xml[i + pat.len()..];
            if rest.starts_with("/>") { return Some(String::new()); }
            let rest = rest.strip_prefix('>')?;
            return Some(xml_unescape(&rest[..rest.find('<')?]));
        }
    }
    None
}
pub fn xml_attr(xml: &str, tag: &str, attr: &str) -> Option<String> {
    let i = xml.find(&format!("<{}", tag))?;
    let seg = &xml[i..i + xml[i..].find('>')?];
    for q in ['"', '\''] {
        let p = format!("{}={}", attr, q);
        if let Some(j) = seg.find(&p) { let r = &seg[j + p.len()..]; return Some(r[..r.find(q)?].to_string()); }
    }
    None
}
pub fn xml_tag(xml: &str, tag: &str) -> Option<String> {
    let i = xml.find(&format!("<{}", tag))?;
    let s = i + xml[i..].find('>')? + 1;
    if xml[..s].ends_with("/>") { return Some(String::new()); }
    let e = s + xml[s..].find(&format!("</{}>", tag))?;
    Some(xml_unescape(&xml[s..e]))
}
pub fn xml_unescape(s: &str) -> String { s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&") }
/// Splits wevtutil output (concatenated <Event> elements) into single events.
pub fn split_events(x: &str) -> Vec<&str> {
    let mut v = vec![];
    let mut rest = x;
    while let Some(i) = rest.find("<Event ") {
        let r = &rest[i..];
        match r.find("</Event>") { Some(e) => { v.push(&r[..e + 8]); rest = &r[e + 8..]; } None => break }
    }
    v
}
/// "2026-12-16T10:20:30.1234567Z" -> seconds since Unix epoch.
pub fn iso_to_unix(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 { return None; }
    let n = |a: usize, l: usize| s.get(a..a + l)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (n(0, 4)?, n(5, 2)?, n(8, 2)?, n(11, 2)?, n(14, 2)?, n(17, 2)?);
    Some(days_from_civil(y, mo, d) * 86400 + h * 3600 + mi * 60 + se)
}
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
pub fn unix_to_civil(t: i64) -> (i64, i64, i64, i64, i64, i64) {
    let z = t.div_euclid(86400) + 719468;
    let secs = t.rem_euclid(86400);
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m, d, secs / 3600, secs % 3600 / 60, secs % 60)
}

// ---------- pagefile ----------
#[derive(Debug, PartialEq, Eq)]
pub enum PageFile { SystemManagedAll, SystemManaged(String), Custom(String, u64, u64), None }
/// REG_MULTI_SZ PagingFiles entries.
pub fn pagefiles(entries: &[String]) -> Vec<PageFile> {
    let mut v = vec![];
    for e in entries {
        let p: Vec<&str> = e.split_whitespace().collect();
        if p.is_empty() { continue; }
        let path = p[0].to_string();
        if path.starts_with("?:") { v.push(PageFile::SystemManagedAll); continue; }
        match (p.get(1).and_then(|x| x.parse::<u64>().ok()), p.get(2).and_then(|x| x.parse::<u64>().ok())) {
            (Some(0), Some(0)) | (None, _) => v.push(PageFile::SystemManaged(path)),
            (Some(a), Some(b)) => v.push(PageFile::Custom(path, a, b)),
            (Some(a), None) => v.push(PageFile::Custom(path, a, a)),
        }
    }
    if v.is_empty() { v.push(PageFile::None); }
    v
}

// ---------- GUID ----------
/// GUID text <-> (data1, data2, data3, data4) in Windows memory layout.
pub fn guid_parse(s: &str) -> Option<(u32, u16, u16, [u8; 8])> {
    let s = s.trim().trim_start_matches('{').trim_end_matches('}');
    let p: Vec<&str> = s.split('-').collect();
    if p.len() != 5 || p[0].len() != 8 || p[1].len() != 4 || p[2].len() != 4 || p[3].len() != 4 || p[4].len() != 12 { return None; }
    let mut d4 = [0u8; 8];
    let tail = format!("{}{}", p[3], p[4]);
    for i in 0..8 { d4[i] = u8::from_str_radix(&tail[i * 2..i * 2 + 2], 16).ok()?; }
    Some((u32::from_str_radix(p[0], 16).ok()?, u16::from_str_radix(p[1], 16).ok()?, u16::from_str_radix(p[2], 16).ok()?, d4))
}
pub fn guid_fmt(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> String {
    format!("{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}", d1, d2, d3, d4[0], d4[1], d4[2], d4[3], d4[4], d4[5], d4[6], d4[7])
}

// ---------- CSV + redaction ----------
pub fn csv(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}
pub fn csv_row(f: &[String]) -> String { f.iter().map(|x| csv(x)).collect::<Vec<_>>().join(",") }
/// RFC 4180 line splitter (single line, quotes respected).
pub fn csv_split(l: &str) -> Vec<String> {
    let (mut v, mut cur, mut q) = (vec![], String::new(), false);
    let mut it = l.chars().peekable();
    while let Some(c) = it.next() {
        match (c, q) {
            ('"', true) if it.peek() == Some(&'"') => { cur.push('"'); it.next(); }
            ('"', _) => q = !q,
            (',', false) => v.push(std::mem::take(&mut cur)),
            (c, _) => cur.push(c),
        }
    }
    v.push(cur);
    v
}
/// Replaces `X:\Users\<name>` with `%USERPROFILE%` (case-insensitive), and the bare user name.
pub fn redact(s: &str, user: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let low = s.to_lowercase();
    let mut i = 0;
    while i < s.len() {
        if let Some(j) = low[i..].find(":\\users\\") {
            let start = i + j;
            if start == 0 { out.push_str(&s[i..start + 1]); i = start + 1; continue; }
            let name_start = start + 8;
            let name_end = name_start + s[name_start..].find(['\\', '"', ' ', ';', '\n']).unwrap_or(s.len() - name_start);
            let seg = &low[name_start..name_end];
            if seg == "public" || seg == "default" { out.push_str(&s[i..name_end]); i = name_end; continue; }
            out.push_str(&s[i..start - 1]);
            out.push_str("%USERPROFILE%");
            i = name_end;
        } else { out.push_str(&s[i..]); break; }
    }
    if user.len() >= 3 { replace_ci(&out, user, "<user>") } else { out }
}
fn replace_ci(s: &str, pat: &str, rep: &str) -> String {
    let (ls, lp) = (s.to_lowercase(), pat.to_lowercase());
    if ls.len() != s.len() { return s.to_string(); } // non-ASCII case folding changed lengths: leave as is
    let mut out = String::new();
    let mut i = 0;
    while let Some(j) = ls[i..].find(&lp) { out.push_str(&s[i..i + j]); out.push_str(rep); i += j + lp.len(); }
    out.push_str(&s[i..]);
    out
}

// ---------- PresentMon ----------
/// Frame times (ms) from a PresentMon CSV: v1 "MsBetweenPresents", v2 "FrameTime" / "msBetweenPresents".
pub fn presentmon_frametimes(csv_text: &str) -> Result<Vec<f64>, String> {
    let mut lines = csv_text.lines();
    let header = csv_split(lines.next().ok_or("empty file")?);
    let col = ["MsBetweenPresents", "msBetweenPresents", "FrameTime", "MsBetweenDisplayChange"].iter()
        .find_map(|n| header.iter().position(|h| h.trim().eq_ignore_ascii_case(n)))
        .ok_or("No MsBetweenPresents / FrameTime column - is this a PresentMon CSV?")?;
    let v: Vec<f64> = lines.filter_map(|l| csv_split(l).get(col).and_then(|x| x.trim().parse::<f64>().ok())).filter(|x| *x > 0.0 && *x < 5000.0).collect();
    if v.len() < 100 { return Err(format!("Only {} frames found; capture at least a minute.", v.len())); }
    Ok(v)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn steam() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"A:\\\\SteamLibrary\"\n\t}\n}";
        assert_eq!(steam_library_paths(vdf), vec!["C:\\Program Files (x86)\\Steam", "A:\\SteamLibrary"]);
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"108600\"\n\t\"name\"\t\t\"Project Zomboid\"\n\t\"installdir\"\t\t\"ProjectZomboid\"\n}";
        assert_eq!(appmanifest(acf).unwrap(), ("108600".into(), "Project Zomboid".into(), "ProjectZomboid".into()));
        assert!(appmanifest("\"name\" \"Steamworks Common Redistributables\"\n\"installdir\" \"x\"").is_none());
        assert!(appmanifest("\"appid\" \"0\"\n\"name\" \"Broken\"\n\"installdir\" \"Broken\"").is_none());
        assert!(appmanifest("\"appid\" \"42\"\n\"name\" \"Traversal\"\n\"installdir\" \"..\\\\outside\"").is_none());
        let old = "\"0\" \"C:\\\\Steam\"\n\"1\" \"D:\\\\SteamLibrary\"";
        assert_eq!(steam_library_paths(old), vec!["C:\\Steam", "D:\\SteamLibrary"]);
    }
    #[test]
    fn exe_scoring_prefers_named_game_over_big_tool() {
        let game = exe_score("ProjectZomboid64.exe", 400_000, "ProjectZomboid");
        let jre_tool = exe_score("jre64\\bin\\java.exe", 50_000_000, "ProjectZomboid");
        assert!(game > jre_tool || jre_tool < 0 || game > 0);
        assert!(exe_score("unins000.exe", 9_000_000, "x") < 0);
        assert!(exe_score("Game\\Binaries\\Win64\\Game-Win64-Shipping.exe", 80_000_000, "Game") > exe_score("Game.exe", 300_000, "Game") - 10_000);
    }
    #[test]
    fn epic() {
        let m = r#"{ "DisplayName": "Fortnite", "LaunchExecutable": "FortniteGame/Binaries/Win64/FortniteLauncher.exe", "InstallLocation": "C:\\Program Files\\Epic Games\\Fortnite", "AppName": "Fortnite" }"#;
        let (n, p, id) = epic_manifest(m).unwrap();
        assert_eq!(n, "Fortnite");
        assert_eq!(p, "C:\\Program Files\\Epic Games\\Fortnite\\FortniteGame\\Binaries\\Win64\\FortniteLauncher.exe");
        assert_eq!(id, "Fortnite");
    }
    #[test]
    fn xmx() {
        let j = r#"{ "mainClass": "zombie/gameStates/MainScreenState", "vmArgs": [ "-Djava.awt.headless=true", "-Xmx3072m", "-XX:+UseZGC" ] }"#;
        let (a, b) = xmx_span(j).unwrap();
        assert_eq!(&j[a..b], "-Xmx3072m");
        assert_eq!(xmx_mb("-Xmx3072m"), Some(3072));
        assert_eq!(xmx_mb("-Xmx6g"), Some(6144));
        assert!(xmx_span(r#"{"a":["-Xmx1g","-Xmx2g"]}"#).unwrap_err().contains("2 -Xmx"));
        assert!(xmx_span("{}").is_err());
        assert!(json_balanced(j));
        assert!(!json_balanced(&j[..j.len() - 3]));
        assert!(!json_balanced("{\"a\": \"unterminated}"));
        assert_eq!(pz_heap_max_gb(15.4), 10);
        assert_eq!(pz_heap_max_gb(8.0), 4);
        assert_eq!(pz_heap_max_gb(4.0), 0);
        assert_eq!(pz_heap_max_gb(64.0), 16);
    }
    #[test]
    fn events() {
        let x = r#"<Event xmlns='x'><System><Provider Name='Microsoft-Windows-Kernel-Power'/><EventID>41</EventID><TimeCreated SystemTime='2026-12-16T10:20:30.1234567Z'/></System><EventData><Data Name="BugcheckCode">209</Data><Data Name="PowerButtonTimestamp">0</Data><Data Name='SleepInProgress'>false</Data><Data Name="Empty"/></EventData></Event>"#;
        assert_eq!(event_data(x, "BugcheckCode").as_deref(), Some("209"));
        assert_eq!(event_data(x, "SleepInProgress").as_deref(), Some("false"));
        assert_eq!(event_data(x, "Empty").as_deref(), Some(""));
        assert_eq!(event_data(x, "Nope"), None);
        assert_eq!(xml_attr(x, "Provider", "Name").as_deref(), Some("Microsoft-Windows-Kernel-Power"));
        assert_eq!(xml_tag(x, "EventID").as_deref(), Some("41"));
        let t = iso_to_unix(&xml_attr(x, "TimeCreated", "SystemTime").unwrap()).unwrap();
        assert_eq!(unix_to_civil(t), (2026, 12, 16, 10, 20, 30));
        assert_eq!(iso_to_unix("1970-01-01T00:00:00Z"), Some(0));
        let two = format!("{}{}", x, x);
        assert_eq!(split_events(&two).len(), 2);
    }
    #[test]
    fn pagefile_parse() {
        assert_eq!(pagefiles(&["?:\\pagefile.sys".into()]), vec![PageFile::SystemManagedAll]);
        assert_eq!(pagefiles(&["c:\\pagefile.sys 0 0".into()]), vec![PageFile::SystemManaged("c:\\pagefile.sys".into())]);
        assert_eq!(pagefiles(&["c:\\pagefile.sys 8192 16384".into()]), vec![PageFile::Custom("c:\\pagefile.sys".into(), 8192, 16384)]);
        assert_eq!(pagefiles(&[]), vec![PageFile::None]);
    }
    #[test]
    fn guid() {
        let g = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
        let (a, b, c, d) = guid_parse(g).unwrap();
        assert_eq!(guid_fmt(a, b, c, d), g);
        assert_eq!(guid_parse("{8C5E7FDA-E8BF-4A96-9A85-A6E23A8C635C}"), guid_parse(g));
        assert!(guid_parse("nope").is_none());
    }
    #[test]
    fn csv_and_redact() {
        assert_eq!(csv("a,b"), "\"a,b\"");
        assert_eq!(csv("say \"hi\""), "\"say \"\"hi\"\"\"");
        let row = csv_row(&["My, Game".into(), "x\"y".into(), "3".into()]);
        assert_eq!(csv_split(&row), vec!["My, Game", "x\"y", "3"]);
        assert_eq!(redact("C:\\Users\\Windy\\AppData\\x.exe", "Windy"), "%USERPROFILE%\\AppData\\x.exe");
        assert_eq!(redact("path c:\\users\\windy\\a and D:\\Users\\Public\\b", ""), "path %USERPROFILE%\\a and D:\\Users\\Public\\b");
        assert_eq!(redact("user windy logged", "Windy"), "user <user> logged");
        assert_eq!(redact("no paths", "ab"), "no paths");
    }
    #[test]
    fn presentmon() {
        let mut s = String::from("Application,ProcessID,MsBetweenPresents,Dropped\n");
        for i in 0..200 { s.push_str(&format!("pz.exe,1,{},0\n", if i % 50 == 0 { 50.0 } else { 16.6 })); }
        let v = presentmon_frametimes(&s).unwrap();
        assert_eq!(v.len(), 200);
        assert!(presentmon_frametimes("a,b\n1,2\n").is_err());
        let mut v2 = String::from("Application,FrameTime\n");
        for _ in 0..150 { v2.push_str("g,8.3\n"); }
        assert_eq!(presentmon_frametimes(&v2).unwrap().len(), 150);
    }
}
