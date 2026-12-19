//! Pure responsive-shell geometry and stable navigation IDs.
//! Coordinates are 96-DPI logical client units; GDI and hit testing share these transforms.

pub const NAV_WIDTH: i32 = 68;
pub const BASE_CONTENT_X: i32 = NAV_WIDTH + 16;
pub const BASE_CONTENT_W: i32 = 900;
pub const HEADER_H: i32 = 56;
pub const CONTENT_TOP: i32 = 72;
pub const MIN_CLIENT_W: i32 = 780;
pub const MIN_CLIENT_H: i32 = 500;
pub const NAV_TOP: i32 = 70;
pub const NAV_FOOTER_H: i32 = 42;
pub const NAV_ITEM_H: i32 = 48;
pub const NAV_GROUP_H: i32 = 10;
pub const NAV_GAP_H: i32 = 4;
pub const COMPACT_BREAKPOINT: i32 = 1;
pub const MAX_CONTENT_W: i32 = 1080;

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
    pub compact_nav: bool,
    pub content_x: i32,
    pub content_y: i32,
    pub content_w: i32,
    pub content_bottom: i32,
    pub footer_y: i32,
    pub nav_top: i32,
    pub nav_bottom: i32,
}

impl Layout {
    pub fn new(client_w: i32, client_h: i32, _force_compact: bool) -> Self {
        let client_w = client_w.max(1);
        let client_h = client_h.max(1);
        // Session 11 shell: navigation is a permanent icon rail, not an expanding text sidebar.
        let compact_nav = true;
        let sidebar_w = NAV_WIDTH;
        let base_x = sidebar_w + 16;
        let available_w = (client_w - base_x - 24).max(1);
        let content_w = available_w.min(MAX_CONTENT_W);
        let content_x = base_x + (available_w - content_w) / 2;
        let footer_y = (client_h - NAV_FOOTER_H).max(HEADER_H);
        let nav_top = NAV_TOP;
        let nav_bottom = (footer_y - 8).max(nav_top);
        Self {
            client_w,
            client_h,
            sidebar_w,
            compact_nav,
            content_x,
            content_y: CONTENT_TOP,
            content_w,
            content_bottom: (client_h - 8).max(CONTENT_TOP),
            footer_y,
            nav_top,
            nav_bottom,
        }
    }

    /// Map an existing page-coordinate x value into the responsive content column.
    #[inline]
    pub fn map_content_x(self, x: i32) -> i32 {
        self.content_x
            + ((x - BASE_CONTENT_X) as i64 * self.content_w as i64 / BASE_CONTENT_W as i64) as i32
    }

    /// Map a page-coordinate width by the same factor used for its x position.
    #[inline]
    pub fn map_content_w(self, width: i32) -> i32 {
        ((width as i64 * self.content_w as i64) / BASE_CONTENT_W as i64).max(0) as i32
    }

    pub fn content_rect(self, x: i32, y: i32, width: i32, height: i32) -> (i32, i32, i32, i32) {
        (self.map_content_x(x), y, self.map_content_w(width), height)
    }

    pub fn contains_content_point(self, rect: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
        x >= rect.0 && x < rect.0 + rect.2 && y >= rect.1 && y < rect.1 + rect.3
    }
}

pub fn nav_height(collapsed_groups: u8, compact: bool) -> i32 {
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
            height += if compact { 34 } else { NAV_ITEM_H };
        }
    }
    height
}

pub fn nav_scroll_max(layout: Layout, collapsed_groups: u8) -> i32 {
    (layout.nav_top + nav_height(collapsed_groups, layout.compact_nav) - layout.nav_bottom).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_groups_are_contiguous_and_ordered() {
        let groups: Vec<_> = NAV_ITEMS.iter().map(|item| item.group).collect();
        let mut unique = groups.clone();
        unique.dedup();
        assert_eq!(unique, NavGroup::ORDER);
        assert!(groups.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(
            NAV_ITEMS
                .iter()
                .filter(|i| i.group == NavGroup::Observe)
                .count(),
            2
        );
        assert_eq!(
            NAV_ITEMS
                .iter()
                .filter(|i| i.group == NavGroup::System)
                .count(),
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
    fn responsive_layout_stays_inside_client_bounds() {
        for (w, h) in [
            (780, 500),
            (820, 560),
            (920, 640),
            (1440, 900),
            (3840, 2160),
        ] {
            let l = Layout::new(w, h, false);
            assert!(l.sidebar_w > 0 && l.sidebar_w <= w);
            assert!(l.compact_nav);
            assert_eq!(l.sidebar_w, NAV_WIDTH);
            assert_eq!(l.content_y, CONTENT_TOP);
            assert!(l.content_x >= l.sidebar_w);
            assert!(l.content_x + l.content_w <= w - 24 || w < MIN_CLIENT_W);
            assert!(l.content_y <= l.content_bottom);
            assert!(l.nav_top <= l.nav_bottom);
            assert!(l.footer_y + NAV_FOOTER_H <= h || h < HEADER_H + NAV_FOOTER_H);
            assert!(nav_height(0, l.compact_nav) >= 0);
        }
    }

    #[test]
    fn content_drawing_and_hit_testing_share_responsive_geometry() {
        for (w, h) in [(780, 500), (920, 640), (1600, 1000)] {
            let l = Layout::new(w, h, false);
            let r = l.content_rect(BASE_CONTENT_X + 20, CONTENT_TOP + 30, 120, 32);
            let center = (r.0 + r.2 / 2, r.1 + r.3 / 2);
            assert!(l.contains_content_point(r, center.0, center.1));
            assert!(!l.contains_content_point(r, r.0 + r.2, center.1));
            assert!(r.0 >= l.content_x);
            assert!(r.0 + r.2 <= l.content_x + l.content_w);
        }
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
    fn sidebar_scroll_range_keeps_navigation_above_the_pinned_footer() {
        for (w, h) in [(780, 500), (920, 640), (1440, 900)] {
            let layout = Layout::new(w, h, false);
            let max = nav_scroll_max(layout, 0);
            let last_content_edge = layout.nav_top + nav_height(0, layout.compact_nav) - max;
            assert!(last_content_edge <= layout.nav_bottom);
            assert!(layout.nav_bottom < layout.footer_y);
            assert_eq!(
                max,
                (layout.nav_top + nav_height(0, layout.compact_nav) - layout.nav_bottom).max(0)
            );
        }
    }
}
