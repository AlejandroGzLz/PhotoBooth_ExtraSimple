//! The countdown beep and the photo sound. The tones are generated in memory
//! (nothing to ship or to lose) and played with `PlaySoundW` on Windows; on
//! other systems `play` does nothing.

use std::sync::OnceLock;

pub const SAMPLE_RATE: u32 = 44_100;

/// A 16-bit mono PCM WAV (44-byte header) with a sine tone at half volume.
/// The volume rises linearly from silence over `fade_millis` and falls back
/// to silence at the last sample, so the tone starts and ends without a click.
pub fn tone_wav(frequency: f32, millis: u32, fade_millis: u32) -> Vec<u8> {
    let rate = u64::from(SAMPLE_RATE);
    let count = u64::from(millis) * rate / 1000;
    let fade = (u64::from(fade_millis) * rate / 1000) as f32;
    let data_len = (count * 2) as u32;

    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..count {
        let gain = if fade > 0.0 {
            (i as f32 / fade)
                .min((count - 1 - i) as f32 / fade)
                .min(1.0)
        } else {
            1.0
        };
        let phase = std::f32::consts::TAU * frequency * i as f32 / SAMPLE_RATE as f32;
        let sample = (0.5 * 32767.0 * gain * phase.sin()).round() as i16;
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 14
pub enum Sound {
    /// One countdown number.
    Beep,
    /// The photo is taken.
    Shutter,
}

impl Sound {
    /// The WAV data, generated on first use. It lives for the whole run, as
    /// the asynchronous playback needs.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn wav(self) -> &'static [u8] {
        static BEEP: OnceLock<Vec<u8>> = OnceLock::new();
        static SHUTTER: OnceLock<Vec<u8>> = OnceLock::new();
        match self {
            Sound::Beep => BEEP.get_or_init(|| tone_wav(880.0, 150, 5)),
            Sound::Shutter => SHUTTER.get_or_init(|| tone_wav(1320.0, 300, 5)),
        }
    }
}

/// Starts the sound and returns at once. Silent off Windows.
#[allow(dead_code)] // used from Task 14
pub fn play(sound: Sound) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
        // SAFETY: with SND_MEMORY the first argument points at a WAV image in
        // memory. It is `'static`, so it outlives the asynchronous playback.
        let started = unsafe {
            PlaySoundW(
                sound.wav().as_ptr().cast(),
                std::ptr::null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            )
        };
        if started == 0 {
            log::debug!("Could not play {sound:?}");
        }
    }
    #[cfg(not(windows))]
    let _ = sound;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(wav: &[u8], i: usize) -> u16 {
        u16::from_le_bytes([wav[i], wav[i + 1]])
    }

    fn u32_at(wav: &[u8], i: usize) -> u32 {
        u32::from_le_bytes(wav[i..i + 4].try_into().unwrap())
    }

    #[test]
    fn tone_wav_has_a_valid_header_and_length() {
        let wav = tone_wav(880.0, 150, 5);
        assert_eq!(wav.len(), 13_274); // 44 + 6,615 samples x 2 bytes
        assert_eq!(
            (&wav[0..4], u32_at(&wav, 4), &wav[8..16]),
            (&b"RIFF"[..], 13_266, &b"WAVEfmt "[..])
        );
        assert_eq!(
            (u32_at(&wav, 16), u16_at(&wav, 20), u16_at(&wav, 22)),
            (16, 1, 1)
        );
        assert_eq!(
            (
                u32_at(&wav, 24),
                u32_at(&wav, 28),
                u16_at(&wav, 32),
                u16_at(&wav, 34)
            ),
            (44_100, 88_200, 2, 16)
        );
        assert_eq!((&wav[36..40], u32_at(&wav, 40)), (&b"data"[..], 13_230));
    }

    #[test]
    fn tones_start_and_end_near_silence_and_are_loud_in_the_middle() {
        let wav = tone_wav(880.0, 150, 5);
        let samples: Vec<i16> = wav[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect();
        assert!(samples[0].unsigned_abs() < 300 && samples[samples.len() - 1].unsigned_abs() < 300);
        assert!(samples.iter().map(|s| s.unsigned_abs()).max().unwrap() > 10_000);
    }

    #[test]
    fn the_photo_sound_is_longer_than_the_beep() {
        assert_eq!(
            (Sound::Beep.wav().len(), Sound::Shutter.wav().len()),
            (13_274, 26_504)
        );
    }
}
