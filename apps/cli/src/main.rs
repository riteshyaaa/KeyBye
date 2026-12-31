use anyhow::{Result, bail, ensure};
use std::{
    env, fs,
    path::Path,
    time::{Duration, Instant},
};
use typeless_capture::{Converter, record};
use typeless_download::fetch;
use typeless_engine::{RATE, Recognizer, Stream, Tiny, catalog, for_language, vad};

const HELP: &str = "Typeless  ·  Offline voice typing

  typeless list
  typeless fetch LANG             Download or resume a verified pack and VAD
  typeless devices
  typeless meter SECONDS          Microphone level only
  typeless wav LANG FILE          Transcribe a PCM WAV
  typeless mic LANG SECONDS       Record and transcribe locally

TYPELESS_MODELS selects the model directory (default ./models).
TYPELESS_MIC selects a device by name. TYPELESS_TERMS selects a UTF-8
file with one vocabulary phrase per line. TYPELESS_PREVIEW=1 shows partials.";

fn wav(path: &str, stream: &mut dyn Stream) -> Result<usize> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let mut rate = Converter::new(spec.sample_rate)?;
    let n = spec.channels as usize;
    ensure!((1..=32).contains(&n), "Invalid channel count");
    let mut feed = |data: &[f32]| -> Result<()> {
        if let Some(text) = stream.push(data)?
            && env::var("TYPELESS_PREVIEW").as_deref() == Ok("1")
        {
            eprintln!("{text}")
        }
        Ok(())
    };
    let mut samples = 0;
    let mut chunk = Vec::with_capacity(2048);
    let mut value = 0.;
    let mut index = 0;
    let scale = 2f32.powi(spec.bits_per_sample as i32 - 1);
    let input: Box<dyn Iterator<Item = hound::Result<f32>> + '_> = match spec.sample_format {
        hound::SampleFormat::Float => Box::new(reader.samples::<f32>()),
        hound::SampleFormat::Int => {
            Box::new(reader.samples::<i32>().map(|r| r.map(|v| v as f32 / scale)))
        }
    };
    for sample in input {
        let s = sample?;
        ensure!(s.is_finite(), "Non-finite WAV sample");
        value += s.clamp(-1., 1.);
        index += 1;
        if index == n {
            chunk.push(value / n as f32);
            index = 0;
            value = 0.;
            if chunk.len() == 2048 {
                let pcm = rate.push(&chunk);
                feed(&pcm)?;
                samples += pcm.len();
                chunk.clear();
            }
        }
    }
    ensure!(index == 0, "Incomplete WAV frame");
    let mut pcm = rate.push(&chunk);
    pcm.extend(rate.flush());
    feed(&pcm)?;
    Ok(samples + pcm.len())
}

fn mic(seconds: &str, mut stream: Option<&mut dyn Stream>) -> Result<usize> {
    let duration = Duration::from_secs(seconds.parse()?);
    ensure!(!duration.is_zero(), "Enter a positive duration");
    let mut peak = 0f32;
    eprintln!("● MICROPHONE ON  ·  {seconds} s  ·  Ctrl+C to stop");
    let start = Instant::now();
    let result = record(
        env::var("TYPELESS_MIC").ok().as_deref(),
        || start.elapsed() >= duration,
        |pcm| {
            if let Some(s) = &mut stream {
                if let Some(text) = s.push(pcm)?
                    && env::var("TYPELESS_PREVIEW").as_deref() == Ok("1")
                {
                    eprintln!("{text}")
                }
            } else {
                for v in pcm {
                    peak = peak.max(v.abs());
                }
            }
            Ok(())
        },
    );
    eprintln!("Microphone off");
    if stream.is_none() {
        eprintln!(
            "{} samples, peak {:.1} dBFS",
            result.as_ref().copied().unwrap_or(0),
            20. * peak.log10()
        );
    }
    result
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let root = env::var_os("TYPELESS_MODELS").unwrap_or_else(|| "models".into());
    let root = Path::new(&root);
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] | ["--help"] | ["help"] => println!("{HELP}"),
        ["list"] => {
            for pack in catalog() {
                let state = if pack.verify(&root.join(pack.file)).is_ok() {
                    "verified"
                } else {
                    "missing or invalid"
                };
                println!(
                    "{:<19} {:>5.1} MiB   {}   {}",
                    state,
                    pack.size as f64 / 1048576.,
                    pack.name,
                    pack.codes
                );
            }
        }
        ["fetch", lang] => {
            let pack = for_language(lang)?;
            fetch(root, vad())?;
            fetch(root, pack)?;
        }
        ["devices"] => {
            for name in typeless_capture::devices()? {
                println!("{name}")
            }
        }
        ["meter", secs] => {
            ensure!(mic(secs, None)? > 0, "No microphone samples received");
        }
        [mode @ ("mic" | "wav"), lang, arg] => {
            let terms = env::var_os("TYPELESS_TERMS")
                .map(fs::read_to_string)
                .transpose()?
                .unwrap_or_default();
            let phrases: Vec<_> = terms
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            let init = Instant::now();
            let mut engine = Tiny::default();
            engine.load(root, lang)?;
            let mut stream = engine.start(lang, &phrases)?;
            eprintln!(
                "Initialized in {:.1} ms · {:?}",
                init.elapsed().as_secs_f64() * 1000.,
                engine.languages()
            );
            let start = Instant::now();
            let count = if *mode == "wav" {
                wav(arg, &mut *stream)?
            } else {
                mic(arg, Some(&mut *stream))?
            };
            ensure!(count > 0, "No audio received");
            let stop = Instant::now();
            let result = stream.finish();
            let elapsed = start.elapsed().as_secs_f64();
            let duration = count as f64 / RATE as f64;
            eprintln!(
                "Audio {duration:.3} s · finalization {:.1} ms",
                stop.elapsed().as_secs_f64() * 1000.
            );
            if *mode == "wav" {
                eprintln!(
                    "Decode {:.1} ms · RTF {:.4}",
                    elapsed * 1000.,
                    elapsed / duration
                );
            }
            println!("{result}");
        }
        _ => bail!("{HELP}"),
    }
    Ok(())
}
