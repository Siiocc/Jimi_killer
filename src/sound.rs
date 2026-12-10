//! Lightweight async toggle sound cues (in-memory synthesized PCM WAV via winmm PlaySoundW).
#![allow(non_snake_case)]
use std::f32::consts::TAU;
use std::sync::OnceLock;

const SND_ASYNC: u32 = 0x0001;
const SND_NODEFAULT: u32 = 0x0002;
const SND_MEMORY: u32 = 0x0004;

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(pszSound: *const u8, hmod: *mut std::ffi::c_void, fdwSound: u32) -> i32;
}

fn build_wav(samples: &[i16], rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes());  // PCM format
    out.extend_from_slice(&1u16.to_le_bytes());  // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes());  // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Crisp high bell chime ("叮") for enabling a feature.
fn make_ding() -> Vec<u8> {
    let rate = 44_100u32;
    let n = (rate as f32 * 0.18) as usize;
    let mut samples = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / rate as f32;
        let attack = (t / 0.003).min(1.0);
        let tail = ((n - 1 - i) as f32 / 120.0).min(1.0);
        let s = (TAU * 1046.5 * t).sin() * (-t * 20.0).exp()
            + 0.35 * (TAU * 2093.0 * t).sin() * (-t * 34.0).exp()
            + 0.12 * (TAU * 3139.5 * t).sin() * (-t * 48.0).exp();
        let v = (s * attack * tail * 0.34 * 32767.0).clamp(-32767.0, 32767.0) as i16;
        samples.push(v);
    }
    build_wav(&samples, rate)
}

/// Warm low resonant tone ("咚") for disabling a feature.
fn make_dong() -> Vec<u8> {
    let rate = 44_100u32;
    let n = (rate as f32 * 0.19) as usize;
    let mut samples = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / rate as f32;
        let attack = (t / 0.004).min(1.0);
        let tail = ((n - 1 - i) as f32 / 140.0).min(1.0);
        // Subtle pitch settle 340 Hz -> 261.6 Hz for a soft "咚" feel
        let freq = 261.63 + 78.37 * (-t * 45.0).exp();
        phase += TAU * freq / rate as f32;
        let s = phase.sin() * (-t * 18.0).exp()
            + 0.38 * (phase * 0.5).sin() * (-t * 15.0).exp()
            + 0.18 * (phase * 2.0).sin() * (-t * 38.0).exp();
        let v = (s * attack * tail * 0.36 * 32767.0).clamp(-32767.0, 32767.0) as i16;
        samples.push(v);
    }
    build_wav(&samples, rate)
}

static DING: OnceLock<Vec<u8>> = OnceLock::new();
static DONG: OnceLock<Vec<u8>> = OnceLock::new();

/// Play "叮" when `on == true`, "咚" when `on == false` (non-blocking).
pub fn play(on: bool) {
    let wav = if on { DING.get_or_init(make_ding) } else { DONG.get_or_init(make_dong) };
    unsafe {
        PlaySoundW(wav.as_ptr(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wav_buffers_valid() {
        let d1 = make_ding();
        let d2 = make_dong();
        assert_eq!(&d1[0..4], b"RIFF");
        assert_eq!(&d1[8..12], b"WAVE");
        assert_eq!(&d2[0..4], b"RIFF");
        assert_eq!(&d2[8..12], b"WAVE");
        assert!(d1.len() > 10_000 && d2.len() > 10_000);
    }
}
