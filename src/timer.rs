//! The pomodoro state machine: 25 minutes of focus, 5 of short break, and a
//! 15-minute long break after every fourth focus session.
//!
//! It has no window and no file access, so the tests below drive it directly.

/// Length of one focus session.
pub const FOCUS_SECS: f64 = 25.0 * 60.0;
/// Length of a short break.
pub const SHORT_BREAK_SECS: f64 = 5.0 * 60.0;
/// Length of the long break that follows every fourth focus session.
pub const LONG_BREAK_SECS: f64 = 15.0 * 60.0;
/// Focus sessions in one set, after which the long break comes.
pub const SET: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Focus,
    ShortBreak,
    LongBreak,
}

impl Phase {
    /// How long the phase lasts, in seconds.
    pub fn seconds(self) -> f64 {
        match self {
            Phase::Focus => FOCUS_SECS,
            Phase::ShortBreak => SHORT_BREAK_SECS,
            Phase::LongBreak => LONG_BREAK_SECS,
        }
    }
}

/// One countdown: which phase it is, how much of it is left, and today's tally.
#[derive(Clone, Debug)]
pub struct Timer {
    pub phase: Phase,
    /// Seconds left in `phase`.
    pub remaining: f64,
    pub running: bool,
    /// Focus sessions finished in the current set of four.
    pub cycle: u8,
    /// Focus sessions finished today.
    pub today: u32,
    /// The phase that just ended, until the player starts the next one.
    pub finished: Option<Phase>,
}

impl Default for Timer {
    fn default() -> Timer {
        Timer::new(0)
    }
}

impl Timer {
    /// A timer that starts paused at the beginning of a focus session.
    pub fn new(today: u32) -> Timer {
        Timer {
            phase: Phase::Focus,
            remaining: FOCUS_SECS,
            running: false,
            cycle: 0,
            today,
            finished: None,
        }
    }

    /// Seconds left, rounded up, as the screen shows them.
    pub fn display_seconds(&self) -> u64 {
        self.remaining.max(0.0).ceil() as u64
    }

    /// `MM:SS` for the digits on screen, with two-digit minutes so the width stays put.
    pub fn clock(&self) -> String {
        let seconds = self.display_seconds();
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }

    /// The share of the phase still to go, from 1 at its start to 0 at its end.
    pub fn left(&self) -> f32 {
        (self.remaining / self.phase.seconds()).clamp(0.0, 1.0) as f32
    }

    /// Starts or pauses. Starting clears the "time's up" state.
    pub fn toggle(&mut self) {
        if self.running {
            self.running = false;
        } else {
            if self.remaining <= 0.0 {
                self.remaining = self.phase.seconds();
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
            Phase::ShortBreak | Phase::LongBreak => Phase::Focus,
        };
        self.remaining = self.phase.seconds();
    }

    /// Puts the current phase back to its full length, paused.
    pub fn reset(&mut self) {
        self.finished = None;
        self.running = false;
        self.remaining = self.phase.seconds();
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
                self.cycle += 1;
                self.phase = if self.cycle >= SET {
                    self.cycle = 0;
                    Phase::LongBreak
                } else {
                    Phase::ShortBreak
                };
            }
            Phase::ShortBreak | Phase::LongBreak => {
                self.phase = Phase::Focus;
            }
        }
        self.remaining = self.phase.seconds();
        self.running = false;
        self.finished = Some(ended);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let timer = Timer::new(2);
        assert_eq!(timer.phase, Phase::Focus);
        assert!(!timer.running);
        assert_eq!(timer.clock(), "25:00");
        assert_eq!(timer.today, 2);
        assert_eq!(timer.left(), 1.0);
    }

    #[test]
    fn a_paused_timer_does_not_move() {
        let mut timer = Timer::new(0);
        assert!(!timer.tick(1.0));
        assert_eq!(timer.clock(), "25:00");
    }

    #[test]
    fn ticking_while_running_counts_down_and_reports_once_a_second() {
        let mut timer = Timer::new(0);
        timer.toggle();
        assert!(!timer.tick(0.25), "a quarter second shows the same digits");
        assert!(timer.tick(0.80), "past one second the digits move");
        assert_eq!(timer.clock(), "24:59");
    }

    #[test]
    fn a_finished_focus_counts_and_waits_at_the_short_break() {
        let mut timer = Timer::new(0);
        timer.toggle();
        run_for(&mut timer, FOCUS_SECS - 0.1);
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
    fn the_fourth_focus_leads_to_the_long_break() {
        let mut timer = Timer::new(3);
        timer.cycle = 3;
        timer.phase = Phase::Focus;
        timer.remaining = 0.2;
        timer.running = true;
        run_for(&mut timer, 0.5);
        assert_eq!(timer.phase, Phase::LongBreak);
        assert_eq!(timer.today, 4);
        assert_eq!(timer.cycle, 0, "a new set starts after the long break");
        assert_eq!(timer.clock(), "15:00");
    }

    #[test]
    fn a_break_returns_to_focus_without_counting() {
        let mut timer = Timer::new(1);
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
        let mut timer = Timer::new(0);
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
        let mut timer = Timer::new(0);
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
        let mut timer = Timer::new(0);
        timer.remaining = 0.1;
        timer.running = true;
        run_for(&mut timer, 0.3);
        assert_eq!(timer.finished, Some(Phase::Focus));
        timer.toggle();
        assert_eq!(timer.finished, None);
        assert!(timer.running);
    }
}
