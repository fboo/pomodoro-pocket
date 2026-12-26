//! The controller's motor: a light buzz under a press. On the handheld the pad
//! and its rumble motor are one, so this is the same motor the player feels.
//!
//! The board drives its vibration motor through a `pwm-vibrator` input device,
//! which takes force-feedback effects like any other rumble pad: an FF_RUMBLE
//! effect is uploaded once and played with an EV_FF event, and the kernel stops
//! it by itself when the effect's replay length runs out. The launcher rumbles
//! the same way, so nothing here reimplements the pin.
//!
//! A machine without that device — a desktop window, a board with no motor —
//! gets nothing: the probe finds no node and every buzz is a no-op. Gizlet's own
//! `gizlet-device-input` (v2.2 and later) plays rumble the same way — the same
//! `EV_FF` / `FF_RUMBLE` upload, and the same full-scale magnitudes — and it too
//! has no path on a desktop; `rayui`'s `Controls::rumble` only reaches it from
//! rayui v0.10 on, which this app does not use.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::sync::{Mutex, OnceLock};

/// `_IOW('E', 0x80, struct ff_effect)`, with the struct 48 bytes on a 64-bit
/// build: upload an effect, and read back the id the kernel gave it.
const EVIOCSFF: libc::c_ulong = (1 << 30) | (48 << 16) | (0x45 << 8) | 0x80;
/// `_IOW('E', 0x81, int)`: drop an effect.
#[allow(dead_code)]
const EVIOCRMFF: libc::c_ulong = (1 << 30) | (4 << 16) | (0x45 << 8) | 0x81;
/// `_IOC(_IOC_READ, 'E', 0x06, len)`: the device's name.
const EVIOCGNAME: libc::c_ulong = (2 << 30) | (64 << 16) | (0x45 << 8) | 0x06;

/// The input event the motor listens for.
const EV_FF: u16 = 0x15;
const FF_RUMBLE: u16 = 0x50;

/// `_IOC(_IOC_READ, 'E', 0x20 + ev, len)`: which events (ev 0) or which codes of
/// one event (ev 0x15 for the force feedback ones) a device carries.
const EVIOCGBIT_EV: libc::c_ulong = (2 << 30) | (8 << 16) | (0x45 << 8) | 0x20;
const EVIOCGBIT_FF: libc::c_ulong = (2 << 30) | (16 << 16) | (0x45 << 8) | 0x35;
/// How hard the buzz hits, of 65535: three quarters, which is the nudge the pad's
/// own rumble uses and stays over a pwm motor's starting duty. Gizlet's own
/// `device-input` asks for the full scale the same way (`0..=1` → `0..=65535`).
const STRENGTH: u16 = 0xC000;
/// How long a held buzz asks for: the longest a replay length can name, so the
/// motor keeps going until the press ends. The kernel stops it by itself when
/// this runs out, which no turn of the fruit lasts.
const HOLD_MS: u16 = 60_000;

/// `struct ff_effect`, kept as its own bytes so the layout is the kernel's and
/// not the compiler's: type, id, direction, trigger, replay, then the union
/// holding the two magnitudes, which starts at byte 16.
#[repr(C)]
#[derive(Clone, Copy)]
struct FfEffect {
    raw: [u8; 48],
}

impl FfEffect {
    /// A rumble of `ms` milliseconds, to be given an id by the kernel (`−1`).
    fn rumble(ms: u16) -> FfEffect {
        let mut raw = [0u8; 48];
        raw[0..2].copy_from_slice(&FF_RUMBLE.to_le_bytes());
        raw[2..4].copy_from_slice(&(0xFFFFu16).to_le_bytes());
        raw[10..12].copy_from_slice(&ms.to_le_bytes());
        raw[16..18].copy_from_slice(&STRENGTH.to_le_bytes());
        raw[18..20].copy_from_slice(&STRENGTH.to_le_bytes());
        FfEffect { raw }
    }

    /// The id the kernel wrote back, −1 while it has none.
    fn id(&self) -> i16 {
        i16::from_le_bytes([self.raw[2], self.raw[3]])
    }
}

/// `struct input_event` on a 64-bit build: the timeval the kernel ignores on a
/// write, then type, code and value.
fn play_event(id: i16) -> [u8; 24] {
    ff_event(id, 1)
}

/// The same event with value 0: it stops the effect it names and drops it, so
/// the next upload asks the kernel for a fresh id.
fn stop_event(id: i16) -> [u8; 24] {
    ff_event(id, 0)
}

fn ff_event(id: i16, value: i32) -> [u8; 24] {
    let mut raw = [0u8; 24];
    raw[16..18].copy_from_slice(&EV_FF.to_le_bytes());
    raw[18..20].copy_from_slice(&(id as u16).to_le_bytes());
    raw[20..24].copy_from_slice(&value.to_le_bytes());
    raw
}

struct Motor {
    file: File,
    id: i16,
}

impl Motor {
    /// The motor's node, if this machine has one. Boards put the motor behind
    /// whichever input device they like — a `pwm-vibrator` of its own on one, the
    /// gamepad's own force feedback on another — so the node is found by what it
    /// can do: any device taking an FF_RUMBLE effect will do, and the one named
    /// for the vibrator is taken first when there is a choice.
    fn open() -> Option<Motor> {
        let mut named = None;
        for n in 0..32 {
            let path = format!("/dev/input/event{n}");
            let Ok(file) = OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
                .open(&path)
            else {
                continue;
            };
            let fd = file.as_raw_fd();
            if !takes_rumble(fd) {
                continue;
            }
            if device_name(fd).is_some_and(|name| name.contains("vibrator")) {
                named = Some(Motor { file, id: -1 });
                break;
            }
            named = named.or(Some(Motor { file, id: -1 }));
        }
        named
    }

    /// Buzzes for `ms`, re-uploading the effect so its length is this press's.
    /// Says whether the kernel took it.
    fn play(&mut self, ms: u16) -> bool {
        if !self.upload(ms) {
            return false;
        }
        let _ = self.file.write_all(&play_event(self.id));
        true
    }

    /// Starts a buzz that runs until `release`: one long effect, so the motor
    /// stays on without a kick under every frame of a held stick.
    fn hold(&mut self) -> bool {
        if !self.upload(HOLD_MS) {
            return false;
        }
        let _ = self.file.write_all(&play_event(self.id));
        true
    }

    /// Ends a held buzz, dropping the effect with it.
    fn release(&mut self) -> bool {
        if self.id < 0 {
            return false;
        }
        let _ = self.file.write_all(&stop_event(self.id));
        self.id = -1;
        true
    }

    /// Uploads the effect, with the id the kernel gave the last one so it is
    /// updated in place. A node that has been re-plugged since forgets that id
    /// (ENODEV), and then one fresh upload with −1 puts the motor back.
    fn upload(&mut self, ms: u16) -> bool {
        let mut effect = FfEffect::rumble(ms);
        effect.raw[2..4].copy_from_slice(&self.id.to_le_bytes());
        let asked = unsafe {
            libc::ioctl(self.file.as_raw_fd(), EVIOCSFF, &mut effect as *mut FfEffect)
        };
        if asked >= 0 {
            self.id = effect.id();
            return true;
        }
        if self.id >= 0 {
            self.id = -1;
            return self.upload(ms);
        }
        // No force feedback after all: stand down rather than try again under
        // every press.
        false
    }
}

fn device_name(fd: i32) -> Option<String> {
    let mut buf = [0u8; 64];
    let read = unsafe { libc::ioctl(fd, EVIOCGNAME, buf.as_mut_ptr()) };
    if read <= 0 {
        return None;
    }
    let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    Some(String::from_utf8_lossy(&buf[..end]).into_owned())
}

/// Whether the device offers a rumble effect at all: the EV_FF event is in its
/// event bits — bit 21, byte 2, the sixth bit — and FF_RUMBLE is in the file's
/// force-feedback bits, bit 80, byte 10, the first one.
fn takes_rumble(fd: i32) -> bool {
    let mut events = [0u8; 8];
    unsafe { libc::ioctl(fd, EVIOCGBIT_EV, events.as_mut_ptr()) };
    if events[2] & 0x20 == 0 {
        return false;
    }
    let mut effects = [0u8; 16];
    unsafe { libc::ioctl(fd, EVIOCGBIT_FF, effects.as_mut_ptr()) };
    effects[10] & 0x01 != 0
}

fn motor() -> &'static Mutex<Option<Motor>> {
    static MOTOR: OnceLock<Mutex<Option<Motor>>> = OnceLock::new();
    MOTOR.get_or_init(|| Mutex::new(Motor::open()))
}

/// Buzzes the motor for `secs` seconds, if this machine has one, and says
/// whether it did: a machine without one leaves the buzz to the pad's own
/// drivers. Never blocks for longer than the open of a device node.
pub fn buzz(secs: f32) -> bool {
    let ms = (secs * 1000.0).clamp(20.0, 2000.0) as u16;
    let mut guard = motor().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match guard.as_mut() {
        Some(motor) => motor.play(ms),
        None => false,
    }
}

/// Starts a buzz that keeps going until `buzz_stop`, for as long as a held
/// stick is turning the fruit. Says whether this machine's motor took it.
pub fn buzz_hold() -> bool {
    let mut guard = motor().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match guard.as_mut() {
        Some(motor) => motor.hold(),
        None => false,
    }
}

/// Ends a held buzz. Says whether there was one to end.
pub fn buzz_stop() -> bool {
    let mut guard = motor().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match guard.as_mut() {
        Some(motor) => motor.release(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_effect_is_the_size_the_kernel_reads() {
        assert_eq!(std::mem::size_of::<FfEffect>(), 48);
        // _IOW('E', 0x80, struct ff_effect) with the struct 48 bytes long.
        assert_eq!(EVIOCSFF, 0x4030_4580);
        assert_eq!(EVIOCRMFF, 0x4004_4581);
    }

    #[test]
    fn the_buzz_is_asked_at_three_quarters_of_full_scale() {
        assert_eq!(STRENGTH, 0xC000);
        assert!(STRENGTH > 0x8000 && STRENGTH < 0xFFFF);
    }

    #[test]
    fn a_rumble_asks_the_kernel_for_an_id_and_names_its_length() {
        let effect = FfEffect::rumble(500);
        assert_eq!(u16::from_le_bytes([effect.raw[0], effect.raw[1]]), FF_RUMBLE);
        assert_eq!(effect.id(), -1);
        assert_eq!(u16::from_le_bytes([effect.raw[10], effect.raw[11]]), 500);
        assert_eq!(u16::from_le_bytes([effect.raw[16], effect.raw[17]]), STRENGTH);
        assert_eq!(u16::from_le_bytes([effect.raw[18], effect.raw[19]]), STRENGTH);
        // The union and its padding stay clear: nothing else is set.
        assert!(effect.raw[4..10].iter().all(|b| *b == 0));
        assert!(effect.raw[12..16].iter().all(|b| *b == 0));
        assert!(effect.raw[20..].iter().all(|b| *b == 0));
    }

    #[test]
    fn playing_one_sends_an_ev_ff_event_with_the_effect_id() {
        let event = play_event(7);
        assert_eq!(u16::from_le_bytes([event[16], event[17]]), EV_FF);
        assert_eq!(u16::from_le_bytes([event[18], event[19]]), 7);
        assert_eq!(i32::from_le_bytes([event[20], event[21], event[22], event[23]]), 1);
    }

    #[test]
    fn stopping_one_sends_the_same_event_asking_for_nothing() {
        let event = stop_event(7);
        assert_eq!(u16::from_le_bytes([event[16], event[17]]), EV_FF);
        assert_eq!(u16::from_le_bytes([event[18], event[19]]), 7);
        assert_eq!(i32::from_le_bytes([event[20], event[21], event[22], event[23]]), 0);
    }

    #[test]
    fn a_held_buzz_asks_for_a_length_no_turn_will_outlast() {
        let effect = FfEffect::rumble(HOLD_MS);
        assert_eq!(u16::from_le_bytes([effect.raw[10], effect.raw[11]]), HOLD_MS);
        // A replay length is sixteen bits of milliseconds.
        assert!(HOLD_MS as u32 > 10_000 && HOLD_MS as u32 <= u16::MAX as u32);
    }

    #[test]
    fn the_probe_asks_for_the_event_bits_and_the_feedback_bits() {
        // _IOC(_IOC_READ, 'E', 0x20, 8) and _IOC(_IOC_READ, 'E', 0x35, 16).
        assert_eq!(EVIOCGBIT_EV, 0x8008_4520);
        assert_eq!(EVIOCGBIT_FF, 0x8010_4535);
        // EV_FF is bit 21 and FF_RUMBLE bit 80, where `takes_rumble` looks.
        assert_eq!((EV_FF as usize) / 8, 2);
        assert_eq!((EV_FF as usize) % 8, 5);
        assert_eq!((FF_RUMBLE as usize) / 8, 10);
        assert_eq!((FF_RUMBLE as usize) % 8, 0);
    }
}
