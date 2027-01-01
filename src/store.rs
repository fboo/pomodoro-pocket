//! Where the tally, the chosen lengths and the daily history live: one small
//! text file in `GIZLET_SAVE_DIR`, so Gizlet OS keeps it per profile and it
//! survives restarts. A new day starts the tally at zero; the history keeps the
//! last month of days.
//!
//! The file is plain `key value` lines so it can be read with `cat` when
//! something looks wrong, and old two-line saves still load.

use crate::settings::Settings;
use std::fs;
use std::path::PathBuf;

const FILE: &str = "pomodoro-pocket.save";
/// The format written now. A save without this line is the first, two-line one.
const VERSION: &str = "v2";
/// Days kept for the chart: a month fits the file in well under a kilobyte.
const HISTORY_DAYS: usize = 30;

/// One day on the week's chart: what it finished, and how many sets that came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Day {
    /// The local date, `YYYY-MM-DD`.
    pub key: String,
    /// Focus sessions finished that day.
    pub focus: u32,
    /// Sets finished that day — one tomato each on the statistics page.
    pub sets: u32,
}

/// What the save file holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    /// The local date the tally belongs to, `YYYY-MM-DD`.
    pub day: String,
    /// Focus sessions finished on `day`.
    pub today: u32,
    /// Sets finished on `day`.
    pub sets: u32,
    /// Focus sessions finished in the set that is under way, so a restart keeps
    /// the dots where they were.
    pub cycle: u8,
    /// The lengths the player chose.
    pub settings: Settings,
    /// Whether the timer is lit for the night.
    pub night: bool,
    /// Finished sessions and sets per day, oldest first, `YYYY-MM-DD` keys.
    pub history: Vec<Day>,
}

impl Saved {
    /// A fresh save: today's date, nothing done, the classic lengths.
    pub fn first(day: String) -> Saved {
        Saved {
            day,
            today: 0,
            sets: 0,
            cycle: 0,
            settings: Settings::default(),
            night: false,
            history: Vec::new(),
        }
    }

    /// Writes today's tally into the history, and drops the days that fell out
    /// of the kept month.
    pub fn record_today(&mut self) {
        match self.history.iter_mut().find(|entry| entry.key == self.day) {
            Some(entry) => {
                entry.focus = self.today;
                entry.sets = self.sets;
            }
            None => self
                .history
                .push(Day { key: self.day.clone(), focus: self.today, sets: self.sets }),
        }
        self.history.sort_by(|a, b| a.key.cmp(&b.key));
        if self.history.len() > HISTORY_DAYS {
            let drop = self.history.len() - HISTORY_DAYS;
            self.history.drain(..drop);
        }
    }

    /// The week the save's today falls in, Sunday first, with the days that
    /// have no entry counted as zero. The days after today sit in it too, empty,
    /// so the columns of a week hold still as the week goes by.
    pub fn this_week(&self) -> Vec<Day> {
        let weekday = weekday(&self.day).unwrap_or(6) as i64;
        let back_to_sunday = (weekday + 1) % 7;
        (0..7)
            .map(|index| {
                let key = add_days(&self.day, index - back_to_sunday);
                self.history
                    .iter()
                    .find(|entry| entry.key == key)
                    .cloned()
                    .unwrap_or(Day { key, ..Day::default() })
            })
            .collect()
    }
}

/// The folder saves go in: Gizlet OS's `GIZLET_SAVE_DIR`, or a dot folder in
/// the home directory on a desktop without one.
pub fn dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("GIZLET_SAVE_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join(".pomodoro-pocket")
}

/// The save, with today's date and a tally that resets when the saved day is not today.
pub fn load() -> Saved {
    let day = today_key();
    let text = fs::read_to_string(dir().join(FILE)).unwrap_or_default();
    let mut saved = parse(&text, day.clone());
    if saved.day != day {
        // A new day starts from nothing, the sets as well as the sessions:
        // carrying yesterday's sets over would chart them again on today.
        saved.day = day;
        saved.today = 0;
        saved.sets = 0;
    }
    saved.record_today();
    saved
}

fn parse(text: &str, day: String) -> Saved {
    let mut saved = Saved::first(day);
    let mut lines = text.lines();
    let first = lines.next().unwrap_or_default().trim();
    if first != VERSION {
        // The first format: the date, then the tally.
        saved.day = if first.is_empty() { saved.day } else { first.to_string() };
        saved.today = lines.next().and_then(|line| line.trim().parse().ok()).unwrap_or(0);
        return saved;
    }
    let mut history: Vec<(String, u32, Option<u32>)> = Vec::new();
    let mut counted_sets = false;
    for line in lines {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        match key {
            "day" => {
                if let Some(value) = parts.next() {
                    saved.day = value.to_string();
                }
            }
            "today" => saved.today = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "sets" => {
                saved.sets = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                counted_sets = true;
            }
            "set" => saved.cycle = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "focus" => set(&mut saved.settings.focus_min, parts.next()),
            "short" => set(&mut saved.settings.short_min, parts.next()),
            "long" => set(&mut saved.settings.long_min, parts.next()),
            "rounds" => set(&mut saved.settings.rounds, parts.next()),
            "chime" => saved.settings.chime = parts.next() != Some("0"),
            "buzz" => saved.settings.buzz_end = parts.next() != Some("0"),
            "click" => saved.settings.key_sound = parts.next() != Some("0"),
            "flip" => saved.settings.flip_break = parts.next() == Some("1"),
            "night" => saved.night = parts.next() == Some("1"),
            "hist" => {
                if let (Some(day), Some(count)) = (parts.next(), parts.next()) {
                    if let Ok(count) = count.parse::<u32>() {
                        // A line written before sets were counted carries the
                        // sessions only; the sets are worked out below.
                        let sets = parts.next().and_then(|v| v.parse::<u32>().ok());
                        history.push((day.to_string(), count, sets));
                    }
                }
            }
            _ => {}
        }
    }
    saved.settings = saved.settings.clamped();
    saved.cycle = saved.cycle.min(saved.settings.rounds);
    let per_set = saved.settings.rounds.max(1) as u32;
    saved.history = history
        .into_iter()
        .map(|(key, focus, sets)| Day { key, focus, sets: sets.unwrap_or(focus / per_set) })
        .collect();
    saved.history.sort_by(|a, b| a.key.cmp(&b.key));
    if !counted_sets {
        // A save written before sets were counted keeps the sets the day's
        // sessions add up to, so today's chart does not drop a tomato.
        saved.sets = saved.history.iter().find(|d| d.key == saved.day).map_or(0, |d| d.sets);
    }
    saved
}

/// Parses one number into a settings field, leaving the field alone when the
/// text is not a number.
fn set<T: std::str::FromStr>(field: &mut T, value: Option<&str>) {
    if let Some(parsed) = value.and_then(|v| v.parse::<T>().ok()) {
        *field = parsed;
    }
}

/// Writes the save, replacing the file in one step so a crash leaves no half a file.
pub fn save(saved: &Saved) -> std::io::Result<()> {
    let dir = dir();
    fs::create_dir_all(&dir)?;
    let mut text = String::new();
    text.push_str(VERSION);
    text.push('\n');
    text.push_str(&format!("day {}\n", saved.day));
    text.push_str(&format!("today {}\n", saved.today));
    text.push_str(&format!("sets {}\n", saved.sets));
    text.push_str(&format!("set {}\n", saved.cycle));
    let s = saved.settings;
    text.push_str(&format!("focus {}\n", s.focus_min));
    text.push_str(&format!("short {}\n", s.short_min));
    text.push_str(&format!("long {}\n", s.long_min));
    text.push_str(&format!("rounds {}\n", s.rounds));
    text.push_str(&format!("chime {}\n", u8::from(s.chime)));
    text.push_str(&format!("buzz {}\n", u8::from(s.buzz_end)));
    text.push_str(&format!("click {}\n", u8::from(s.key_sound)));
    text.push_str(&format!("flip {}\n", u8::from(s.flip_break)));
    text.push_str(&format!("night {}\n", u8::from(saved.night)));
    for day in &saved.history {
        text.push_str(&format!("hist {} {} {}\n", day.key, day.focus, day.sets));
    }
    let temporary = dir.join(format!("{FILE}.tmp"));
    fs::write(&temporary, text)?;
    fs::rename(temporary, dir.join(FILE))?;
    Ok(())
}

/// The local date as `YYYY-MM-DD`.
pub fn today_key() -> String {
    local_key().unwrap_or_else(utc_key)
}

/// The day `delta` days after `key`, as `YYYY-MM-DD`; `delta` may be negative.
pub fn add_days(key: &str, delta: i64) -> String {
    match days_from_key(key) {
        Some(days) => {
            let (year, month, day) = civil_from_days(days + delta);
            format!("{year:04}-{month:02}-{day:02}")
        }
        None => key.to_string(),
    }
}

/// The weekday of a `YYYY-MM-DD` key, Monday as 0 and Sunday as 6.
pub fn weekday(key: &str) -> Option<u8> {
    days_from_key(key).map(|days| (days + 3).rem_euclid(7) as u8)
}

fn days_from_key(key: &str) -> Option<i64> {
    let mut parts = key.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    Some(days_from_civil(year, month, day))
}

/// Howard Hinnant's `days_from_civil`: the days from 1970-01-01 to a date.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(unix)]
fn local_key() -> Option<String> {
    // SAFETY: `time` and `localtime_r` only write the `tm` they are given, and
    // neither pointer outlives this call.
    unsafe {
        let mut now: libc::time_t = 0;
        if libc::time(&mut now) == -1 {
            return None;
        }
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return None;
        }
        Some(format!("{:04}-{:02}-{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday))
    }
}

#[cfg(not(unix))]
fn local_key() -> Option<String> {
    None
}

fn utc_key() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64);
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    format!("{year:04}-{month:02}-{day:02}")
}

/// Howard Hinnant's `civil_from_days`: the calendar date of a day counted
/// from 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// The two save-file tests point GIZLET_SAVE_DIR at their own folder, so
    /// they must not run beside each other.
    static SAVE_DIR_ENV: Mutex<()> = Mutex::new(());

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pomodoro-pocket-test-{}-{}", tag, std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        std::env::set_var("GIZLET_SAVE_DIR", &dir);
        dir
    }

    #[test]
    fn civil_dates_match_the_calendar() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_710), (2023, 12, 19));
        assert_eq!(civil_from_days(20_804), (2026, 12, 17));
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2023, 12, 19), 19_710);
        assert_eq!(days_from_civil(2026, 12, 17), 20_804);
    }

    #[test]
    fn days_and_weekdays_move_with_the_calendar() {
        assert_eq!(add_days("2026-12-31", 1), "2027-01-01");
        assert_eq!(add_days("2026-03-01", -1), "2026-02-28");
        // 2026-12-18 is a Friday.
        assert_eq!(weekday("2026-12-18"), Some(4));
        assert_eq!(weekday("2026-12-21"), Some(0));
    }

    #[test]
    fn saving_and_loading_round_trips_through_the_save_dir() {
        let _guard = SAVE_DIR_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = temp_dir("roundtrip");
        let mut saved = Saved::first(today_key());
        saved.today = 3;
        saved.sets = 1;
        saved.cycle = 2;
        saved.settings = Settings {
            focus_min: 50,
            short_min: 10,
            long_min: 30,
            rounds: 2,
            chime: false,
            buzz_end: false,
            key_sound: false,
            flip_break: true,
        };
        saved.history = vec![
            Day { key: add_days(&saved.day, -1), focus: 2, sets: 1 },
            Day { key: saved.day.clone(), focus: 3, sets: 1 },
        ];
        save(&saved).unwrap();
        assert_eq!(load(), saved);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_new_day_does_not_inherit_the_sets_of_the_last_one() {
        let _guard = SAVE_DIR_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = temp_dir("newday");
        let today = today_key();
        let yesterday = add_days(&today, -1);
        fs::write(
            dir.join(FILE),
            format!(
                "v2\nday {yesterday}\ntoday 5\nsets 3\nrounds 4\nhist {yesterday} 5 3\n"
            ),
        )
        .unwrap();
        let saved = load();
        assert_eq!(saved.day, today, "the save moves to today");
        assert_eq!((saved.today, saved.sets), (0, 0), "today starts with nothing done");
        let day = saved.history.iter().find(|day| day.key == today).unwrap();
        assert_eq!((day.focus, day.sets), (0, 0), "and today's chart starts empty");
        let before = saved.history.iter().find(|day| day.key == yesterday).unwrap();
        assert_eq!((before.focus, before.sets), (5, 3), "yesterday keeps its own count");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_first_format_still_loads() {
        let _guard = SAVE_DIR_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = temp_dir("legacy");
        fs::write(dir.join(FILE), "1999-01-01\n7\n").unwrap();
        let saved = load();
        assert_eq!(saved.today, 0, "another day's tally starts at zero");
        assert_eq!(saved.settings, Settings::default());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_history_line_without_sets_counts_whole_sets() {
        let _guard = SAVE_DIR_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = temp_dir("legacyhist");
        fs::write(
            dir.join(FILE),
            "v2\nday 2026-12-18\ntoday 3\nrounds 4\nhist 2026-12-17 9\n",
        )
        .unwrap();
        let saved = load();
        let day = saved.history.iter().find(|day| day.key == "2026-12-17").unwrap();
        assert_eq!((day.focus, day.sets), (9, 2), "nine sessions at four a set is two sets");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_week_runs_from_sunday_to_saturday_around_today() {
        let mut saved = Saved::first("2026-12-18".into());
        saved.history = vec![
            Day { key: "2026-12-13".into(), focus: 4, sets: 1 },
            Day { key: "2026-12-16".into(), focus: 8, sets: 2 },
            Day { key: "2026-12-19".into(), focus: 4, sets: 1 },
            Day { key: "2026-12-12".into(), focus: 8, sets: 2 },
        ];
        let week = saved.this_week();
        assert_eq!(week.len(), 7);
        assert_eq!(week[0].key, "2026-12-13", "the week opens on the Sunday");
        assert_eq!(week[6].key, "2026-12-19", "and closes on the Saturday");
        assert_eq!((week[0].focus, week[0].sets), (4, 1));
        assert_eq!((week[3].focus, week[3].sets), (8, 2), "Wednesday the 16th");
        assert_eq!((week[4].focus, week[4].sets), (0, 0), "today, not yet counted");
        assert_eq!((week[6].focus, week[6].sets), (4, 1), "the days after today still sit");
        assert_eq!(week.iter().map(|day| day.focus).sum::<u32>(), 16);
    }

    #[test]
    fn the_history_keeps_a_month() {
        let mut saved = Saved::first("2026-12-18".into());
        for back in 0..40 {
            saved.history.push(Day {
                key: add_days("2026-12-18", -back),
                focus: back as u32,
                sets: 0,
            });
        }
        saved.record_today();
        assert_eq!(saved.history.len(), HISTORY_DAYS);
        assert_eq!(saved.history.last().unwrap().key, "2026-12-18");
    }
}
