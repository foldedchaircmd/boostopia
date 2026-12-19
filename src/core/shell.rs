//! Pure responsive-shell geometry and stable navigation IDs.
//! Coordinates are 96-DPI logical client units; GDI and hit testing share these transforms.

pub const NAV_WIDTH: i32 = 224;
pub const BASE_CONTENT_X: i32 = NAV_WIDTH + 16;
pub const BASE_CONTENT_W: i32 = 900;
pub const HEADER_H: i32 = 52;
pub const CONTENT_TOP: i32 = 72;
pub const MIN_CLIENT_W: i32 = 780;
pub const MIN_CLIENT_H: i32 = 500;
pub const NAV_TOP: i32 = 56;
pub const NAV_FOOTER_H: i32 = 72;
pub const NAV_ITEM_H: i32 = 42;
pub const NAV_GROUP_H: i32 = 18;
pub const NAV_GAP_H: i32 = 6;

/// Viewport classes are based on logical client width (96-DPI units), not physical pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WidthClass {
    Compact,
    Standard,
    Wide,
    UltraWide,
}

impl WidthClass {
    pub const fn from_width(width: i32) -> Self {
        if width < 1120 {
            Self::Compact
        } else if width < 1600 {
            Self::Standard
        } else if width < 2200 {
            Self::Wide
        } else {
            Self::UltraWide
        }
    }

    pub const fn content_gutter(self) -> i32 {
        match self {
            Self::Compact => 16,
            Self::Standard => 20,
            Self::Wide => 24,
            Self::UltraWide => 30,
        }
    }

    /// Legacy fixed-coordinate pages are kept readable while they are migrated to fluid layouts.
    /// New pages should use Layout.content_w directly instead of this compatibility canvas.
    pub const fn legacy_max_width(self) -> i32 {
        match self {
            Self::Compact => 980,
            Self::Standard => 1280,
            Self::Wide => 1520,
            Self::UltraWide => 1760,
        }
    }

    pub const fn max_shelf_columns(self) -> usize {
        match self {
            Self::Compact => 4,
            Self::Standard => 5,
            Self::Wide => 6,
            Self::UltraWide => 8,
        }
    }
}

/// A width-aware column plan shared by card shelves and responsive page sections.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Columns {
    pub count: usize,
    pub item_width: i32,
    pub gap: i32,
}

pub fn columns_for_width(
    available_width: i32,
    min_item_width: i32,
    gap: i32,
    max_columns: usize,
) -> Columns {
    let available_width = available_width.max(1);
    let min_item_width = min_item_width.max(1);
    let gap = gap.max(0);
    let max_columns = max_columns.max(1);
    let count = (((available_width + gap) / (min_item_width + gap)).max(1) as usize)
        .min(max_columns);
    let item_width =
        ((available_width - gap * (count as i32 - 1)) / count as i32).max(1);
    Columns {
        count,
        item_width,
        gap,
    }
}

/// Card shelf geometry that depends on the real number of games, not just on width.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Shelf {
    /// Cards drawn on this page (never more than the games that exist).
    pub count: usize,
    pub item_width: i32,
    pub gap: i32,
    /// Left inset that centers a short row inside the available width.
    pub x_offset: i32,
    /// Slots that fit across; the paging step when the collection is larger.
    pub slots: usize,
}

/// Fit `game_count` cards into `available_width` without reserving empty slots.
/// Widths stay within `min_w..=max_w`; a row narrower than the area is centered.
pub fn shelf_for(
    available_width: i32,
    game_count: usize,
    min_w: i32,
    max_w: i32,
    gap: i32,
    max_columns: usize,
) -> Shelf {
    let fit = columns_for_width(available_width, min_w, gap, max_columns);
    let slots = fit.count;
    let count = game_count.min(slots).max(1);
    let raw = (available_width.max(1) - gap * (count as i32 - 1)) / count as i32;
    let item_width = raw.clamp(min_w.min(available_width.max(1)), max_w.max(min_w));
    let total = item_width * count as i32 + gap * (count as i32 - 1);
    Shelf {
        count,
        item_width,
        gap,
        x_offset: ((available_width - total) / 2).max(0),
        slots,
    }
}

/** Return the page-aligned starting index after moving by whole shelf pages.
 * A short final page starts at its own page boundary instead of overlapping the previous page.
 */
pub fn page_start_for(total: usize, page_size: usize, current: usize, delta_pages: i8) -> usize {
    if total == 0 {
        return 0;
    }
    let page_size = page_size.max(1);
    let last_page = (total - 1) / page_size;
    let current_page = (current / page_size).min(last_page);
    let next_page = (current_page as i64 + delta_pages as i64)
        .clamp(0, last_page as i64) as usize;
    next_page * page_size
}

/// Rectangles that conservatively approximate a panel whose top-right and bottom-left
/// corners are cut by `cut`. Clicks in the visually empty corners must not activate it.
pub fn slant_hit_rects(x: i32, y: i32, w: i32, h: i32, cut: i32) -> Vec<(i32, i32, i32, i32)> {
    let c = cut.min(w / 3).min(h / 3).max(0);
    if c == 0 {
        return vec![(x, y, w, h)];
    }
    let n = (c / 3).max(1);
    let mut out = Vec::new();
    for k in 0..n {
        let (t0, t1) = (k * c / n, (k + 1) * c / n);
        if t1 > t0 {
            out.push((x, y + t0, w - c + t0, t1 - t0));
            out.push((x + t1, y + h - c + t0, w - t1, t1 - t0));
        }
    }
    out.push((x, y + c, w, h - 2 * c));
    out
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[repr(u8)]
pub enum NavGroup {
    Play = 0,
    Observe = 1,
    Lab = 2,
    System = 3,
    Trust = 4,
    Personalize = 5,
}

impl NavGroup {
    pub const ORDER: [NavGroup; 6] = [
        Self::Play,
        Self::Observe,
        Self::Lab,
        Self::System,
        Self::Trust,
        Self::Personalize,
    ];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Play => "PLAY",
            Self::Observe => "OBSERVE",
            Self::Lab => "LAB",
            Self::System => "SYSTEM",
            Self::Trust => "TRUST",
            Self::Personalize => "PERSONALIZE",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NavItem {
    /// Stable page/action ID; deliberately not its position in NAV_ITEMS.
    pub page_id: usize,
    pub label: &'static str,
    pub group: NavGroup,
    pub icon: &'static str,
}

/// Display order is grouped; `page_id` preserves the original page indices used by actions,
/// command-line switches, page dispatch and all page-specific data.
pub const NAV_ITEMS: [NavItem; 11] = [
    NavItem {
        page_id: 0,
        label: "Overview",
        group: NavGroup::Play,
        icon: "OV",
    },
    NavItem {
        page_id: 1,
        label: "Game Library",
        group: NavGroup::Play,
        icon: "GL",
    },
    NavItem {
        page_id: 2,
        label: "Live Session",
        group: NavGroup::Observe,
        icon: "LS",
    },
    NavItem {
        page_id: 6,
        label: "Diagnostics",
        group: NavGroup::Observe,
        icon: "DX",
    },
    NavItem {
        page_id: 4,
        label: "Tweaks",
        group: NavGroup::Lab,
        icon: "TW",
    },
    NavItem {
        page_id: 3,
        label: "Maintenance",
        group: NavGroup::Lab,
        icon: "MN",
    },
    NavItem {
        page_id: 7,
        label: "PC & Hardware",
        group: NavGroup::System,
        icon: "PC",
    },
    NavItem {
        page_id: 5,
        label: "Startup & Apps",
        group: NavGroup::System,
        icon: "SA",
    },
    NavItem {
        page_id: 8,
        label: "Change Journal",
        group: NavGroup::Trust,
        icon: "CJ",
    },
    NavItem {
        page_id: 9,
        label: "Settings",
        group: NavGroup::Personalize,
        icon: "ST",
    },
    NavItem {
        page_id: 10,
        label: "Appearance",
        group: NavGroup::Personalize,
        icon: "AP",
    },
];

pub fn nav_item_for_page(page_id: usize) -> Option<&'static NavItem> {
    NAV_ITEMS.iter().find(|item| item.page_id == page_id)
}

pub fn page_shortcut(page_id: usize) -> Option<char> {
    match page_id {
        0..=8 => char::from_u32('1' as u32 + page_id as u32),
        9 => Some('0'),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Layout {
    pub client_w: i32,
    pub client_h: i32,
    pub sidebar_w: i32,
    pub diagonal_extra: i32,
    pub compact_nav: bool,
    /// Full responsive content area. New page layouts should use these values directly.
    pub content_x: i32,
    pub content_y: i32,
    pub content_w: i32,
    pub content_bottom: i32,
    /// Centered compatibility area for older pages that still use the original 900px canvas.
    pub legacy_x: i32,
    pub legacy_w: i32,
    pub breakpoint: WidthClass,
    pub footer_y: i32,
    pub nav_top: i32,
    pub nav_bottom: i32,
    pub nav_columns: usize,
    pub nav_rows: usize,
}

impl Layout {
    pub fn new(client_w: i32, client_h: i32, force_compact: bool) -> Self {
        let client_w = client_w.max(1);
        let client_h = client_h.max(1);
        let breakpoint = WidthClass::from_width(client_w);

        // A horizontal console rail replaces the sidebar. Narrow windows use icon-led
        // compact tabs; normal widths wrap labeled destinations into two rows.
        let compact_nav = force_compact || client_w < 900;
        let nav_columns = if compact_nav || client_w >= 1560 { NAV_ITEMS.len() } else { 6 };
        let nav_rows = (NAV_ITEMS.len() + nav_columns - 1) / nav_columns;
        let gutter = breakpoint.content_gutter();
        let content_x = gutter;
        let content_w = (client_w - gutter * 2).max(1);

        // Compatibility canvas for older pages, now centred in the full-width workspace.
        let legacy_w = content_w.min(breakpoint.legacy_max_width()).max(1);
        let legacy_x = content_x + (content_w - legacy_w) / 2;

        let nav_top = NAV_TOP;
        let nav_bottom = nav_top
            + nav_rows as i32 * NAV_ITEM_H
            + nav_rows.saturating_sub(1) as i32 * NAV_GAP_H;
        let content_y = nav_bottom + 12;
        let footer_y = (client_h - NAV_FOOTER_H).max(content_y + 100);
        let content_bottom = (footer_y - 10).max(content_y);
        Self {
            client_w,
            client_h,
            sidebar_w: 0,
            diagonal_extra: 0,
            compact_nav,
            content_x,
            content_y,
            content_w,
            content_bottom,
            legacy_x,
            legacy_w,
            breakpoint,
            footer_y,
            nav_top,
            nav_bottom,
            nav_columns,
            nav_rows,
        }
    }

    /// Map an existing page-coordinate x value into the centered legacy compatibility canvas.
    #[inline]
    pub fn map_content_x(self, x: i32) -> i32 {
        self.legacy_x
            + ((x - BASE_CONTENT_X) as i64 * self.legacy_w as i64
                / BASE_CONTENT_W as i64) as i32
    }

    /// Map an existing page-coordinate width into the same legacy compatibility canvas.
    #[inline]
    pub fn map_content_w(self, width: i32) -> i32 {
        ((width.max(0) as i64 * self.legacy_w as i64) / BASE_CONTENT_W as i64) as i32
    }

    pub fn content_rect(self, x: i32, y: i32, width: i32, height: i32) -> (i32, i32, i32, i32) {
        (self.map_content_x(x), y, self.map_content_w(width), height)
    }

    pub fn contains_content_point(self, rect: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
        x >= rect.0 && x < rect.0 + rect.2 && y >= rect.1 && y < rect.1 + rect.3
    }
}

pub fn nav_height(collapsed_groups: u8, _compact: bool) -> i32 {
    let mut height = 0;
    let mut current = None;
    for item in NAV_ITEMS {
        if current != Some(item.group) {
            if current.is_some() {
                height += NAV_GAP_H;
            }
            height += NAV_GROUP_H;
            current = Some(item.group);
        }
        if collapsed_groups & (1 << item.group as u8) == 0 {
            height += NAV_ITEM_H;
        }
    }
    height
}

pub fn nav_scroll_max(_layout: Layout, _collapsed_groups: u8) -> i32 {
    0
}


#[cfg(test)]
mod tests {
    fn in_rects(r: &[(i32, i32, i32, i32)], px: i32, py: i32) -> bool {
        r.iter().any(|q| px >= q.0 && px < q.0 + q.2 && py >= q.1 && py < q.1 + q.3)
    }

    #[test]
    fn slant_hit_rects_exclude_cut_corners_but_keep_body() {
        let r = slant_hit_rects(100, 50, 200, 120, 14);
        assert!(in_rects(&r, 200, 110));
        assert!(in_rects(&r, 101, 51));
        assert!(in_rects(&r, 298, 168));
        assert!(!in_rects(&r, 299, 50));
        assert!(!in_rects(&r, 100, 169));
    }

    #[test]
    fn slant_hit_rects_stay_inside_panel_and_handle_zero_cut() {
        for (w, h, c) in [(40, 20, 14), (200, 100, 0), (30, 30, 30)] {
            for q in slant_hit_rects(10, 10, w, h, c) {
                assert!(q.2 > 0 && q.3 > 0, "{q:?}");
                assert!(q.0 >= 10 && q.1 >= 10 && q.0 + q.2 <= 10 + w && q.1 + q.3 <= 10 + h, "{q:?}");
            }
        }
        assert_eq!(slant_hit_rects(1, 2, 30, 40, 0), vec![(1, 2, 30, 40)]);
    }

    #[test]
    fn shelf_never_reserves_empty_slots() {
        for n in [1usize, 3, 4, 6, 8, 12] {
            let s = shelf_for(1500, n, 165, 250, 12, 8);
            assert!(s.count <= n && s.count >= 1, "n={n}");
            assert!(s.item_width >= 165 && s.item_width <= 250, "n={n}");
            let total = s.item_width * s.count as i32 + 12 * (s.count as i32 - 1);
            assert!(s.x_offset >= 0 && s.x_offset * 2 + total <= 1500 + 1, "n={n}");
        }
    }

    #[test]
    fn four_games_use_four_capped_centered_cards() {
        let s = shelf_for(1500, 4, 165, 250, 12, 8);
        assert_eq!((s.count, s.item_width), (4, 250));
        assert!(s.x_offset > 0);
    }

    #[test]
    fn narrow_shelf_pages_by_slots() {
        let s = shelf_for(500, 12, 165, 250, 12, 8);
        assert_eq!(s.count, s.slots);
        assert!(s.slots < 12);
        assert_eq!(s.x_offset, 0);
    }

    #[test]
    fn page_navigation_uses_non_overlapping_page_boundaries() {
        // Eight slots: the ninth game is a one-card final page, not a seven-card overlap.
        assert_eq!(page_start_for(9, 8, 0, 1), 8);
        assert_eq!(page_start_for(9, 8, 8, 1), 8);
        assert_eq!(page_start_for(9, 8, 8, -1), 0);

        // Twelve games: the final page begins at index eight and displays four centered cards.
        assert_eq!(page_start_for(12, 8, 0, 1), 8);
        assert_eq!(page_start_for(12, 8, 8, -1), 0);
        assert_eq!(page_start_for(12, 8, 8, 1), 8);

        // Stale offsets and zero-sized libraries are safely clamped.
        assert_eq!(page_start_for(4, 8, 80, 1), 0);
        assert_eq!(page_start_for(0, 8, 0, 1), 0);
        assert_eq!(page_start_for(20, 0, 0, 1), 1);
    }

    use super::*;

    #[test]
    fn navigation_groups_are_contiguous_and_ordered() {
        let groups: Vec<_> = NAV_ITEMS.iter().map(|item| item.group).collect();
        let mut unique = groups.clone();
        unique.dedup();
        assert_eq!(unique, NavGroup::ORDER);
        assert!(groups.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(
            NAV_ITEMS.iter().filter(|i| i.group == NavGroup::Observe).count(),
            2
        );
        assert_eq!(
            NAV_ITEMS.iter().filter(|i| i.group == NavGroup::System).count(),
            2
        );
    }

    #[test]
    fn navigation_page_ids_remain_the_original_ids() {
        let ids: Vec<_> = NAV_ITEMS.iter().map(|item| item.page_id).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..11).collect::<Vec<_>>());
        for page in 0..11 {
            assert_eq!(nav_item_for_page(page).unwrap().page_id, page);
        }
        assert_eq!(page_shortcut(0), Some('1'));
        assert_eq!(page_shortcut(8), Some('9'));
        assert_eq!(page_shortcut(9), Some('0'));
        assert_eq!(page_shortcut(10), None);
    }

    #[test]
    fn breakpoints_cover_the_six_requested_window_sizes() {
        let cases = [
            (920, WidthClass::Compact),
            (1024, WidthClass::Compact),
            (1240, WidthClass::Standard),
            (1440, WidthClass::Standard),
            (1920, WidthClass::Wide),
            (2560, WidthClass::UltraWide),
        ];
        for (width, expected) in cases {
            assert_eq!(WidthClass::from_width(width), expected);
            let layout = Layout::new(width, 1080, false);
            assert_eq!(layout.breakpoint, expected);
        }
    }

    #[test]
    fn responsive_content_uses_the_available_client_width() {
        for (w, h) in [
            (920, 640),
            (1024, 700),
            (1240, 720),
            (1440, 900),
            (1920, 1080),
            (2560, 1440),
        ] {
            let layout = Layout::new(w, h, false);
            let gutter = layout.breakpoint.content_gutter();
            assert_eq!(layout.sidebar_w, 0);
            assert_eq!(layout.diagonal_extra, 0);
            assert_eq!(layout.content_x, gutter);
            assert_eq!(layout.content_w, (w - gutter * 2).max(1));
            assert!(layout.content_w > 0);
            assert!(layout.content_x + layout.content_w <= w - gutter);
            assert!(layout.content_y <= layout.content_bottom);
            assert_eq!(layout.content_bottom, (layout.footer_y - 10).max(CONTENT_TOP));
            assert!(layout.nav_top <= layout.nav_bottom);
            assert_eq!(layout.footer_y + NAV_FOOTER_H, h);
            assert!(layout.legacy_x >= layout.content_x);
            assert!(layout.legacy_w > 0);
            assert!(layout.legacy_x + layout.legacy_w <= layout.content_x + layout.content_w);
        }
    }

    #[test]
    fn console_workspace_is_full_width_and_has_no_sidebar() {
        for w in [780, 920, 1024, 1280, 1440, 1650, 1920, 2560] {
            let layout = Layout::new(w, 900, false);
            let gutter = layout.breakpoint.content_gutter();
            assert_eq!(layout.sidebar_w, 0, "{w}");
            assert_eq!(layout.diagonal_extra, 0, "{w}");
            assert_eq!(layout.content_x, gutter, "{w}");
            assert!(layout.content_w >= w - 60, "{w}: {}", layout.content_w);
            assert!(layout.content_y > layout.nav_bottom, "{w}");
            assert!(layout.content_bottom < layout.footer_y, "{w}");
        }
    }

    #[test]
    fn horizontal_tabs_fit_all_destinations_at_supported_widths() {
        for w in [780, 920, 1024, 1280, 1440, 1560, 1920, 2560] {
            let layout = Layout::new(w, 900, false);
            let cell = (w - 40 - NAV_GAP_H * (layout.nav_columns as i32 - 1))
                / layout.nav_columns as i32;
            assert!(cell >= 50, "tab width {cell} at {w}");
            assert_eq!(layout.nav_rows, (NAV_ITEMS.len() + layout.nav_columns - 1) / layout.nav_columns);
            assert_eq!(
                layout.nav_bottom,
                layout.nav_top + layout.nav_rows as i32 * NAV_ITEM_H
                    + layout.nav_rows.saturating_sub(1) as i32 * NAV_GAP_H
            );
            assert!(layout.nav_bottom < layout.footer_y, "{w}");
        }
    }

    #[test]
    fn legacy_drawing_and_hit_testing_share_the_same_centered_canvas() {
        for (w, h) in [
            (920, 640),
            (1024, 700),
            (1240, 720),
            (1440, 900),
            (1920, 1080),
            (2560, 1440),
        ] {
            let layout = Layout::new(w, h, false);
            let rect = layout.content_rect(BASE_CONTENT_X + 20, layout.content_y + 30, 120, 32);
            let center = (rect.0 + rect.2 / 2, rect.1 + rect.3 / 2);
            assert!(layout.contains_content_point(rect, center.0, center.1));
            assert!(!layout.contains_content_point(rect, rect.0 + rect.2, center.1));
            assert!(rect.0 >= layout.legacy_x);
            assert!(rect.0 + rect.2 <= layout.legacy_x + layout.legacy_w);
            assert_eq!(
                layout.map_content_x(BASE_CONTENT_X + BASE_CONTENT_W),
                layout.legacy_x + layout.legacy_w
            );
            assert_eq!(layout.map_content_w(BASE_CONTENT_W), layout.legacy_w);
        }
    }

    #[test]
    fn responsive_columns_use_more_cards_without_exceeding_the_available_width() {
        let cases = [
            (540, 4, 3),
            (760, 5, 4),
            (960, 5, 5),
            (1450, 6, 6),
            (2100, 8, 8),
        ];
        for (width, max_columns, expected_columns) in cases {
            let columns = columns_for_width(width, 155, 12, max_columns);
            assert_eq!(columns.count, expected_columns);
            assert!(columns.item_width >= 155);
            let used = columns.count as i32 * columns.item_width
                + (columns.count as i32 - 1) * columns.gap;
            assert!(used <= width);
            assert!(width - used < columns.count as i32);
        }

        let narrow = columns_for_width(120, 155, 12, 8);
        assert_eq!(narrow.count, 1);
        assert_eq!(narrow.item_width, 120);
    }

    #[test]
    fn collapsing_groups_reduces_navigation_height_without_touching_page_ids() {
        let all = nav_height(0, false);
        let collapsed_play = nav_height(1 << NavGroup::Play as u8, false);
        assert!(collapsed_play < all);
        assert_eq!(NAV_ITEMS[0].page_id, 0);
        assert_eq!(NAV_ITEMS[2].page_id, 2);
    }

    #[test]
    fn horizontal_navigation_does_not_need_a_vertical_scroll_range() {
        for (w, h) in [(780, 500), (920, 640), (1280, 720), (1920, 1080)] {
            let layout = Layout::new(w, h, false);
            assert_eq!(nav_scroll_max(layout, 0), 0);
            assert!(layout.nav_top >= HEADER_H);
            assert!(layout.nav_bottom < layout.content_y);
            assert!(layout.content_y < layout.footer_y);
        }
    }
}
