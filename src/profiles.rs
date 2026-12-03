//! Per-game overlay styles. A profile applies when its program is in the foreground,
//! unless the user has pinned a style with the hotkey.

use crate::theme::OverlayStyle;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    /// Program file name, e.g. `game.exe`; compared ignoring case.
    pub exe: String,
    pub style: OverlayStyle,
}

impl Default for Profile {
    fn default() -> Self {
        Self { name: "New profile".into(), exe: String::new(), style: OverlayStyle::default() }
    }
}

/// Which style the overlay uses. `Fixed(0)` is the default style, `Fixed(i + 1)` is profile `i`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Choice {
    #[default]
    Auto,
    Fixed(usize),
}

impl Choice {
    /// Hotkey order: Auto, Default, profile 1, profile 2, ..., back to Auto.
    pub fn next(self, profiles: usize) -> Choice {
        match self {
            Choice::Auto => Choice::Fixed(0),
            Choice::Fixed(i) if i < profiles => Choice::Fixed(i + 1),
            Choice::Fixed(_) => Choice::Auto,
        }
    }
}

fn matching(profiles: &[Profile], exe: Option<&str>) -> Option<usize> {
    let exe = exe?;
    profiles.iter().position(|p| !p.exe.is_empty() && p.exe.eq_ignore_ascii_case(exe))
}

/// Does this foreground program belong to a profile (i.e. is it a game we know)?
pub fn is_game(profiles: &[Profile], exe: Option<&str>) -> bool {
    matching(profiles, exe).is_some()
}

/// Programs that draw frames all day without being games: never picked by `busy` detection
/// (a profile for one of them still works).
const NOT_GAMES: [&str; 14] = [
    "explorer.exe", "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "helium.exe",
    "discord.exe", "discordptb.exe", "spotify.exe", "vlc.exe", "obs64.exe", "claude.exe",
];

/// Is the foreground program a game the overlay should appear over?
/// `rendering` is whether it is presenting frames, or `None` while FPS capture is unavailable.
/// `busy`: it presents frames at a game-like rate, which also catches windowed games and
/// emulators (RPCS3) that never fill the screen.
pub fn game_in_front(profiles: &[Profile], exe: Option<&str>, covers_monitor: bool, rendering: Option<bool>, busy: bool) -> bool {
    let known = is_game(profiles, exe);
    let desktop = exe.is_none_or(|e| e.eq_ignore_ascii_case("explorer.exe"));
    match rendering {
        Some(false) => false,
        // A program drawing frames is a game if the user said so or it fills its screen.
        Some(true) | None => {
            let ordinary = exe.is_some_and(|e| NOT_GAMES.iter().any(|n| n.eq_ignore_ascii_case(e)));
            known || (covers_monitor && !desktop) || (busy && !ordinary)
        }
    }
}

/// The style to draw and a label saying why.
pub fn resolve<'a>(default: &'a OverlayStyle, profiles: &'a [Profile], choice: Choice, game: Option<&str>) -> (&'a OverlayStyle, String) {
    let (idx, auto) = match choice {
        Choice::Auto => (matching(profiles, game).map(|i| i + 1).unwrap_or(0), true),
        Choice::Fixed(i) => (i, false),
    };
    let (style, name) = match idx.checked_sub(1).and_then(|i| profiles.get(i)) {
        Some(p) => (&p.style, p.name.as_str()),
        None => (default, "Default"),
    };
    (style, if auto { format!("{name} (auto)") } else { format!("{name} (pinned)") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prof(name: &str, exe: &str) -> Profile {
        Profile { name: name.into(), exe: exe.into(), ..Default::default() }
    }

    #[test]
    fn auto_picks_profile_by_program_ignoring_case() {
        let d = OverlayStyle::default();
        let ps = [prof("A", "a.exe"), prof("B", "Game.exe")];
        assert_eq!(resolve(&d, &ps, Choice::Auto, Some("game.EXE")).1, "B (auto)");
        assert_eq!(resolve(&d, &ps, Choice::Auto, Some("other.exe")).1, "Default (auto)");
        assert_eq!(resolve(&d, &ps, Choice::Auto, None).1, "Default (auto)");
    }

    #[test]
    fn is_game_only_for_profile_programs() {
        let ps = [prof("A", "a.exe")];
        assert!(is_game(&ps, Some("A.EXE")));
        assert!(!is_game(&ps, Some("b.exe")));
        assert!(!is_game(&ps, None));
    }

    #[test]
    fn game_detection_needs_frames_and_fullscreen_or_profile() {
        let ps = [prof("A", "a.exe")];
        // fullscreen and drawing frames
        assert!(game_in_front(&ps, Some("x.exe"), true, Some(true), false));
        // windowed, drawing frames, but unknown: an ordinary app
        assert!(!game_in_front(&ps, Some("x.exe"), false, Some(true), false));
        // windowed game with a profile
        assert!(game_in_front(&ps, Some("a.exe"), false, Some(true), false));
        // not drawing frames: never, even with a profile
        assert!(!game_in_front(&ps, Some("a.exe"), true, Some(false), false));
        // the desktop covers the screen but is not a game
        assert!(!game_in_front(&ps, Some("explorer.exe"), true, Some(true), false));
        // without FPS capture: fullscreen or profile
        assert!(game_in_front(&ps, Some("x.exe"), true, None, false));
        assert!(!game_in_front(&ps, Some("x.exe"), false, None, false));
    }

    #[test]
    fn busy_windowed_program_is_a_game_unless_ordinary() {
        let ps = [prof("A", "a.exe")];
        assert!(game_in_front(&ps, Some("rpcs3.exe"), false, Some(true), true));
        assert!(!game_in_front(&ps, Some("rpcs3.exe"), false, Some(true), false));
        assert!(!game_in_front(&ps, Some("Chrome.exe"), false, Some(true), true));
        assert!(!game_in_front(&ps, Some("rpcs3.exe"), false, Some(false), true));
    }

    #[test]
    fn empty_program_never_matches() {
        let d = OverlayStyle::default();
        assert_eq!(resolve(&d, &[prof("A", "")], Choice::Auto, Some("")).1, "Default (auto)");
    }

    #[test]
    fn pinned_choice_ignores_foreground_and_survives_deleted_profile() {
        let d = OverlayStyle::default();
        let ps = [prof("A", "a.exe")];
        assert_eq!(resolve(&d, &ps, Choice::Fixed(1), Some("zzz.exe")).1, "A (pinned)");
        assert_eq!(resolve(&d, &ps, Choice::Fixed(0), Some("a.exe")).1, "Default (pinned)");
        assert_eq!(resolve(&d, &ps, Choice::Fixed(5), None).1, "Default (pinned)");
    }

    #[test]
    fn hotkey_cycles_through_everything_and_back() {
        let mut c = Choice::Auto;
        let mut seen = vec![];
        for _ in 0..4 {
            c = c.next(2);
            seen.push(c);
        }
        assert_eq!(seen, [Choice::Fixed(0), Choice::Fixed(1), Choice::Fixed(2), Choice::Auto]);
    }
}
