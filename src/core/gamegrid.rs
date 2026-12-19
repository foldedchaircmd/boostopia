//! Game Library grid: pure geometry, selection policy and generated tile identity.
//! No Windows types here, so everything is unit-tested on the build host. The GDI page
//! (`pages_a::games`) draws from `Grid::cell` and registers hit rectangles from the SAME
//! rectangles, so what is drawn is what is clickable.
//!
//! Coordinates are design pixels relative to the grid's top-left corner.
use super::profiles::{self, Game};

/// Space between cards, both directions.
pub const GAP: i32 = 12;
/// Narrowest a card may become before a column is dropped.
pub const MIN_CARD_W: i32 = 200;
/// Fixed card height (banner + name + badge row).
pub const CARD_H: i32 = 120;
/// Upper bound on columns; wider windows get slightly wider cards instead.
pub const MAX_COLS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
}

/// Game Library heading and action-row geometry. Paging controls stay on the title row;
/// store scan actions occupy a separate row with clear space before the cover shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShelfHeader {
    pub previous: Rect,
    pub next: Rect,
    pub subtitle: Rect,
    pub scan: Rect,
    pub running: Option<Rect>,
    pub content_y: i32,
}

pub fn shelf_header_for(x: i32, y: i32, width: i32, show_running: bool) -> ShelfHeader {
    let width = width.max(160);
    let right = x + width;
    let scan = Rect { x: right - 118, y: y + 30, w: 108, h: 28 };
    let running = show_running.then_some(Rect { x: right - 236, y: y + 30, w: 110, h: 28 });
    let subtitle_end = running.map(|r| r.x - 10).unwrap_or(scan.x - 10);
    ShelfHeader {
        previous: Rect { x: right - 66, y, w: 28, h: 28 },
        next: Rect { x: right - 34, y, w: 28, h: 28 },
        subtitle: Rect { x, y: y + 32, w: (subtitle_end - x).max(0), h: 18 },
        scan,
        running,
        content_y: y + 68,
    }
}

/// Compact portrait cover dimensions; card height is derived from the same cover height.
pub fn library_cover_height(card_width: i32) -> i32 {
    (((card_width - 16).max(1) * 5) / 4).clamp(156, 280)
}

pub fn library_tile_height(card_width: i32) -> i32 {
    library_cover_height(card_width) + 66
}

/// Space reserved below one row (the selected game's detail panel). Rows after `after_row`
/// move down by `extra`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expand {
    pub after_row: usize,
    pub extra: i32,
}
impl Expand {
    /// Reserve a panel of `panel_h` below `after_row`, with a normal gap above and below it.
    pub fn for_panel(after_row: usize, panel_h: i32) -> Expand {
        Expand {
            after_row,
            extra: panel_h.max(0) + GAP,
        }
    }
    /// Where the panel starts, relative to the grid top.
    pub fn panel_y(&self, grid: &Grid) -> i32 {
        grid.row_y(self.after_row, None) + grid.card_h + grid.gap
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub cols: usize,
    pub card_w: i32,
    pub card_h: i32,
    pub gap: i32,
}

impl Grid {
    /// Column count follows the available width; card width is whatever makes the columns
    /// fill it without overflow (the few leftover pixels stay unused on the right).
    pub fn for_width(width: i32) -> Grid {
        let width = width.max(1);
        let cols = (((width + GAP) / (MIN_CARD_W + GAP)).max(1) as usize).min(MAX_COLS);
        let card_w = ((width - GAP * (cols as i32 - 1)) / cols as i32).max(1);
        Grid {
            cols,
            card_w,
            card_h: CARD_H,
            gap: GAP,
        }
    }
    pub fn rows(&self, count: usize) -> usize {
        count.div_ceil(self.cols)
    }
    pub fn row_of(&self, index: usize) -> usize {
        index / self.cols
    }
    pub fn col_of(&self, index: usize) -> usize {
        index % self.cols
    }
    pub fn row_y(&self, row: usize, expand: Option<Expand>) -> i32 {
        let base = row as i32 * (self.card_h + self.gap);
        match expand {
            Some(e) if e.after_row < row => base + e.extra,
            _ => base,
        }
    }
    pub fn cell(&self, index: usize, expand: Option<Expand>) -> Rect {
        Rect {
            x: self.col_of(index) as i32 * (self.card_w + self.gap),
            y: self.row_y(self.row_of(index), expand),
            w: self.card_w,
            h: self.card_h,
        }
    }
    /// Total height of `count` cards (0 for an empty library), including reserved panel space.
    pub fn height(&self, count: usize, expand: Option<Expand>) -> i32 {
        let rows = self.rows(count);
        if rows == 0 {
            return 0;
        }
        let base = rows as i32 * self.card_h + (rows as i32 - 1) * self.gap;
        match expand {
            Some(e) if e.after_row < rows => base + e.extra,
            _ => base,
        }
    }
    /// Which card covers the point, if any. Gaps, the reserved panel and the unused right edge are `None`.
    pub fn index_at(&self, count: usize, x: i32, y: i32, expand: Option<Expand>) -> Option<usize> {
        if x < 0 || y < 0 {
            return None;
        }
        let (stride_x, stride_y) = (self.card_w + self.gap, self.card_h + self.gap);
        let mut y = y;
        if let Some(e) = expand {
            let end = e.after_row as i32 * stride_y + self.card_h;
            if y >= end {
                y -= e.extra;
                if y < end {
                    return None;
                }
            }
        }
        let (col, row) = ((x / stride_x) as usize, (y / stride_y) as usize);
        if col >= self.cols
            || x - col as i32 * stride_x >= self.card_w
            || y - row as i32 * stride_y >= self.card_h
        {
            return None;
        }
        let index = row * self.cols + col;
        (index < count).then_some(index)
    }
}

// ---- selection policy: a game is identified by its normalized executable path -------------

/// Stable identity of a game: its normalized executable path (or the legacy bare name).
pub fn key(g: &Game) -> String {
    profiles::normalize(&g.path)
}

/// FNV-1a over the identity. Carried by a click target so a click can never resolve to a
/// different game after the list changed between paint and click.
pub fn id_of_key(k: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in profiles::normalize(k).bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}
pub fn id_of(g: &Game) -> u64 {
    id_of_key(&g.path)
}

pub fn find_by_key(games: &[Game], k: &str) -> Option<usize> {
    let k = profiles::normalize(k);
    games.iter().position(|g| g.path == k)
}
pub fn find_by_id(games: &[Game], id: u64) -> Option<usize> {
    games.iter().position(|g| id_of(g) == id)
}

/// Clicking the selected game again closes it; clicking another game selects that one.
pub fn toggle(current: Option<&str>, clicked: &str) -> Option<String> {
    let clicked = profiles::normalize(clicked);
    match current {
        Some(c) if profiles::normalize(c) == clicked => None,
        _ => Some(clicked),
    }
}
/// Removing a different game keeps the selection; removing the selected one clears it.
pub fn after_remove(current: Option<String>, removed_key: &str) -> Option<String> {
    let removed = profiles::normalize(removed_key);
    current.filter(|c| profiles::normalize(c) != removed)
}
/// Drop a selection whose game no longer exists.
pub fn prune(current: Option<String>, games: &[Game]) -> Option<String> {
    current.filter(|c| find_by_key(games, c).is_some())
}

// ---- launcher badge -----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launcher {
    Steam,
    Epic,
    Gog,
    Manual,
}
impl Launcher {
    /// `source` is the stored profile source: "steam:<id>", "epic:<id>", "gog:<id>", "manual",
    /// "running", "legacy" or anything unknown (all of those count as manual).
    pub fn from_source(source: &str) -> Launcher {
        match source
            .split(':')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "steam" => Launcher::Steam,
            "epic" => Launcher::Epic,
            "gog" => Launcher::Gog,
            _ => Launcher::Manual,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Launcher::Steam => "Steam",
            Launcher::Epic => "Epic Games",
            Launcher::Gog => "GOG",
            Launcher::Manual => "Manual",
        }
    }
    /// Badge fill. Distinct hues, dark enough for white text.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Launcher::Steam => [40, 96, 160],
            Launcher::Epic => [78, 84, 96],
            Launcher::Gog => [128, 70, 150],
            Launcher::Manual => [92, 100, 108],
        }
    }
}

// ---- generated tile identity (no artwork, no downloads) ------------------------------------

/// One or two upper-case letters: initials of the first two words, else the first two letters.
/// "Project Zomboid" -> "PZ", "Valorant" -> "VA", "Cyberpunk 2077" -> "C2", nothing usable -> "?".
pub fn monogram(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let letters: Vec<char> = match words.as_slice() {
        [] => vec![],
        [one] => one.chars().take(2).collect(),
        [a, b, ..] => a.chars().take(1).chain(b.chars().take(1)).collect(),
    };
    if letters.is_empty() {
        return "?".to_string();
    }
    letters
        .iter()
        .flat_map(|c| c.to_uppercase())
        .take(2)
        .collect()
}

/// Deterministic, restrained colours for a game's tile, derived from its identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileArt {
    pub hue: u32,
    pub base: [u8; 3],
    pub accent: [u8; 3],
    pub ink: [u8; 3],
}
pub fn tile_art(identity: &str) -> TileArt {
    // 12 evenly spaced hues keep neighbouring tiles distinguishable without clashing.
    // FNV's low bits are weak for similar paths, so fold the high bits in before choosing.
    let mut h = id_of_key(identity);
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    let hue = (h % 12) as u32 * 30 + 10;
    TileArt {
        hue,
        base: hsl(hue, 0.34, 0.21),
        accent: hsl(hue, 0.52, 0.55),
        ink: hsl(hue, 0.30, 0.90),
    }
}
fn hsl(h: u32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h % 360) as f32 / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let q = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [q(r), q(g), q(b)]
}

#[cfg(test)]
mod t {
    use super::*;

    fn game(path: &str, name: &str, source: &str) -> Game {
        Game::new(path, name, source)
    }

    #[test]
    fn columns_follow_available_width() {
        let cols = |w| Grid::for_width(w).cols;
        assert_eq!(cols(1), 1);
        assert_eq!(cols(199), 1);
        assert_eq!(cols(211), 1);
        assert_eq!(cols(412), 2);
        assert_eq!(cols(668), 3); // smallest supported window
        assert_eq!(cols(716), 3); // default window
        assert_eq!(cols(836), 4);
        assert_eq!(cols(1280), 6); // widest content column
        assert_eq!(cols(100_000), MAX_COLS);
    }

    #[test]
    fn columns_never_overflow_and_cards_keep_their_minimum() {
        for w in 1..=3000 {
            let g = Grid::for_width(w);
            let used = g.cols as i32 * g.card_w + (g.cols as i32 - 1) * g.gap;
            assert!(g.card_w >= 1, "w={w}");
            if w >= MIN_CARD_W {
                assert!(used <= w, "overflow at w={w}: {used}");
                assert!(g.card_w >= MIN_CARD_W, "card too narrow at w={w}");
                assert!(w - used < g.cols as i32 + g.gap, "wasted space at w={w}");
            }
        }
    }

    #[test]
    fn cells_stay_inside_and_never_overlap() {
        for (width, count) in [(716, 17), (668, 7), (1280, 40), (250, 5)] {
            let g = Grid::for_width(width);
            for expand in [
                None,
                Some(Expand::for_panel(0, 270)),
                Some(Expand::for_panel(1, 270)),
                Some(Expand::for_panel(99, 270)),
            ] {
                let cells: Vec<Rect> = (0..count).map(|i| g.cell(i, expand)).collect();
                for (i, a) in cells.iter().enumerate() {
                    assert!(
                        a.x >= 0 && a.right() <= width,
                        "cell {i} escapes width {width}"
                    );
                    for b in &cells[i + 1..] {
                        assert!(!a.overlaps(b));
                    }
                }
            }
        }
    }

    #[test]
    fn hit_testing_matches_cell_rectangles() {
        let (count, g) = (11, Grid::for_width(716));
        for expand in [None, Some(Expand::for_panel(1, 274))] {
            for i in 0..count {
                let r = g.cell(i, expand);
                for (x, y) in [
                    (r.x, r.y),
                    (r.right() - 1, r.bottom() - 1),
                    (r.x + r.w / 2, r.y + r.h / 2),
                ] {
                    assert_eq!(g.index_at(count, x, y, expand), Some(i), "inside card {i}");
                }
                assert_eq!(
                    g.index_at(count, r.right(), r.y, expand),
                    None,
                    "gap right of card {i}"
                );
                assert_eq!(
                    g.index_at(count, r.x, r.bottom(), expand),
                    None,
                    "gap below card {i}"
                );
            }
            // exhaustive: the point lookup agrees with the rectangles everywhere
            for y in 0..g.height(count, expand) + 20 {
                for x in (0..740).step_by(3) {
                    let by_rect = (0..count).find(|&i| g.cell(i, expand).contains(x, y));
                    assert_eq!(
                        g.index_at(count, x, y, expand),
                        by_rect,
                        "x={x} y={y} expand={expand:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn reserved_panel_space_is_not_clickable() {
        let g = Grid::for_width(716);
        let e = Expand::for_panel(0, 200);
        let top = e.panel_y(&g);
        assert_eq!(top, CARD_H + GAP);
        assert_eq!(g.index_at(9, 10, top + 100, Some(e)), None);
        assert_eq!(g.row_y(1, Some(e)), g.row_y(1, None) + 200 + GAP);
        // the row below the panel starts after it, with a gap
        assert_eq!(g.row_y(1, Some(e)), top + 200 + GAP);
    }

    #[test]
    fn height_and_empty_library() {
        let g = Grid::for_width(716);
        assert_eq!(
            (
                g.rows(0),
                g.height(0, None),
                g.height(0, Some(Expand::for_panel(0, 50)))
            ),
            (0, 0, 0)
        );
        assert_eq!(g.index_at(0, 5, 5, None), None);
        assert_eq!(g.height(3, None), CARD_H);
        assert_eq!(g.height(4, None), 2 * CARD_H + GAP);
        for count in 1..40 {
            let last = g.cell(count - 1, None);
            assert_eq!(g.height(count, None), last.bottom());
            let e = Expand::for_panel(0, 100);
            let expect = if g.rows(count) > 1 {
                g.cell(count - 1, Some(e)).bottom()
            } else {
                last.bottom() + e.extra
            };
            assert_eq!(g.height(count, Some(e)), expect);
        }
    }

    #[test]
    fn very_large_libraries_stay_in_range() {
        let g = Grid::for_width(1280);
        let count = 100_000;
        let last = g.cell(count - 1, None);
        assert!(last.bottom() > 0 && g.height(count, None) == last.bottom());
        assert_eq!(
            g.index_at(count, last.x + 1, last.y + 1, None),
            Some(count - 1)
        );
        assert_eq!(g.index_at(count, i32::MAX, 5, None), None);
        assert_eq!(g.index_at(count, 5, i32::MAX - 1, None), None);
        assert_eq!(g.index_at(count, -1, 5, None), None);
    }

    #[test]
    fn selection_policy_uses_identity_not_position() {
        let mut games = vec![
            game("C:\\Games\\B\\b.exe", "B", "manual"),
            game("c:/games/a/a.exe", "A", "steam:1"),
            game("D:\\c.exe", "C", "gog:9"),
        ];
        let a_key = key(&games[1]);
        assert_eq!(a_key, "c:\\games\\a\\a.exe");
        let sel = Some(a_key.clone());
        assert_eq!(find_by_key(&games, sel.as_deref().unwrap()), Some(1));
        // the list is reordered and a game is inserted in front: the same game stays selected
        games.sort_by(|x, y| x.name.cmp(&y.name));
        games.insert(0, game("e:\\new.exe", "New", "epic:2"));
        let i = find_by_key(&games, sel.as_deref().unwrap()).unwrap();
        assert_eq!(games[i].name, "A");
        // click targets carry the identity too
        let id = id_of(&games[i]);
        games.reverse();
        assert_eq!(games[find_by_id(&games, id).unwrap()].name, "A");
        assert_eq!(find_by_id(&games, id ^ 1), None);
        // case / slash spelling of the same path is the same game
        assert_eq!(
            find_by_key(&games, "C:/Games/A/A.EXE"),
            Some(find_by_key(&games, &a_key).unwrap())
        );
        assert_eq!(id_of_key("C:/Games/A/A.EXE"), id_of_key(&a_key));
    }

    #[test]
    fn toggle_remove_and_prune() {
        assert_eq!(toggle(None, "c:\\a.exe"), Some("c:\\a.exe".into()));
        assert_eq!(toggle(Some("c:\\a.exe"), "C:/A.exe"), None);
        assert_eq!(
            toggle(Some("c:\\a.exe"), "c:\\b.exe"),
            Some("c:\\b.exe".into())
        );
        assert_eq!(
            after_remove(Some("c:\\a.exe".into()), "c:\\b.exe"),
            Some("c:\\a.exe".into())
        );
        assert_eq!(after_remove(Some("c:\\a.exe".into()), "C:\\A.EXE"), None);
        assert_eq!(after_remove(None, "c:\\a.exe"), None);
        let games = vec![game("c:\\a.exe", "A", "manual")];
        assert_eq!(
            prune(Some("c:\\a.exe".into()), &games),
            Some("c:\\a.exe".into())
        );
        assert_eq!(prune(Some("c:\\gone.exe".into()), &games), None);
        assert_eq!(prune(Some("c:\\gone.exe".into()), &[]), None);
    }

    #[test]
    fn legacy_name_only_games_have_their_own_identity() {
        let games = vec![
            game("game.exe", "Old", "legacy"),
            game("c:\\x\\game.exe", "New", "manual"),
        ];
        assert_eq!(find_by_key(&games, "game.exe"), Some(0));
        assert_eq!(find_by_key(&games, "c:\\x\\game.exe"), Some(1));
        assert_ne!(id_of(&games[0]), id_of(&games[1]));
    }

    #[test]
    fn launcher_from_source() {
        for (src, want) in [
            ("steam:440", Launcher::Steam),
            ("Epic:abc", Launcher::Epic),
            ("gog:1207", Launcher::Gog),
            ("manual", Launcher::Manual),
            ("running", Launcher::Manual),
            ("legacy", Launcher::Manual),
            ("", Launcher::Manual),
            ("itch:7", Launcher::Manual),
            ("steam", Launcher::Steam),
        ] {
            assert_eq!(Launcher::from_source(src), want, "{src:?}");
        }
        let all = [
            Launcher::Steam,
            Launcher::Epic,
            Launcher::Gog,
            Launcher::Manual,
        ];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a.rgb(), b.rgb());
                assert_ne!(a.label(), b.label());
            }
        }
        assert_eq!(Launcher::Epic.label(), "Epic Games");
    }

    #[test]
    fn monogram_rules() {
        for (name, want) in [
            ("Project Zomboid", "PZ"),
            ("Valorant", "VA"),
            ("Cyberpunk 2077", "C2"),
            ("a", "A"),
            ("  the   long   name ", "TL"),
            ("élan vital", "ÉV"),
            ("Half-Life", "HL"),
            ("", "?"),
            ("  --- ", "?"),
            ("ßtar", "SS"),
        ] {
            assert_eq!(monogram(name), want, "{name:?}");
        }
        assert!(monogram("日本語のゲーム").chars().count() <= 2);
    }

    #[test]
    fn tile_art_is_deterministic_and_varied() {
        assert_eq!(tile_art("c:\\a.exe"), tile_art("C:/A.exe"));
        let mut hues = std::collections::BTreeSet::new();
        for i in 0..60 {
            let a = tile_art(&format!("c:\\games\\g{i}\\g{i}.exe"));
            assert_eq!(a.hue % 30, 10);
            // dark base, light ink: monogram text stays readable
            let lum = |c: [u8; 3]| c.iter().map(|&v| v as u32).sum::<u32>();
            assert!(lum(a.base) < 260 && lum(a.ink) > 560, "contrast {a:?}");
            hues.insert(a.hue);
        }
        assert!(hues.len() >= 8, "only {} hues", hues.len());
    }
}


#[cfg(test)]
mod library_geometry_tests {
    use super::*;

    #[test]
    fn shelf_actions_never_overlap_each_other_or_the_cover_row() {
        for width in [190, 230, 270, 420, 560, 900] {
            let layout = shelf_header_for(40, 100, width, width >= 240);
            assert!(!layout.previous.overlaps(&layout.scan), "previous overlaps scan at width {width}");
            assert!(!layout.next.overlaps(&layout.scan), "next overlaps scan at width {width}");
            if let Some(running) = layout.running {
                assert!(!layout.previous.overlaps(&running), "previous overlaps running at width {width}");
                assert!(!layout.next.overlaps(&running), "next overlaps running at width {width}");
                assert!(!running.overlaps(&layout.scan), "toolbar buttons overlap at width {width}");
            }
            assert!(layout.content_y >= layout.scan.bottom() + 10, "cover row too close at width {width}");
            assert!(layout.content_y >= layout.next.bottom(), "cover row overlaps paging at width {width}");
        }
    }

    #[test]
    fn library_cover_and_card_heights_use_compact_portrait_ratio() {
        assert_eq!(library_cover_height(180), 205);
        assert_eq!(library_tile_height(180), 271);
        assert!(library_tile_height(180) < 306);
        assert!(library_cover_height(250) <= 280);
    }
}
