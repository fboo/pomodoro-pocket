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
//! gets nothing: the probe finds no node and every buzz is a no-op.

use std::fs::{File, OpenOptions};
use std::io::Write;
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
/// How hard the light buzz hits, of 32767: a press's nudge, not a knock.
const STRENGTH: u16 = 14000;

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
    let mut raw = [0u8; 24];
    raw[16..18].copy_from_slice(&EV_FF.to_le_bytes());
    raw[18..20].copy_from_slice(&(id as u16).to_le_bytes());
    raw[20..24].copy_from_slice(&1i32.to_le_bytes());
    raw
}

struct Motor {
    file: File,
    id: i16,
}

impl Motor {
    /// The motor's node, if this machine has one: the input device named for
    /// the vibrator the board registers.
    fn open() -> Option<Motor> {
        for n in 0..32 {
            let path = format!("/dev/input/event{n}");
            let Ok(file) = OpenOptions::new().read(true).write(true).open(&path) else { continue };
            let name = device_name(file.as_raw_fd()).unwrap_or_default();
            if !name.contains("vibrator") {
                continue;
            }
            return Some(Motor { file, id: -1 });
        }
        None
    }

    /// Buzzes for `ms`, re-uploading the effect so its length is this press's.
    fn play(&mut self, ms: u16) {
        let mut effect = FfEffect::rumble(ms);
        effect.raw[2..4].copy_from_slice(&self.id.to_le_bytes());
        let asked = unsafe {
            libc::ioctl(self.file.as_raw_fd(), EVIOCSFF, &mut effect as *mut FfEffect)
        };
        if asked < 0 {
            // No force feedback after all: stand down for the rest of the run
            // rather than try again under every press.
            self.id = -1;
            return;
        }
        self.id = effect.id();
        let _ = self.file.write_all(&play_event(self.id));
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

fn motor() -> &'static Mutex<Option<Motor>> {
    static MOTOR: OnceLock<Mutex<Option<Motor>>> = OnceLock::new();
    MOTOR.get_or_init(|| Mutex::new(Motor::open()))
}

/// Buzzes the motor for `secs` seconds, if this machine has one. Never blocks
/// for longer than the open of a device node.
pub fn buzz(secs: f32) {
    let ms = (secs * 1000.0).clamp(20.0, 2000.0) as u16;
    let mut guard = motor().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(motor) = guard.as_mut() {
        motor.play(ms);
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
}
