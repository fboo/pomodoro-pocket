//! The chime that says a phase ended: three rising notes, synthesized the way
//! rayui makes its interface sounds, so the package still ships no audio files.
//!
//! The audio device is opened the first time the chime plays and left open
//! afterwards; rayui reuses it for its own clicks and never closes a device it
//! did not open. When there is no sound card the chime gives up quietly.

use raylib_sys as ffi;

/// The notes in turn: frequency in Hz, seconds and loudness (0–1).
const NOTES: [(f32, f32, f32); 3] = [(1046.5, 0.14, 0.42), (1318.5, 0.14, 0.42), (1568.0, 0.42, 0.5)];
const RATE: u32 = 44_100;

pub struct Chime {
    sound: Option<ffi::Sound>,
    gave_up: bool,
}

impl Chime {
    pub fn new() -> Chime {
        Chime { sound: None, gave_up: false }
    }

    /// Plays the chime, loading it and opening the device on first use.
    pub fn play(&mut self) {
        if self.gave_up {
            return;
        }
        if self.sound.is_none() && !self.load() {
            self.gave_up = true;
            return;
        }
        if let Some(sound) = self.sound {
            // SAFETY: the sound was loaded by this process and is only played
            // until it is unloaded in `Drop`.
            unsafe { ffi::PlaySound(sound) };
        }
    }

    fn load(&mut self) -> bool {
        let data = samples();
        // SAFETY: the device and the sound belong to this process; `data` lives
        // until `LoadSoundFromWave` has copied it.
        unsafe {
            if !ffi::IsAudioDeviceReady() {
                ffi::InitAudioDevice();
            }
            if !ffi::IsAudioDeviceReady() {
                return false;
            }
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
            self.sound = Some(sound);
            true
        }
    }
}

impl Drop for Chime {
    fn drop(&mut self) {
        if let Some(sound) = self.sound {
            // SAFETY: the sound was loaded by this process and is not used after this.
            unsafe {
                ffi::StopSound(sound);
                ffi::UnloadSound(sound);
            }
        }
    }
}

/// The notes as mono 16-bit samples: a sine with a soft second harmonic, a
/// short attack and an exponential decay that ends at zero.
fn samples() -> Vec<i16> {
    let mut out = Vec::new();
    for &(hz, seconds, gain) in &NOTES {
        let n = (seconds * RATE as f32) as usize;
        let attack = RATE as f32 * 0.004;
        let release = RATE as f32 * 0.01;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            let phase = std::f32::consts::TAU * hz * t;
            let tone = phase.sin() + 0.25 * (2.0 * phase).sin();
            let left = (n - i) as f32;
            let envelope = (i as f32 / attack).min(1.0)
                * (-4.0 * t / seconds).exp()
                * (left / release).min(1.0);
            out.push((tone / 1.25 * envelope * gain * i16::MAX as f32) as i16);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chime_is_about_half_a_second_of_audio() {
        let data = samples();
        let expected = (NOTES.iter().map(|n| n.1).sum::<f32>() * RATE as f32) as usize;
        assert_eq!(data.len(), expected);
        assert!(data.len() > RATE as usize / 2);
    }

    #[test]
    fn the_chime_starts_and_ends_in_silence() {
        let data = samples();
        assert_eq!(data[0], 0);
        assert_eq!(*data.last().unwrap(), 0);
        assert!(data.iter().any(|s| s.abs() > 3000), "it is audible");
    }
}
