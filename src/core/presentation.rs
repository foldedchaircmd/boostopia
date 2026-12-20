//! Small, paired launch copy and shared motion timing for the native console UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaunchCopy {
    pub index: usize,
    pub sidebar: &'static str,
    pub greeting: &'static str,
    pub support: &'static str,
}

const TAGLINES: [&str; 12] = [
    "LUNAR CORPS!", "MARISA WAS HERE", "MOON APPROVED", "FRAMES, COMRADES",
    "REALITY.EXE", "NO LAG, COMRADE", "SPELLCARD READY", "LUNAR DIVISION",
    "FPS? NEVER HEARD.", "GPU MOONLIGHT", "THE MOON KNOWS", "RAM GO BRRR",
];

const GREETINGS: [(&str, &str); 14] = [
    ("GOOD TO SEE YOU.", "The machine has been expecting you."),
    ("SUP, CHOOM.", "All systems nominal. Mostly."),
    ("WELCOME BACK.", "Let's make those frames behave."),
    ("BACK FROM THE VOID?", "Your save files are safe. Probably."),
    ("REALITY.EXE READY.", "Please keep all spellcards inside."),
    ("MARISA WAS HERE.", "She denies touching the GPU."),
    ("YO, OPERATOR.", "Today's mission: fewer frame-time spikes."),
    ("THE MOON IS UP.", "Your fan curve is also up."),
    ("EVENING, COMRADE.", "The Lunar Corps reports for duty."),
    ("SYSTEM'S AWAKE.", "Your backlog remains undefeated."),
    ("A NEW RUN BEGINS.", "May your temps stay boring."),
    ("HELLO, HUMAN.", "The hardware has no further comment."),
    ("LOOK WHO'S BACK.", "The void saved you a seat."),
    ("READY WHEN YOU ARE.", "No wizards were harmed by this boot."),
];

/// Selects a coherent greeting pair and a short sidebar line for one app launch.
/// The previous greeting index is skipped to avoid immediate repetition.
pub fn launch_copy(seed: u64, previous: usize) -> LaunchCopy {
    let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    let mut index = (x as usize) % GREETINGS.len();
    if previous < GREETINGS.len() && index == previous {
        index = (index + 1) % GREETINGS.len();
    }
    let tag_index = ((x.rotate_left(19) >> 11) as usize) % TAGLINES.len();
    LaunchCopy {
        index,
        sidebar: TAGLINES[tag_index],
        greeting: GREETINGS[index].0,
        support: GREETINGS[index].1,
    }
}

/// Central timing for page/category transitions. Reduced Motion always wins.
pub fn transition_ms(style: usize, reduced_motion: bool) -> u64 {
    if reduced_motion { return 0; }
    match style { 0 => 320, 2 => 145, _ => 235 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greeting_pair_stays_together_and_sidebar_line_is_compact() {
        let a = launch_copy(12345, usize::MAX);
        assert!(!a.greeting.is_empty());
        assert!(!a.support.is_empty());
        assert!(a.sidebar.chars().count() <= 18);
    }

    #[test]
    fn consecutive_launches_do_not_repeat_the_primary_greeting() {
        let a = launch_copy(7, usize::MAX);
        let b = launch_copy(7, a.index);
        assert_ne!(a.index, b.index);
    }

    #[test]
    fn motion_preferences_have_ordered_timing_and_reduced_motion_is_zero() {
        assert_eq!(transition_ms(3, true), 0);
        assert!(transition_ms(0, false) > transition_ms(1, false));
        assert!(transition_ms(1, false) > transition_ms(2, false));
    }
}
