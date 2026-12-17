//! Where today's tally lives: one small file in `GIZLET_SAVE_DIR`, so Gizlet
//! OS keeps it per profile and it survives restarts. A new day starts at zero.

use std::fs;
use std::path::PathBuf;

const FILE: &str = "pomodoro-pocket.save";

/// What a finished session left behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    /// The local date the tally belongs to, `YYYY-MM-DD`.
    pub day: String,
    pub today: u32,
}

/// The folder saves go in: Gizlet OS's `GIZLET_SAVE_DIR`, or a dot folder in
/// the home directory when the app runs on a desktop without one.
pub fn dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("GIZLET_SAVE_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join(".pomodoro-pocket")
}

/// Today's tally, reset when the saved day is not today.
pub fn load() -> Saved {
    let day = today_key();
    let text = fs::read_to_string(dir().join(FILE)).unwrap_or_default();
    let mut lines = text.lines();
    let saved_day = lines.next().unwrap_or_default().trim();
    let today = lines.next().and_then(|line| line.trim().parse().ok()).unwrap_or(0);
    if saved_day == day {
        Saved { day, today }
    } else {
        Saved { day, today: 0 }
    }
}

/// Writes the tally, replacing the file in one step so a crash leaves no half a file.
pub fn save(saved: &Saved) -> std::io::Result<()> {
    let dir = dir();
    fs::create_dir_all(&dir)?;
    let temporary = dir.join(format!("{FILE}.tmp"));
    fs::write(&temporary, format!("{}\n{}\n", saved.day, saved.today))?;
    fs::rename(temporary, dir.join(FILE))
}

/// The local date as `YYYY-MM-DD`.
pub fn today_key() -> String {
    local_key().unwrap_or_else(utc_key)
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

    #[test]
    fn civil_dates_match_the_calendar() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_710), (2023, 12, 19));
        assert_eq!(civil_from_days(20_804), (2026, 12, 17));
    }

    #[test]
    fn saving_and_loading_round_trips_through_the_save_dir() {
        let dir = std::env::temp_dir().join(format!("pomodoro-pocket-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        std::env::set_var("GIZLET_SAVE_DIR", &dir);
        let saved = Saved { day: today_key(), today: 3 };
        save(&saved).unwrap();
        assert_eq!(load(), saved);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn another_days_tally_loads_as_zero() {
        let dir = std::env::temp_dir().join(format!("pomodoro-pocket-test-old-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        std::env::set_var("GIZLET_SAVE_DIR", &dir);
        fs::write(dir.join(FILE), "1999-01-01\n7\n").unwrap();
        assert_eq!(load().today, 0);
        fs::remove_dir_all(&dir).unwrap();
    }
}
