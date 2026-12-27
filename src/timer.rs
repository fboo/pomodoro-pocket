//! The pomodoro state machine: focus sessions, the short break between them,
//! and the long break that closes a set. The lengths come from [`Settings`], so
//! the same state machine runs a 25/5/15 day and a 50/10/30 one.
//!
//! It has no window and no file access, so the tests below drive it directly.

use crate::settings::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Focus,
    ShortBreak,
    LongBreak,
}

/// One countdown: which phase it is, how much of it is left, and today's tally.
#[derive(Clone, Debug)]
pub struct Timer {
    pub phase: Phase,
    /// Seconds left in `phase`.
    pub remaining: f64,
    pub running: bool,
    /// Focus sessions finished in the current set.
    pub cycle: u8,
    /// Focus sessions finished today.
    pub today: u32,
    /// Sets finished today: the statistics page gives each one a tomato.
    pub sets: u32,
    /// The phase that just ended, until the player starts the next one.
    pub finished: Option<Phase>,
    /// How long each phase lasts, and how many make a set.
    pub settings: Settings,
}

impl Default for Timer {
    fn default() -> Timer {
        Timer::new(0, Settings::default())
    }
}

impl Timer {
    /// A timer that starts paused at the beginning of a focus session.
    pub fn new(today: u32, settings: Settings) -> Timer {
        let settings = settings.clamped();
        Timer {
            phase: Phase::Focus,
            remaining: settings.seconds(Phase::Focus),
            running: false,
            cycle: 0,
            today,
            sets: 0,
            finished: None,
            settings,
        }
    }

    /// How long `phase` lasts with the current settings.
    pub fn duration(&self, phase: Phase) -> f64 {
        self.settings.seconds(phase)
    }

    /// Takes new lengths. A timer that is not running starts the current phase
    /// over at its new length, so the digits match what the next session will be.
    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings.clamped();
        // A shorter set than the one in play cannot leave the position past its
        // last session.
        self.cycle = self.cycle.min(self.settings.rounds);
        if !self.running {
            self.remaining = self.duration(self.phase);
        } else {
            self.remaining = self.remaining.min(self.duration(self.phase));
        }
    }

    /// Secrets left, rounded up, as the screen shows them.
    pub fn display_seconds(&self) -> u64 {
        self.remaining.max(0.0).ceil() as u64
    }

    /// `MM:SS` for the digits on screen, with two-digit minutes so the width stays put.
    pub fn clock(&self) -> String {
        let seconds = self.display_seconds();
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }

    /// The share of the phase still to go, from 1 at its start to 0 at its end.
    #[cfg(test)]
    pub fn left(&self) -> f32 {
        (self.remaining / self.duration(self.phase)).clamp(0.0, 1.0) as f32
    }

    /// Starts or pauses. Starting clears the "time's up" state.
    pub fn toggle(&mut self) {
        if self.running {
            self.running = false;
        } else {
            if self.remaining <= 0.0 {
                self.remaining = self.duration(self.phase);
            }
            self.finished = None;
            self.running = true;
        }
    }

    /// Moves on to the next phase without counting the one left behind.
    pub fn skip(&mut self) {
        self.finished = None;
        self.running = false;
        self.phase = match self.phase {
            Phase::Focus => Phase::ShortBreak,
            Phase::ShortBreak => Phase::Focus,
            Phase::LongBreak => {
                // Leaving the long break unplayed still opens a fresh set.
                self.cycle = 0;
                Phase::Focus
            }
        };
        self.remaining = self.duration(self.phase);
    }

    /// Puts the current phase back to its full length, paused.
    pub fn reset(&mut self) {
        self.finished = None;
        self.running = false;
        self.remaining = self.duration(self.phase);
    }

    /// Moves the digits on `step` seconds while the timer stands still, round
    /// the hour: one second past 59:59 reads 00:00, the way the minute counter
    /// starts over at sixty.
    pub fn nudge(&mut self, step: u64) {
        // The keys move one dial at a time, the way the digits read: the minute
        // key turns the minutes over at sixty and leaves the seconds alone, and
        // the second key turns the seconds over at sixty without carrying into
        // the minute.
        let total = self.display_seconds();
        let (minutes, seconds) = ((total / 60) % 60, total % 60);
        let total = if step % 60 == 0 {
            (minutes + step / 60) % 60 * 60 + seconds
        } else {
            minutes * 60 + (seconds + step) % 60
        };
        self.remaining = total as f64;
    }

    /// Puts the digits back to 00:00, paused.
    pub fn zero(&mut self) {
        self.remaining = 0.0;
    }

    /// Advances the countdown by `dt` seconds. Returns true when what the
    /// screen shows changed, so a still second is not redrawn.
    pub fn tick(&mut self, dt: f64) -> bool {
        if !self.running || dt <= 0.0 {
            return false;
        }
        let before = self.display_seconds();
        self.remaining -= dt;
        if self.remaining <= 0.0 {
            self.complete();
            return true;
        }
        self.display_seconds() != before
    }

    /// Ends the current phase: a finished focus session is counted, then the
    /// timer waits, paused, at the start of the next phase.
    fn complete(&mut self) {
        let ended = self.phase;
        match ended {
            Phase::Focus => {
                self.today += 1;
                // The set's position keeps the session that closed it, so the
                // screen shows a full set during the long break; only the end of
                // that break empties it again.
                self.cycle = (self.cycle + 1).min(self.settings.rounds);
                self.phase = if self.cycle >= self.settings.rounds {
                    self.sets += 1;
                    Phase::LongBreak
                } else {
                    Phase::ShortBreak
                };
            }
            Phase::ShortBreak => {
                self.phase = Phase::Focus;
            }
            Phase::LongBreak => {
                self.cycle = 0;
                self.phase = Phase::Focus;
            }
        }
        self.remaining = self.duration(self.phase);
        self.running = false;
        self.finished = Some(ended);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classic() -> Timer {
        Timer::new(0, Settings::default())
    }

    fn run_for(timer: &mut Timer, seconds: f64) {
        let mut left = seconds;
        while left > 0.0 {
            let step = left.min(0.5);
            timer.tick(step);
            left -= step;
        }
    }

    #[test]
    fn starts_paused_at_a_full_focus_session() {
        let timer = Timer::new(2, Settings::default());
        assert_eq!(timer.phase, Phase::Focus);
        assert!(!timer.running);
        assert_eq!(timer.clock(), "25:00");
        assert_eq!(timer.today, 2);
        assert_eq!(timer.left(), 1.0);
    }

    #[test]
    fn a_paused_timer_does_not_move() {
        let mut timer = classic();
        assert!(!timer.tick(1.0));
        assert_eq!(timer.clock(), "25:00");
    }

    #[test]
    fn the_minute_key_moves_the_digits_on_by_a_minute() {
        let mut timer = classic();
        timer.zero();
        assert_eq!(timer.clock(), "00:00");
        timer.nudge(60);
        assert_eq!(timer.clock(), "01:00");
        for _ in 0..58 {
            timer.nudge(60);
        }
        assert_eq!(timer.clock(), "59:00");
        timer.nudge(60);
        assert_eq!(timer.clock(), "00:00", "the minute counter starts over at sixty");
    }

    #[test]
    fn the_second_key_moves_the_digits_on_by_a_second() {
        let mut timer = classic();
        timer.zero();
        timer.nudge(1);
        assert_eq!(timer.clock(), "00:01");
        for _ in 0..58 {
            timer.nudge(1);
        }
        assert_eq!(timer.clock(), "00:59");
        timer.nudge(1);
        assert_eq!(timer.clock(), "00:00", "sixty seconds turns over to zero and leaves the minute");
        for _ in 0..58 {
            timer.nudge(60);
        }
        assert_eq!(timer.clock(), "58:00");
        for _ in 0..60 {
            timer.nudge(1);
        }
        assert_eq!(timer.clock(), "58:00", "the seconds turn over on their own");
        timer.nudge(60);
        assert_eq!(timer.clock(), "59:00");
    }

    #[test]
    fn the_digits_start_from_whatever_is_left() {
        let mut timer = classic();
        timer.toggle();
        run_for(&mut timer, 60.4);
        timer.toggle();
        assert_eq!(timer.clock(), "24:00");
        timer.nudge(60);
        assert_eq!(timer.clock(), "25:00");
        timer.nudge(1);
        assert_eq!(timer.clock(), "25:01");
    }

    #[test]
    fn ticking_while_running_counts_down_and_reports_once_a_second() {
        let mut timer = classic();
        timer.toggle();
        assert!(!timer.tick(0.25), "a quarter second shows the same digits");
        assert!(timer.tick(0.80), "past one second the digits move");
        assert_eq!(timer.clock(), "24:59");
    }

    #[test]
    fn a_finished_focus_counts_and_waits_at_the_short_break() {
        let mut timer = classic();
        timer.toggle();
        run_for(&mut timer, 25.0 * 60.0 - 0.1);
        assert_eq!(timer.phase, Phase::Focus, "still the last fraction");
        run_for(&mut timer, 1.0);
        assert_eq!(timer.phase, Phase::ShortBreak);
        assert_eq!(timer.today, 1);
        assert_eq!(timer.cycle, 1);
        assert!(!timer.running, "the next phase waits for the player");
        assert_eq!(timer.clock(), "05:00");
        assert_eq!(timer.finished, Some(Phase::Focus));
    }

    #[test]
    fn the_last_focus_of_a_set_leads_to_the_long_break() {
        let mut timer = classic();
        timer.cycle = 3;
        timer.phase = Phase::Focus;
        timer.remaining = 0.2;
        timer.running = true;
        run_for(&mut timer, 0.5);
        assert_eq!(timer.phase, Phase::LongBreak);
        assert_eq!(timer.today, 1);
        assert_eq!(timer.cycle, 4, "the full set stands until the long break ends");
        assert_eq!(timer.clock(), "15:00");
        timer.toggle();
        run_for(&mut timer, 15.0 * 60.0);
        assert_eq!(timer.phase, Phase::Focus);
        assert_eq!(timer.cycle, 0, "a new set starts after the long break");
    }

    #[test]
    fn only_a_closed_set_counts_as_a_tomato() {
        let mut timer = classic();
        timer.cycle = 2;
        timer.phase = Phase::Focus;
        timer.remaining = 0.2;
        timer.running = true;
        run_for(&mut timer, 0.5);
        assert_eq!((timer.today, timer.sets), (1, 0), "a mid-set focus is no tomato");
        timer.phase = Phase::Focus;
        timer.remaining = 0.2;
        timer.running = true;
        run_for(&mut timer, 0.5);
        assert_eq!(timer.phase, Phase::LongBreak);
        assert_eq!((timer.today, timer.sets), (2, 1), "closing the set is one tomato");
    }

    #[test]
    fn skipping_the_long_break_also_starts_a_new_set() {
        let mut timer = classic();
        timer.cycle = 4;
        timer.phase = Phase::LongBreak;
        timer.skip();
        assert_eq!(timer.phase, Phase::Focus);
        assert_eq!(timer.cycle, 0);
    }

    #[test]
    fn a_shorter_set_never_leaves_the_position_past_its_end() {
        let mut timer = classic();
        timer.cycle = 3;
        timer.set_settings(Settings { rounds: 2, ..Settings::default() });
        assert_eq!(timer.cycle, 2);
    }

    #[test]
    fn a_break_returns_to_focus_without_counting() {
        let mut timer = classic();
        timer.today = 1;
        timer.phase = Phase::ShortBreak;
        timer.remaining = 0.2;
        timer.running = true;
        run_for(&mut timer, 0.5);
        assert_eq!(timer.phase, Phase::Focus);
        assert_eq!(timer.today, 1, "breaks are not counted as sessions");
        assert_eq!(timer.cycle, 0);
    }

    #[test]
    fn skipping_moves_on_without_counting() {
        let mut timer = classic();
        timer.running = true;
        timer.skip();
        assert_eq!(timer.phase, Phase::ShortBreak);
        assert_eq!(timer.today, 0);
        assert_eq!(timer.cycle, 0);
        assert!(!timer.running);
        timer.skip();
        assert_eq!(timer.phase, Phase::Focus);
    }

    #[test]
    fn reset_restores_the_phase_length() {
        let mut timer = classic();
        timer.toggle();
        run_for(&mut timer, 30.0);
        assert!(timer.clock() != "25:00");
        timer.reset();
        assert_eq!(timer.clock(), "25:00");
        assert!(!timer.running);
        assert_eq!(timer.finished, None);
    }

    #[test]
    fn starting_again_clears_the_time_is_up_state() {
        let mut timer = classic();
        timer.remaining = 0.1;
        timer.running = true;
        run_for(&mut timer, 0.3);
        assert_eq!(timer.finished, Some(Phase::Focus));
        timer.toggle();
        assert_eq!(timer.finished, None);
        assert!(timer.running);
    }

    #[test]
    fn chosen_lengths_drive_every_phase() {
        let settings = Settings {
            focus_min: 50,
            short_min: 10,
            long_min: 30,
            rounds: 2,
            chime: false,
            flip_break: false,
            ..Settings::default()
        };
        let mut timer = Timer::new(0, settings);
        assert_eq!(timer.clock(), "50:00");
        timer.toggle();
        run_for(&mut timer, 50.0 * 60.0);
        assert_eq!(timer.phase, Phase::ShortBreak);
        assert_eq!(timer.clock(), "10:00");
        assert_eq!(timer.cycle, 1);
        timer.toggle();
        run_for(&mut timer, 10.0 * 60.0);
        assert_eq!(timer.phase, Phase::Focus, "two rounds make a set, so the next focus closes it");
        timer.toggle();
        run_for(&mut timer, 50.0 * 60.0);
        assert_eq!(timer.phase, Phase::LongBreak, "the second focus finishes the set");
        assert_eq!(timer.clock(), "30:00");
        assert_eq!(timer.today, 2);
    }

    #[test]
    fn a_new_length_reaches_an_idle_timer_at_once() {
        let mut timer = classic();
        timer.set_settings(Settings { focus_min: 15, ..Settings::default() });
        assert_eq!(timer.clock(), "15:00");
        timer.toggle();
        run_for(&mut timer, 10.0);
        timer.set_settings(Settings { focus_min: 30, ..Settings::default() });
        assert_eq!(timer.clock(), "14:50", "a running session keeps its clock");
    }

    #[test]
    fn a_shorter_length_never_leaves_more_time_than_the_phase() {
        let mut timer = classic();
        timer.toggle();
        timer.remaining = 24.0 * 60.0;
        timer.set_settings(Settings { focus_min: 5, ..Settings::default() });
        assert_eq!(timer.clock(), "05:00");
    }
}
