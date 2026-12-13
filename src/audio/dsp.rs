//! Audio-device side of the PCM queue. No HTTP, sleeps or waits inside next().
use super::{Controls, Session};
use rodio::Source;
use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::f32::consts::TAU;
use std::sync::{atomic::Ordering::Relaxed, mpsc, Arc};
use std::time::Duration;

const CENTERS: [f32; 6] = [60., 170., 400., 1000., 3500., 10000.];
const FFT_SIZE: usize = 1024;

#[derive(Clone, Copy, Default)]
struct Coefficients {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl Coefficients {
    // RBJ biquads, normalized by a0. Low/high shelves flank four peaking filters.
    fn new(index: usize, db: f32, rate: u32) -> Self {
        let frequency = CENTERS[index].min(rate as f32 * 0.45);
        let (sin, cos) = (TAU * frequency / rate as f32).sin_cos();
        let a = 10_f32.powf(db / 40.0);
        let p = a + 1.0;
        let m = a - 1.0;
        let s = (2.0 * a).sqrt() * sin;
        let alpha = sin / 2.2;
        let [b0, b1, b2, a0, a1, a2] = match index {
            0 => [
                a * (p - m * cos + s),
                2.0 * a * (m - p * cos),
                a * (p - m * cos - s),
                p + m * cos + s,
                -2.0 * (m + p * cos),
                p + m * cos - s,
            ],
            5 => [
                a * (p + m * cos + s),
                -2.0 * a * (m + p * cos),
                a * (p + m * cos - s),
                p - m * cos + s,
                2.0 * (m - p * cos),
                p - m * cos - s,
            ],
            _ => [
                1.0 + alpha * a,
                -2.0 * cos,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos,
                1.0 - alpha / a,
            ],
        };
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn filter(self, sample: f32, state: &mut [f32; 2]) -> f32 {
        let out = self.b0 * sample + state[0];
        state[0] = self.b1 * sample - self.a1 * out + state[1];
        state[1] = self.b2 * sample - self.a2 * out;
        out
    }
}

struct Meter {
    transform: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    data: Vec<Complex32>,
    scratch: Vec<Complex32>,
    index: usize,
}

impl Meter {
    fn new() -> Self {
        let transform = FftPlanner::<f32>::new().plan_fft_forward(FFT_SIZE);
        let window = (0..FFT_SIZE)
            .map(|i| 0.5 - 0.5 * (TAU * i as f32 / FFT_SIZE as f32).cos())
            .collect();
        Self {
            window,
            data: vec![Complex32::default(); FFT_SIZE],
            scratch: vec![Complex32::default(); transform.get_inplace_scratch_len()],
            transform,
            index: 0,
        }
    }

    fn feed(&mut self, mono: f32, session: &Session) {
        self.data[self.index] = Complex32::new(mono * self.window[self.index], 0.0);
        self.index += 1;
        if self.index != FFT_SIZE {
            return;
        }
        self.index = 0;
        self.transform
            .process_with_scratch(&mut self.data, &mut self.scratch);
        // Increasing bucket widths preserve resolution at the bass end.
        let edge = |i: usize| 1 + i + (FFT_SIZE / 2 - 64) * i * i / (64 * 64);
        for (i, bin) in session.levels.iter().enumerate() {
            let peak = self.data[edge(i)..edge(i + 1)]
                .iter()
                .map(|c| c.norm_sqr())
                .fold(0.0, f32::max);
            let amplitude = 4.0 * peak.sqrt() / FFT_SIZE as f32;
            let value = (1.0 + amplitude.max(1e-5).log10() / 3.2).clamp(0.0, 1.0);
            let previous = f32::from_bits(bin.load(Relaxed));
            bin.store(value.max(previous * 0.85).to_bits(), Relaxed);
        }
    }
}

pub(super) struct RadioSource {
    rate: u32,
    channels: u16,
    input: mpsc::Receiver<Box<[f32]>>,
    block: Box<[f32]>,
    cursor: usize,
    silence: usize,
    controls: Arc<Controls>,
    session: Arc<Session>,
    filters: [Coefficients; 6],
    history: Vec<[[f32; 2]; 6]>,
    gains: [f32; 6],
    flat: bool,
    headroom: f32,
    volume: f32,
    target: f32,
    channel: usize,
    mono: f32,
    frame: usize,
    meter: Meter,
}

impl RadioSource {
    pub(super) fn new(
        rate: u32,
        channels: u16,
        input: mpsc::Receiver<Box<[f32]>>,
        controls: Arc<Controls>,
        session: Arc<Session>,
    ) -> Self {
        let volume = f32::from_bits(controls.volume.load(Relaxed));
        Self {
            rate,
            channels,
            input,
            controls,
            session,
            volume,
            target: volume,
            block: Box::default(),
            cursor: 0,
            silence: 0,
            filters: Default::default(),
            history: vec![Default::default(); channels as usize],
            gains: [0.0; 6],
            flat: true,
            headroom: 1.0,
            channel: 0,
            mono: 0.0,
            frame: 0,
            meter: Meter::new(),
        }
    }

    fn controls(&mut self) {
        self.target = f32::from_bits(self.controls.volume.load(Relaxed));
        let mut changed = false;
        for (i, gain) in self.gains.iter_mut().enumerate() {
            let target = f32::from_bits(self.controls.eq[i].load(Relaxed));
            if target == *gain {
                continue;
            }
            let delta = target - *gain;
            *gain = if delta.abs() < 0.01 {
                target
            } else {
                *gain + 0.14 * delta
            };
            changed = true;
        }
        if changed {
            self.flat = self.gains.iter().all(|g| *g == 0.0);
            if self.flat {
                self.history.fill(Default::default());
            }
            self.filters = std::array::from_fn(|i| Coefficients::new(i, self.gains[i], self.rate));
            self.headroom = 10.0_f32.powf(-self.gains.iter().copied().fold(0.0, f32::max) / 20.0);
        }
    }

    fn sample(&mut self) -> Option<f32> {
        if self.cursor == self.block.len() && self.silence == 0 {
            match self.input.try_recv() {
                Ok(block) => {
                    self.block = block;
                    self.cursor = 0;
                }
                Err(mpsc::TryRecvError::Disconnected) => return None,
                Err(mpsc::TryRecvError::Empty) => self.silence = self.channels as usize * 64,
            }
        }
        if self.silence > 0 {
            self.silence -= 1;
            return Some(0.0);
        }
        let sample = self.block[self.cursor];
        self.cursor += 1;
        Some(if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        })
    }
}

impl Iterator for RadioSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.session.cancelled.load(Relaxed) {
            return None;
        }
        let mut sample = self.sample()?;
        if self.channel == 0 {
            if self.frame.is_multiple_of(128) {
                self.controls();
            }
            self.volume += (self.target - self.volume) * 0.005;
            if (self.volume - self.target).abs() < 1e-5 {
                self.volume = self.target;
            }
        }
        if !self.flat {
            sample *= self.headroom;
            for (filter, state) in self.filters.iter().zip(&mut self.history[self.channel]) {
                sample = filter.filter(sample, state);
            }
        }
        sample = (sample * self.volume).clamp(-1.0, 1.0);
        self.mono += sample;
        self.channel += 1;
        if self.channel == self.channels as usize {
            self.channel = 0;
            self.frame = self.frame.wrapping_add(1);
            self.meter
                .feed(self.mono / self.channels as f32, &self.session);
            self.mono = 0.0;
        }
        Some(sample)
    }
}

impl Source for RadioSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Audio;

    #[test]
    fn spectrum_follows_tone_and_volume_and_cancel_is_immediate() {
        let audio = Audio::new();
        let session = Arc::new(Session::default());
        let (tx, rx) = mpsc::sync_channel(1);
        let mut source = RadioSource::new(48000, 1, rx, audio.controls.clone(), session.clone());
        let tone: Vec<f32> = (0..8192)
            .map(|n| (TAU * n as f32 * 12. / 1024.).sin())
            .collect();
        tx.send(tone.into_boxed_slice()).unwrap();
        assert_eq!(source.by_ref().take(1024).count(), 1024);
        let levels: Vec<f32> = session
            .levels
            .iter()
            .map(|l| f32::from_bits(l.load(Relaxed)))
            .collect();
        assert!(levels.iter().all(|v| (0.0..=1.0).contains(v)));
        assert!(levels[..12].iter().any(|v| *v > 0.95));
        assert!(levels[40] < 0.1);
        audio.volume(0.0);
        assert!(source.nth(4095).unwrap().abs() < 0.001);
        session.cancelled.store(true, Relaxed);
        assert!(source.next().is_none());
    }

    #[test]
    fn equalizer_keeps_left_and_right_histories_separate() {
        let audio = Audio::new();
        audio.equalizer([5., 3., 1., 0., -3., 0.]);
        let (tx, rx) = mpsc::sync_channel(1);
        let mut source = RadioSource::new(
            44100,
            2,
            rx,
            audio.controls.clone(),
            Arc::new(Session::default()),
        );
        tx.send([0.3f32, 0.].repeat(4096).into_boxed_slice())
            .unwrap();
        drop(tx);
        let values = source.by_ref().collect::<Vec<_>>();
        assert_eq!(values.len(), 8192);
        assert!(values.iter().step_by(2).all(|v| v.is_finite()));
        assert!(values.iter().skip(1).step_by(2).all(|v| *v == 0.0));
    }
}
