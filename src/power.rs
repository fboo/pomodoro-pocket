//! The device's power socket. A program that must not be slept through holds
//! the device through gizlet-power: it connects to the socket and sends one
//! request per line. The request holds until the next one or until the
//! connection closes, so a program that exits or crashes gives the device back
//! to its idle timer by itself. This one holds `awake` — no dimming, no idle
//! sleep, the screen stays on — for as long as the countdown runs, and lets go
//! the moment it stops.
//!
//! The socket is the handheld's alone. On a desktop it is not there, the
//! connect fails, and the lease stays quiet: nothing about the timer depends on
//! it. The power key still sleeps the handheld while `awake` is held, and a
//! battery at 3 % ends every lease, as the system's own low-battery guard says.

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// Where gizlet-power listens on Gizlet OS.
pub const SOCKET: &str = "/run/gizlet/power.sock";
/// Keep the screen on and the device out of its idle sleep.
pub const AWAKE: &str = "awake";
/// Hold nothing; the idle timer runs again from now.
pub const RELEASE: &str = "release";
/// How often a running countdown says `awake` again, so a socket the system
/// ended under the program comes back on its own.
const RENEW: Duration = Duration::from_secs(5);
/// How long to leave a socket that would not take the line alone.
const RETRY: Duration = Duration::from_secs(5);

/// The lease this program holds, if any.
pub struct Lease {
    /// The socket the lease rides on, while it is held.
    stream: Option<UnixStream>,
    /// When `awake` was last written to it.
    sent: Option<Instant>,
    /// Before this, a socket that failed is not tried again.
    retry_at: Option<Instant>,
    /// The path to connect, so a test can hand it a socket of its own.
    path: &'static str,
}

impl Lease {
    pub fn new() -> Lease {
        // A development check can point the lease at a socket of its own, as the
        // shots and the demo point the page at their own moment. A shipped build
        // never sets it and uses the handheld's.
        match std::env::var_os("GIZLET_POWER_SOCKET") {
            Some(path) => Lease::at(Box::leak(
                path.to_string_lossy().into_owned().into_boxed_str(),
            )),
            None => Lease::at(SOCKET),
        }
    }

    fn at(path: &'static str) -> Lease {
        Lease {
            stream: None,
            sent: None,
            retry_at: None,
            path,
        }
    }

    /// Holds the device for as long as the countdown runs, and lets go when it
    /// does not. Called once a frame; only the first call of a run and the
    /// renewal of a held lease do any work.
    pub fn follow(&mut self, running: bool) {
        if running {
            self.hold();
        } else {
            self.release();
        }
    }

    /// Takes the lease, or says `awake` again on the one already held.
    fn hold(&mut self) {
        let now = Instant::now();
        if let (Some(_), Some(sent)) = (&self.stream, self.sent) {
            if now.duration_since(sent) < RENEW {
                return;
            }
        }
        if let Some(at) = self.retry_at {
            if now < at {
                return;
            }
        }
        if self.stream.is_none() {
            match UnixStream::connect(self.path) {
                Ok(stream) => self.stream = Some(stream),
                Err(_) => {
                    self.retry_at = Some(now + RETRY);
                    return;
                }
            }
        }
        if self.send(AWAKE) {
            self.sent = Some(now);
            self.retry_at = None;
        } else {
            // The system ended the lease under us: drop the socket and come back
            // for a new one in a moment.
            self.stream = None;
            self.sent = None;
            self.retry_at = Some(now + RETRY);
        }
    }

    /// Lets go: the idle timer runs again from now.
    fn release(&mut self) {
        if self.stream.is_none() {
            return;
        }
        self.send(RELEASE);
        // Closing the socket lets go as well, and is what the system reads when
        // a program ends without a word.
        self.stream = None;
        self.sent = None;
        self.retry_at = None;
    }

    /// Whether a lease is held now, for the tests.
    #[cfg(test)]
    fn held(&self) -> bool {
        self.stream.is_some()
    }

    fn send(&mut self, line: &str) -> bool {
        let Some(stream) = self.stream.as_mut() else {
            return false;
        };
        stream
            .write_all(line.as_bytes())
            .and_then(|()| stream.write_all(b"\n"))
            .and_then(|()| stream.flush())
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixListener;

    /// A socket standing in for gizlet-power, at a path the test owns. It is
    /// leaked on purpose: the lease keeps a path for its whole life.
    fn stand_in(tag: &str) -> (&'static str, UnixListener) {
        let path = Box::leak(
            std::env::temp_dir()
                .join(format!("pomodoro-power-{}-{tag}.sock", std::process::id()))
                .to_string_lossy()
                .into_owned()
                .into_boxed_str(),
        );
        let _ = std::fs::remove_file(&*path);
        (path, UnixListener::bind(&*path).expect("a socket of the test's own"))
    }

    /// What the stand-in heard, or that nothing came in the time it waited.
    #[derive(Debug, PartialEq)]
    enum Heard {
        Line(String),
        Quiet,
        Closed,
    }

    fn heard(lines: &mut BufReader<UnixStream>) -> Heard {
        let mut line = String::new();
        match lines.read_line(&mut line) {
            Ok(0) => Heard::Closed,
            Ok(_) => Heard::Line(line),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Heard::Quiet,
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => Heard::Quiet,
            Err(e) => panic!("the stand-in could not read: {e}"),
        }
    }

    #[test]
    fn a_running_countdown_holds_awake_and_lets_go_on_stop() {
        let (path, listener) = stand_in("hold");
        let mut lease = Lease::at(path);
        lease.follow(true);
        assert!(lease.held(), "the lease is held while the countdown runs");
        let (conn, _) = listener.accept().expect("the lease connected");
        // A read waits a moment and no longer: a line that is not coming must
        // not hang the test.
        conn.set_read_timeout(Some(Duration::from_millis(400)))
            .expect("a read that gives up");
        let mut lines = BufReader::new(conn);
        assert_eq!(
            heard(&mut lines),
            Heard::Line("awake\n".to_string()),
            "it asks for the screen to stay on"
        );
        // Every frame of the run asks again only once the renewal is due, so a
        // held lease costs nothing.
        lease.follow(true);
        assert_eq!(heard(&mut lines), Heard::Quiet, "no line while the lease is fresh");
        lease.follow(false);
        assert!(!lease.held(), "stopping lets go");
        assert_eq!(
            heard(&mut lines),
            Heard::Line("release\n".to_string()),
            "and says so before closing"
        );
        assert_eq!(heard(&mut lines), Heard::Closed, "then the socket closes");
    }

    #[test]
    fn a_missing_socket_is_quiet_and_costs_nothing_to_ask_for() {
        let mut lease = Lease::at("/tmp/pomodoro-power-nothing-here.sock");
        lease.follow(true);
        assert!(!lease.held(), "no socket, no lease");
        // A second frame does not try again straight away.
        lease.follow(true);
        assert!(!lease.held());
        lease.follow(false);
        assert!(!lease.held(), "letting go of what was never held is quiet");
    }

    #[test]
    fn a_socket_that_stops_listening_is_dropped_and_taken_again() {
        let (path, listener) = stand_in("drop");
        let mut lease = Lease::at(path);
        lease.follow(true);
        assert!(lease.held());
        let (conn, _) = listener.accept().expect("the lease connected");
        drop(conn);
        // The system ended the lease: the next renewal finds the write refused
        // and the socket goes, to be taken again once the pause is over.
        lease.sent = Some(Instant::now() - RENEW);
        lease.follow(true);
        assert!(!lease.held(), "a dead socket is let go");
    }
}
