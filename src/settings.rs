//! The lengths the player chooses: how long focus and breaks last, how many
//! focus sessions make a set, and whether the timer chimes when a phase ends.
//!
//! The same struct is what `gizlet.toml`'s defaults ship and what the save file
//! keeps, so a changed length survives a restart.

use crate::timer::Phase;

/// Years of habit say 25 minutes; these are the ranges the settings page steps through.
pub const FOCUS_RANGE: (u32, u32) = (5, 60);
pub const SHORT_RANGE: (u32, u32) = (1, 20);
pub const LONG_RANGE: (u32, u32) = (5, 45);
pub const ROUNDS_RANGE: (u8, u8) = (2, 8);
/// Focus minutes move in fives, the way people plan a session; breaks by one.
pub const FOCUS_STEP: u32 = 5;
pub const LONG_STEP: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Minutes of one focus session.
    pub focus_min: u32,
    /// Minutes of the break after every focus session that is not the last of a set.
    pub short_min: u32,
    /// Minutes of the break that closes a set.
    pub long_min: u32,
    /// Focus sessions in a set, after which the long break comes.
    pub rounds: u8,
    /// Whether the timer chimes when a phase ends.
    pub chime: bool,
    /// Whether the pad's motor buzzes when a phase ends.
    pub buzz_end: bool,
    /// Whether the pad clicks as its keys go down.
    pub key_sound: bool,
    /// Whether the fruit turns its back to the player while a break runs.
    pub flip_break: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            focus_min: 25,
            short_min: 5,
            long_min: 15,
            rounds: 4,
            chime: true,
            buzz_end: true,
            key_sound: true,
            flip_break: true,
        }
    }
}

impl Settings {
    /// Brings every field back into its range, so a hand-edited save cannot
    /// leave a zero-length phase.
    pub fn clamped(mut self) -> Settings {
        self.focus_min = self.focus_min.clamp(FOCUS_RANGE.0, FOCUS_RANGE.1);
        self.short_min = self.short_min.clamp(SHORT_RANGE.0, SHORT_RANGE.1);
        self.long_min = self.long_min.clamp(LONG_RANGE.0, LONG_RANGE.1);
        self.rounds = self.rounds.clamp(ROUNDS_RANGE.0, ROUNDS_RANGE.1);
        self
    }

    /// How long a phase lasts with these settings, in seconds.
    pub fn seconds(&self, phase: Phase) -> f64 {
        let minutes = match phase {
            Phase::Focus => self.focus_min,
            Phase::ShortBreak => self.short_min,
            Phase::LongBreak => self.long_min,
        };
        minutes as f64 * 60.0
    }

    /// Steps one value, the way the settings page's left and right do.
    /// Returns true when the value moved.
    pub fn adjust(&mut self, field: Field, direction: i8) -> bool {
        if direction == 0 {
            return false;
        }
        let before = *self;
        let up = direction > 0;
        match field {
            Field::Focus => {
                let step = FOCUS_STEP as i16 * if up { 1 } else { -1 };
                self.focus_min = step_min(self.focus_min, step, FOCUS_RANGE);
            }
            Field::Short => {
                self.short_min = step_min(self.short_min, if up { 1 } else { -1 }, SHORT_RANGE);
            }
            Field::Long => {
                let step = LONG_STEP as i16 * if up { 1 } else { -1 };
                self.long_min = step_min(self.long_min, step, LONG_RANGE);
            }
            Field::Rounds => {
                self.rounds = (self.rounds as i16 + if up { 1 } else { -1 }).clamp(ROUNDS_RANGE.0 as i16, ROUNDS_RANGE.1 as i16) as u8;
            }
            Field::Chime => self.chime = !self.chime,
            Field::Buzz => self.buzz_end = !self.buzz_end,
            Field::Click => self.key_sound = !self.key_sound,
            Field::Flip => self.flip_break = !self.flip_break,
        }
        *self != before
    }
}

fn step_min(current: u32, delta: i16, range: (u32, u32)) -> u32 {
    (current as i16 + delta).clamp(range.0 as i16, range.1 as i16) as u32
}

/// One row of the settings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Focus,
    Short,
    Long,
    Rounds,
    Chime,
    Buzz,
    Click,
    Flip,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_classic_pomodoro() {
        let s = Settings::default();
        assert_eq!(s.seconds(Phase::Focus), 25.0 * 60.0);
        assert_eq!(s.seconds(Phase::ShortBreak), 5.0 * 60.0);
        assert_eq!(s.seconds(Phase::LongBreak), 15.0 * 60.0);
        assert_eq!(s.rounds, 4);
        assert!(s.chime);
        assert!(s.buzz_end, "the motor says a phase ended by default");
        assert!(s.key_sound, "the pad clicks by default");
    }

    #[test]
    fn steps_stay_inside_their_ranges() {
        let mut s = Settings::default();
        for _ in 0..20 {
            s.adjust(Field::Focus, 1);
        }
        assert_eq!(s.focus_min, FOCUS_RANGE.1);
        for _ in 0..20 {
            s.adjust(Field::Focus, -1);
        }
        assert_eq!(s.focus_min, FOCUS_RANGE.0);
        assert!(!s.adjust(Field::Focus, -1), "at the end of the range nothing moves");
    }

    #[test]
    fn a_hand_edited_save_is_brought_back_into_range() {
        let s = Settings {
            focus_min: 0,
            short_min: 99,
            long_min: 3,
            rounds: 0,
            chime: false,
            buzz_end: false,
            key_sound: true,
            flip_break: true,
        }
        .clamped();
        assert_eq!(s.focus_min, FOCUS_RANGE.0);
        assert_eq!(s.short_min, SHORT_RANGE.1);
        assert_eq!(s.long_min, LONG_RANGE.0);
        assert_eq!(s.rounds, ROUNDS_RANGE.0);
        assert!(!s.chime);
        assert!(!s.buzz_end);
        assert!(s.flip_break, "a switch with no range keeps its value");
    }

    #[test]
    fn the_chime_flips() {
        let mut s = Settings::default();
        assert!(s.adjust(Field::Chime, 1));
        assert!(!s.chime);
    }

    #[test]
    fn the_end_buzz_flips() {
        let mut s = Settings::default();
        assert!(s.adjust(Field::Buzz, 1));
        assert!(!s.buzz_end);
    }

    #[test]
    fn the_key_sound_flips() {
        let mut s = Settings::default();
        assert!(s.adjust(Field::Click, 1));
        assert!(!s.key_sound);
    }

    #[test]
    fn the_break_flip_flips() {
        let mut s = Settings::default();
        assert!(s.flip_break, "the fruit turns its back on a break by default");
        assert!(s.adjust(Field::Flip, 1));
        assert!(!s.flip_break);
    }
}
