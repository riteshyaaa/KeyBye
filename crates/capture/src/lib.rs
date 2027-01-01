//! Capture is opt-in. The caller must show an indicator before calling record.
mod quality;
use anyhow::{Context, Result, bail, ensure};
use cpal::{
    FromSample, Sample, SampleFormat, SizedSample, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
pub use quality::{Levels, NoiseFilter};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{RecvTimeoutError, sync_channel},
    },
    time::{Duration, Instant},
};

pub fn devices() -> Result<Vec<String>> {
    Ok(cpal::default_host()
        .input_devices()?
        .filter_map(|d| d.name().ok())
        .collect())
}

fn input(name: Option<&str>) -> Result<cpal::Device> {
    let host = cpal::default_host();
    match name {
        Some(n) => host
            .input_devices()?
            .find(|d| d.name().is_ok_and(|s| s == n)),
        None => host.default_input_device(),
    }
    .context("Microphone unavailable. Check input device and microphone access")
}

pub fn record(
    name: Option<&str>,
    stop: impl Fn() -> bool,
    consume: impl FnMut(&[f32]) -> Result<()>,
) -> Result<usize> {
    record_device(input(name)?, stop, consume)
}

/// Resolve the saved preference for each new recording. Only retry before
/// delivering audio, so an interrupted session never mixes microphones.
pub fn record_preferred(
    preferred: Option<&str>,
    stop: impl Fn() -> bool,
    mut selected: impl FnMut(&str),
    mut consume: impl FnMut(&[f32]) -> Result<()>,
) -> Result<usize> {
    let mut attempt = |name: Option<&str>, started: &mut bool| {
        let device = input(name)?;
        let label = device.name().unwrap_or_else(|_| "System default".into());
        record_device(device, &stop, |pcm| {
            if !*started && !pcm.is_empty() {
                *started = true;
                selected(&label);
            }
            consume(pcm)
        })
    };
    let mut started = false;
    match attempt(preferred, &mut started) {
        Err(_) if preferred.is_some() && !started && !stop() => attempt(None, &mut started),
        result => result,
    }
}

fn record_device(
    device: cpal::Device,
    stop: impl Fn() -> bool,
    mut consume: impl FnMut(&[f32]) -> Result<()>,
) -> Result<usize> {
    let format = device.default_input_config()?;
    let config = format.config();
    let mut convert = Converter::new(config.sample_rate.0)?;
    ensure!(config.channels > 0, "No input channels");
    let (tx, rx) = sync_channel::<Vec<f32>>(64);
    let failed = Arc::new(AtomicBool::new(false));
    fn open<T: SizedSample + Sample>(
        d: &cpal::Device,
        c: &StreamConfig,
        tx: std::sync::mpsc::SyncSender<Vec<f32>>,
        failed: Arc<AtomicBool>,
    ) -> Result<cpal::Stream>
    where
        f32: FromSample<T>,
    {
        let channels = c.channels as usize;
        let error = failed.clone();
        Ok(d.build_input_stream(
            c,
            move |data: &[T], _| {
                let mono = data
                    .chunks_exact(channels)
                    .map(|f| f.iter().map(|&x| x.to_sample::<f32>()).sum::<f32>() / channels as f32)
                    .collect();
                if tx.try_send(mono).is_err() {
                    failed.store(true, Ordering::Release);
                }
            },
            move |_| error.store(true, Ordering::Release),
            None,
        )?)
    }
    if stop() {
        return Ok(0);
    }
    let stream = match format.sample_format() {
        SampleFormat::F32 => open::<f32>(&device, &config, tx, failed.clone()),
        SampleFormat::I16 => open::<i16>(&device, &config, tx, failed.clone()),
        SampleFormat::U16 => open::<u16>(&device, &config, tx, failed.clone()),
        SampleFormat::I32 => open::<i32>(&device, &config, tx, failed.clone()),
        other => bail!("Unsupported microphone format {other}"),
    }?;
    stream.play()?;
    let mut last = Instant::now();
    let mut samples = 0;
    let mut deliver = |data: &[f32]| -> Result<()> {
        samples += data.len();
        consume(data)
    };
    while !stop() {
        ensure!(
            !failed.load(Ordering::Acquire),
            "Microphone error or processing too slow. Discarded incomplete recording"
        );
        match rx.recv_timeout(Duration::from_millis(25)) {
            Ok(data) => {
                last = Instant::now();
                deliver(&convert.push(&data))?
            }
            Err(RecvTimeoutError::Timeout) if last.elapsed() < Duration::from_secs(3) => {}
            _ => bail!("Microphone stopped responding"),
        }
    }
    drop(stream);
    ensure!(!failed.load(Ordering::Acquire), "Audio stream interrupted");
    for data in rx.try_iter() {
        deliver(&convert.push(&data))?;
    }
    deliver(&convert.flush())?;
    Ok(samples)
}

// Windowed sinc with 128 fractional phases. The integer phase accumulator avoids
// drifting across device callbacks at non-integral ratios such as 44.1 kHz.
const HALF: usize = 32;
const OUT: usize = 16000;
pub struct Converter {
    rate: usize,
    buffer: Vec<f32>,
    phase: usize,
    filters: Vec<[f32; HALF * 2]>,
}
impl Converter {
    pub fn new(rate: u32) -> Result<Self> {
        ensure!(
            (8000..=192000).contains(&rate),
            "Unsupported sample rate {rate}"
        );
        let cutoff = 0.92 * (OUT as f32 / rate as f32).min(1.);
        let filters = (0..128)
            .map(|phase| {
                let mut taps: [f32; HALF * 2] = std::array::from_fn(|i| {
                    let x =
                        (i as f32 - HALF as f32 + 1. - phase as f32 / 128.) * std::f32::consts::PI;
                    let sinc = if x == 0. {
                        cutoff
                    } else {
                        (x * cutoff).sin() / x
                    };
                    sinc * (0.5 + 0.5 * (x / HALF as f32).cos())
                });
                let norm = taps.iter().sum::<f32>();
                for w in &mut taps {
                    *w /= norm;
                }
                taps
            })
            .collect();
        Ok(Self {
            rate: rate as usize,
            buffer: vec![0.; HALF - 1],
            phase: 0,
            filters,
        })
    }
    pub fn push(&mut self, mono: &[f32]) -> Vec<f32> {
        if self.rate == OUT {
            return mono.iter().map(|x| x.clamp(-1., 1.)).collect();
        }
        self.buffer.extend_from_slice(mono);
        let mut out = Vec::new();
        while self.phase / OUT + HALF * 2 <= self.buffer.len() {
            let row = &self.filters[(self.phase % OUT) * 128 / OUT];
            let v = self.buffer[self.phase / OUT..]
                .iter()
                .zip(row)
                .map(|(s, w)| s * w)
                .sum::<f32>();
            out.push(v.clamp(-1., 1.));
            self.phase += self.rate;
        }
        self.buffer.drain(..self.phase / OUT);
        self.phase %= OUT;
        out
    }
    pub fn flush(mut self) -> Vec<f32> {
        if self.rate == OUT {
            Vec::new()
        } else {
            self.push(&[0.; HALF])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_duration_and_gain() {
        for rate in [8000, 16000, 44100, 48000, 96000, 192000] {
            let mut r = Converter::new(rate).unwrap();
            let mut out: Vec<_> = vec![0.4; rate as usize]
                .chunks(131)
                .flat_map(|c| r.push(c))
                .collect();
            out.extend(r.flush());
            assert_eq!(out.len(), 16000);
            assert!(out[100..15900].iter().all(|x| (x - 0.4).abs() < 0.001));
        }
    }
    #[test]
    fn rejects_alias() {
        let wave: Vec<_> = (0..4800)
            .map(|i| (i as f32 * std::f32::consts::FRAC_PI_2).sin())
            .collect();
        let out = Converter::new(48000).unwrap().push(&wave);
        assert!(out[50..].iter().all(|x| x.abs() < 0.01));
    }
}
