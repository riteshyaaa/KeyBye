//! Streaming measurements and optional filtering for 16 kHz mono audio.
#[derive(Default)]
pub struct Levels {
    peak: f32,
    sum_squares: f64,
    clipped: usize,
    samples: usize,
}

impl Levels {
    pub fn observe(&mut self, pcm: &[f32]) {
        for &x in pcm {
            self.peak = self.peak.max(x.abs());
            self.sum_squares += f64::from(x).powi(2);
            self.clipped += usize::from(x.abs() >= 0.999);
        }
        self.samples += pcm.len();
    }

    pub fn peak(&self) -> f32 {
        self.peak
    }

    pub fn report(&self) -> String {
        let rms = (self.sum_squares / self.samples.max(1) as f64).sqrt();
        let advice = if self.clipped * 1000 > self.samples {
            "Clipping detected. Reduce input volume."
        } else if self.peak < 0.0001 {
            "No signal. Check mute and the selected input."
        } else if self.peak < 0.025 {
            "Quiet input. Move closer or increase input volume."
        } else {
            "Input detected."
        };
        format!(
            "{advice} Peak {:.1} dBFS, RMS {:.1} dBFS.",
            20.0 * self.peak.max(1e-6).log10(),
            20.0 * rms.max(1e-6).log10()
        )
    }
}

/// Gentle rumble removal and downward expansion in quiet gaps. Never mute a
/// frame. State is per recording and independent of device callback size.
pub struct NoiseFilter {
    previous: f32,
    high: f32,
    envelope: f32,
    floor: f32,
    gain: f32,
}

impl Default for NoiseFilter {
    fn default() -> Self {
        Self {
            previous: 0.,
            high: 0.,
            envelope: 0.,
            floor: 0.001,
            gain: 1.,
        }
    }
}

impl NoiseFilter {
    pub fn apply(&mut self, pcm: &mut [f32]) {
        for sample in pcm {
            // Single-pole high-pass, 80 Hz at 16 kHz.
            self.high = 0.969 * (self.high + *sample - self.previous);
            self.previous = *sample;
            // Fast onset and ~80 ms hold protect initial consonants and tails.
            self.envelope = self.high.abs().max(self.envelope * 0.99922);
            // Track quiet background faster than rising speech. Limit the
            // threshold so a sustained vowel cannot drive the gate closed.
            let speed = if self.envelope < self.floor {
                0.0006
            } else {
                0.00005
            };
            self.floor += speed * (self.envelope.min(0.012) - self.floor);
            let ratio = self.envelope / self.floor.max(0.0005);
            let target = 0.32 + 0.68 * ((ratio - 1.1) / 1.5).clamp(0., 1.);
            let rate = if target > self.gain { 0.08 } else { 0.001 };
            self.gain += rate * (target - self.gain);
            *sample = (self.high * self.gain).clamp(-1., 1.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, amplitude: f32) -> Vec<f32> {
        (0..64000)
            .map(|i| amplitude * (i as f32 * hz * std::f32::consts::TAU / 16000.).sin())
            .collect()
    }

    #[test]
    fn reduces_low_rumble_and_quiet_background_but_preserves_loud_speech_band() {
        for (hz, amplitude, low, high) in [
            (30., 0.2, 0.2, 0.45),
            (1000., 0.004, 0.2, 0.5),
            (1000., 0.2, 0.93, 1.02),
        ] {
            let original = tone(hz, amplitude);
            let mut filtered = original.clone();
            let mut filter = NoiseFilter::default();
            for chunk in filtered.chunks_mut(137) {
                filter.apply(chunk);
            }
            let energy = |v: &[f32]| v[48000..].iter().map(|x| x * x).sum::<f32>();
            let gain = (energy(&filtered) / energy(&original)).sqrt();
            assert!((low..high).contains(&gain), "{hz} Hz gain {gain}");
            let mut whole = original;
            NoiseFilter::default().apply(&mut whole);
            assert_eq!(filtered, whole);
        }
    }

    #[test]
    fn reports_clipping_and_quiet_input() {
        let mut levels = Levels::default();
        levels.observe(&[0.001; 1600]);
        assert!(levels.report().contains("Quiet"));
        levels.observe(&[1.; 100]);
        assert!(levels.report().contains("Clipping"));
    }
}
