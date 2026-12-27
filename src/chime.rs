//! The chime that says a phase ended: "beep beep · beep", three blips at one
//! pitch, synthesized the way rayui makes its interface sounds, so the package
//! still ships no audio files.
//!
//! The audio device is opened the first time the chime plays and left open
//! afterwards; rayui reuses it for its own clicks and never closes a device it
//! did not open. When there is no sound card the chime gives up quietly.

use raylib_sys as ffi;

/// One blip: frequency in Hz, seconds of sound, loudness (0–1) and the silence
/// that follows it.
struct Blip {
    hz: f32,
    seconds: f32,
    gain: f32,
    rest: f32,
}

/// The three blips in turn: two close together, then one after a longer breath,
/// the way the drawings write "beep beep · beep".
const BLIPS: [Blip; 3] = [
    Blip { hz: 1046.5, seconds: 0.09, gain: 0.45, rest: 0.07 },
    Blip { hz: 1046.5, seconds: 0.09, gain: 0.45, rest: 0.24 },
    Blip { hz: 1046.5, seconds: 0.12, gain: 0.5, rest: 0.0 },
];
/// The key sound: one short, high, quiet blip, so a press is heard without
/// turning the pad into a rattle. It is the chime's own wave, made shorter and
/// softer, so the two sounds belong to one instrument.
const CLICK: [Blip; 1] = [Blip { hz: 1318.5, seconds: 0.024, gain: 0.16, rest: 0.0 }];
const RATE: u32 = 44_100;

pub struct Chime {
    sound: Option<ffi::Sound>,
    click: Option<ffi::Sound>,
    gave_up: bool,
}

impl Chime {
    pub fn new() -> Chime {
        Chime { sound: None, click: None, gave_up: false }
    }

    /// Plays the chime, loading it and opening the device on first use.
    pub fn play(&mut self) {
        if self.gave_up {
            return;
        }
        if self.sound.is_none() && !self.load(&BLIPS, &mut |c, s| c.sound = Some(s)) {
            self.gave_up = true;
            return;
        }
        if let Some(sound) = self.sound {
            // SAFETY: the sound was loaded by this process and is only played
            // until it is unloaded in `Drop`.
            unsafe { ffi::PlaySound(sound) };
        }
    }

    /// Plays the key click, loading it the first time a key goes down.
    pub fn click(&mut self) {
        if self.gave_up {
            return;
        }
        if self.click.is_none() && !self.load(&CLICK, &mut |c, s| c.click = Some(s)) {
            self.gave_up = true;
            return;
        }
        if let Some(sound) = self.click {
            // SAFETY: the sound was loaded by this process and is only played
            // until it is unloaded in `Drop`.
            unsafe { ffi::PlaySound(sound) };
        }
    }

    /// Opens the audio device unless it is already open.
    fn open(&mut self) -> bool {
        // SAFETY: querying and starting the device belongs to this process.
        unsafe {
            if !ffi::IsAudioDeviceReady() {
                ffi::InitAudioDevice();
            }
            ffi::IsAudioDeviceReady()
        }
    }

    /// Waves one sound, hands it to `keep` and says whether it loaded.
    fn load(&mut self, blips: &[Blip], keep: &mut dyn FnMut(&mut Chime, ffi::Sound)) -> bool {
        if !self.open() {
            return false;
        }
        let data = samples(blips);
        // SAFETY: the device and the sound belong to this process; `data` lives
        // until `LoadSoundFromWave` has copied it.
        unsafe {
            let wave = ffi::Wave {
                frameCount: data.len() as u32,
                sampleRate: RATE,
                sampleSize: 16,
                channels: 1,
                data: data.as_ptr() as *mut std::ffi::c_void,
            };
            let sound = ffi::LoadSoundFromWave(wave);
            if sound.frameCount == 0 {
                return false;
            }
            keep(self, sound);
            true
        }
    }
}

impl Drop for Chime {
    fn drop(&mut self) {
        // SAFETY: the sounds were loaded by this process and are not used after this.
        unsafe {
            for sound in [self.sound, self.click].into_iter().flatten() {
                ffi::StopSound(sound);
                ffi::UnloadSound(sound);
            }
        }
    }
}

/// The blips as mono 16-bit samples: a sine with a soft second harmonic, a
/// short attack, a decay that ends at zero, then the blip's rest in silence.
fn samples(blips: &[Blip]) -> Vec<i16> {
    let mut out = Vec::new();
    for blip in blips {
        let hz = blip.hz;
        let seconds = blip.seconds;
        let gain = blip.gain;
        let n = (seconds * RATE as f32) as usize;
        let attack = RATE as f32 * 0.003;
        let release = RATE as f32 * 0.012;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            let phase = std::f32::consts::TAU * hz * t;
            let tone = phase.sin() + 0.25 * (2.0 * phase).sin();
            let left = (n - i - 1) as f32;
            let envelope = (i as f32 / attack).min(1.0)
                * (-2.0 * t / seconds).exp()
                * (left / release).min(1.0);
            out.push((tone / 1.25 * envelope * gain * i16::MAX as f32) as i16);
        }
        let rest = (blip.rest * RATE as f32) as usize;
        out.extend(std::iter::repeat(0i16).take(rest));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chime_is_three_blips_about_half_a_second_long() {
        let data = samples(&BLIPS);
        let expected: usize = BLIPS
            .iter()
            .map(|b| {
                (b.seconds * RATE as f32) as usize + (b.rest * RATE as f32) as usize
            })
            .sum();
        assert_eq!(data.len(), expected);
        assert!(data.len() > RATE as usize / 2);
    }

    #[test]
    fn the_blips_are_split_by_silence() {
        let data = samples(&BLIPS);
        let audible: Vec<usize> = data
            .iter()
            .enumerate()
            .filter(|(_, s)| s.abs() > 100)
            .map(|(i, _)| i)
            .collect();
        let gaps = audible
            .windows(2)
            .filter(|w| w[1] - w[0] > RATE as usize / 20)
            .count();
        assert_eq!(gaps, 2, "three separate blips, two rests between them");
    }

    #[test]
    fn the_chime_starts_and_ends_in_silence() {
        let data = samples(&BLIPS);
        assert_eq!(data[0], 0);
        assert_eq!(*data.last().unwrap(), 0);
        assert!(data.iter().any(|s| s.abs() > 3000), "it is audible");
    }

    #[test]
    fn the_key_click_is_one_short_quiet_blip() {
        let data = samples(&CLICK);
        let expected = (CLICK[0].seconds * RATE as f32) as usize;
        assert_eq!(data.len(), expected);
        assert!(data.len() < RATE as usize / 20, "well under a tenth of a second");
        assert_eq!(data[0], 0);
        assert_eq!(*data.last().unwrap(), 0);
        let peak = data.iter().map(|s| s.abs()).max().unwrap();
        assert!(peak > 1000, "it is heard");
        assert!(peak < i16::MAX / 2, "and it stays under the chime's own level");
    }
}
