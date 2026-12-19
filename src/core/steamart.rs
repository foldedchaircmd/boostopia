//! Offline Steam artwork resolver. Only inspects files that already exist inside
//! `<steam>/appcache/librarycache`; it never touches the network and never matches by game name.
use std::path::{Path, PathBuf};

/// Extract the numeric App ID from a `steam:<appid>` source. Rejects anything non-numeric
/// so the id can never smuggle path separators into a lookup.
pub fn steam_appid(source: &str) -> Option<u32> {
    let id = source.strip_prefix("steam:")?;
    if id.is_empty() || id.len() > 10 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    id.parse().ok().filter(|v| *v != 0)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Variant {
    /// Portrait 600x900 library capsule: the preferred card cover.
    Portrait,
    /// Landscape header capsule: acceptable fallback, cropped to fill.
    Header,
    /// Wide hero banner: last resort.
    Hero,
}

const EXTS: [&str; 3] = ["jpg", "jpeg", "png"];

fn variant_names(v: Variant) -> [&'static str; 2] {
    match v {
        Variant::Portrait => ["library_600x900", "library_capsule"],
        Variant::Header => ["header", "library_header"],
        Variant::Hero => ["library_hero", "hero"],
    }
}

fn is_file(p: &Path) -> bool {
    std::fs::metadata(p).map(|m| m.is_file() && m.len() > 0).unwrap_or(false)
}

/// Look for one variant: flat `<appid>_<name>.<ext>` first, then inside `<appid>/<hash>/`
/// (one directory level only, never recursive).
fn find_variant(cache: &Path, appid: u32, v: Variant) -> Option<PathBuf> {
    for name in variant_names(v) {
        for ext in EXTS {
            let p = cache.join(format!("{appid}_{name}.{ext}"));
            if is_file(&p) {
                return Some(p);
            }
        }
    }
    let dir = cache.join(appid.to_string());
    let mut subs: Vec<PathBuf> = std::fs::read_dir(&dir).ok()?.flatten().map(|e| e.path()).collect();
    subs.sort();
    for sub in std::iter::once(dir.clone()).chain(subs.into_iter().filter(|p| p.is_dir())) {
        for name in variant_names(v) {
            for ext in EXTS {
                let p = sub.join(format!("{name}.{ext}"));
                if is_file(&p) {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Best local cover for `appid` across Steam roots, preferring portrait art. `None` when absent.
pub fn resolve(steam_roots: &[PathBuf], appid: u32) -> Option<(PathBuf, Variant)> {
    for v in [Variant::Portrait, Variant::Header, Variant::Hero] {
        for root in steam_roots {
            let cache = root.join("appcache").join("librarycache");
            if let Some(p) = find_variant(&cache, appid, v) {
                return Some((p, v));
            }
        }
    }
    None
}

/// Cache key for decoded artwork: changes when the chosen file changes, so a failed lookup
/// is never pinned forever and a user cover (`custom`) always outranks discovered art.
pub fn cache_key(game_id: u64, custom: Option<&Path>, auto: Option<&Path>) -> (u64, u8, u64) {
    let (kind, p) = match (custom, auto) {
        (Some(c), _) => (1u8, Some(c)),
        (None, Some(a)) => (2u8, Some(a)),
        _ => (0u8, None),
    };
    let mut h: u64 = 0xcbf29ce484222325;
    if let Some(p) = p {
        for b in p.to_string_lossy().as_bytes() {
            h = (h ^ *b as u64).wrapping_mul(0x100000001b3);
        }
    }
    (game_id, kind, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("boostopia_steamart_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("appcache/librarycache")).unwrap();
        d
    }
    fn put(d: &Path, rel: &str) {
        let p = d.join("appcache/librarycache").join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"x").unwrap();
    }

    #[test]
    fn appid_extraction_is_strict() {
        assert_eq!(steam_appid("steam:108600"), Some(108600));
        for bad in ["manual", "steam:", "steam:0", "steam:12a", "steam:../1", "epic:5", "steam:99999999999"] {
            assert_eq!(steam_appid(bad), None, "{bad}");
        }
    }

    #[test]
    fn prefers_portrait_over_header_and_matches_exact_id() {
        let d = tmp("pref");
        put(&d, "108600_header.jpg");
        put(&d, "108600_library_600x900.jpg");
        put(&d, "1086001_library_600x900.jpg"); // different app, must never match
        let (p, v) = resolve(&[d.clone()], 108600).unwrap();
        assert_eq!(v, Variant::Portrait);
        assert!(p.ends_with("108600_library_600x900.jpg"));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn falls_back_to_header_then_hero_and_never_uses_logo() {
        let d = tmp("fall");
        put(&d, "7_logo.png");
        assert!(resolve(&[d.clone()], 7).is_none());
        put(&d, "7_library_hero.jpg");
        assert_eq!(resolve(&[d.clone()], 7).unwrap().1, Variant::Hero);
        put(&d, "7_header.jpg");
        assert_eq!(resolve(&[d.clone()], 7).unwrap().1, Variant::Header);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn finds_hashed_subfolder_layout_and_multiple_roots() {
        let a = tmp("ra");
        let b = tmp("rb");
        put(&b, "42/abcdef0123/library_600x900.png");
        let (p, v) = resolve(&[a.clone(), b.clone()], 42).unwrap();
        assert_eq!(v, Variant::Portrait);
        assert!(p.starts_with(&b));
        assert!(resolve(&[a.clone()], 42).is_none());
        let _ = fs::remove_dir_all(a);
        let _ = fs::remove_dir_all(b);
    }

    #[test]
    fn missing_and_empty_files_resolve_to_none() {
        let d = tmp("none");
        let p = d.join("appcache/librarycache/9_library_600x900.jpg");
        fs::write(&p, b"").unwrap();
        assert!(resolve(&[d.clone()], 9).is_none());
        assert!(resolve(&[PathBuf::from("/definitely/not/here")], 9).is_none());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn cache_key_changes_with_source_and_custom_wins() {
        let a = Path::new("a.jpg");
        let b = Path::new("b.jpg");
        assert_ne!(cache_key(1, None, None), cache_key(1, None, Some(a)));
        assert_ne!(cache_key(1, None, Some(a)), cache_key(1, None, Some(b)));
        assert_eq!(cache_key(1, Some(b), Some(a)), cache_key(1, Some(b), None));
        assert_ne!(cache_key(1, Some(b), Some(a)), cache_key(1, None, Some(b)));
    }
}
