use ebur128::{EbuR128, Mode};
use rodio::{Decoder, Source, source::SeekError};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

#[derive(Default, Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Tone {
    pub bass: i32,
    pub mid: i32,
    pub high: i32,
}
pub struct Filter<S> {
    src: S,
    state: Vec<[f32; 2]>,
    channel: usize,
    alpha: [f32; 2],
    gain: [f32; 3],
    flat: bool,
}
impl<S: Source> Filter<S> {
    pub fn new(src: S, t: Tone) -> Self {
        let rate = src.sample_rate() as f32;
        let alpha = [200., 3500.].map(|hz| 1. - (-std::f32::consts::TAU * hz / rate).exp());
        let gain = [t.bass, t.mid, t.high].map(|db| 10f32.powf(db.clamp(-6, 6) as f32 / 20.));
        Self {
            state: vec![[0.; 2]; src.channels() as usize],
            src,
            channel: 0,
            alpha,
            gain,
            flat: t == Tone::default(),
        }
    }
}
impl<S: Source> Iterator for Filter<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let x = self.src.next()?;
        if self.flat {
            return Some(x);
        }
        let [lo, hi] = &mut self.state[self.channel];
        *lo += self.alpha[0] * (x - *lo);
        *hi += self.alpha[1] * (x - *hi);
        let y = self.gain[0] * *lo + self.gain[1] * (*hi - *lo) + self.gain[2] * (x - *hi);
        self.channel = (self.channel + 1) % self.state.len();
        Some(y)
    }
}
impl<S: Source> Source for Filter<S> {
    fn channels(&self) -> u16 {
        self.src.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.src.sample_rate()
    }
    fn current_span_len(&self) -> Option<usize> {
        self.src.current_span_len()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.src.total_duration()
    }
    fn try_seek(&mut self, p: Duration) -> Result<(), SeekError> {
        self.src.try_seek(p)?;
        self.channel = 0;
        self.state.fill([0.; 2]);
        Ok(())
    }
}
pub fn measure(path: &Path, t: Tone, cancel: &AtomicBool) -> Option<f32> {
    let src = Decoder::try_from(std::fs::File::open(path).ok()?).ok()?;
    let rate = src.sample_rate();
    let ch = src.channels() as u32;
    let mut meter = EbuR128::new(ch, rate, Mode::I | Mode::TRUE_PEAK).ok()?;
    let mut src = Filter::new(src, t);
    let mut buf = Vec::with_capacity(ch as usize * 4096);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        buf.clear();
        buf.extend(src.by_ref().take(ch as usize * 4096));
        if buf.is_empty() {
            break;
        }
        meter.add_frames_f32(&buf).ok()?;
    }
    let mut peak = 0f64;
    for i in 0..ch {
        peak = peak.max(meter.true_peak(i).ok()?)
    }
    let lufs = meter.loudness_global().ok()?;
    let db = if lufs.is_finite() {
        (-18. - lufs).min(20.)
    } else {
        0.
    };
    Some(10f64.powf(db.min(-2. - 20. * peak.log10()) / 20.) as f32)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tone_response() {
        let power = |hz: f32, t: Tone| {
            Filter::new(rodio::source::SineWave::new(hz), t)
                .skip(5000)
                .take(44100)
                .map(|v| v * v)
                .sum::<f32>()
        };
        let bass = Tone {
            bass: 6,
            ..Default::default()
        };
        let treble = Tone {
            high: 6,
            ..Default::default()
        };
        assert!(power(50., bass) > power(50., treble) * 3.);
        assert!(power(12000., treble) > power(12000., bass) * 2.);
    }
    #[test]
    fn levels() {
        let tmp = tempfile::tempdir().unwrap();
        let run = |level: f32| {
            let mut wav = Vec::new();
            let size = 96000u32;
            wav.extend(b"RIFF");
            wav.extend((size + 36).to_le_bytes());
            wav.extend(b"WAVEfmt ");
            for v in [16u32, 65537, 48000, 96000, 1048578] {
                wav.extend(v.to_le_bytes())
            }
            wav.extend(b"data");
            wav.extend(size.to_le_bytes());
            for n in 0..48000 {
                wav.extend(
                    ((n as f32 * std::f32::consts::TAU * 440. / 48000.)
                        .sin()
                        .mul_add(level, 0.) as i16)
                        .to_le_bytes(),
                )
            }
            let p = tmp.path().join("test.wav");
            std::fs::write(&p, wav).unwrap();
            assert!(measure(&p, Tone::default(), &AtomicBool::new(true)).is_none());
            measure(&p, Tone::default(), &AtomicBool::new(false)).unwrap()
        };
        let a = run(2500.);
        let b = run(25000.);
        assert!((a / b - 10.).abs() < 0.05);
        assert_eq!(run(0.), 1.);
        let path = tmp.path().join("test.wav");
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[48044..48046].copy_from_slice(&32767i16.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        let peak_gain = measure(&path, Tone::default(), &AtomicBool::new(false)).unwrap();
        assert!(peak_gain > 0. && peak_gain <= 0.795);
    }
}
