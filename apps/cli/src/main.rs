use anyhow::{Result, bail, ensure};
use keybye_capture::{Converter, Levels, NoiseFilter, record};
use keybye_download::fetch;
use keybye_engine::{RATE, Recognizer, Stream, Tiny, catalog, for_language, vad};
use std::{
    env, fs,
    path::Path,
    time::{Duration, Instant},
};

const HELP: &str = "KeyBye  ·  Offline voice typing

  keybye list
  keybye fetch LANG             Download or resume a verified pack and VAD
  keybye fetch grammar          Download optional English neural grammar (Windows)
  keybye correct en             Correct text from stdin, one line at a time
  keybye devices
  keybye meter SECONDS          Microphone level only
  keybye wav LANG FILE          Transcribe a PCM WAV
  keybye mic LANG SECONDS       Record and transcribe locally

KEYBYE_MODELS selects the model directory (default ./models).
KEYBYE_MIC selects a device by name. KEYBYE_TERMS selects a UTF-8
file with one vocabulary phrase per line. KEYBYE_PREVIEW=1 shows partials.
KEYBYE_DENOISE=1 reduces rumble and quiet background noise.
KEYBYE_GRAMMAR=1 enables neural English correction on Windows.
KEYBYE_CLEAN=1 removes simple English fillers and repeats in final text.
KEYBYE_REPLACEMENTS reads a UTF-8 file of phrase => spelling rules.
Set KEYBYE_SPELLING, KEYBYE_DEVELOPER or KEYBYE_CONTEXTUAL to 1 to enable
preferred spellings, developer terms or English word-choice correction.";

struct Input<'a> {
    stream: &'a mut dyn Stream,
    filter: Option<NoiseFilter>,
    preview: bool,
}

impl Input<'_> {
    fn feed(&mut self, pcm: &[f32]) -> Result<()> {
        let mut filtered;
        let audio = if let Some(filter) = &mut self.filter {
            filtered = pcm.to_vec();
            filter.apply(&mut filtered);
            &filtered[..]
        } else {
            pcm
        };
        if let Some(text) = self.stream.push(audio)?
            && self.preview
        {
            eprintln!("{text}");
        }
        Ok(())
    }
}

fn wav(path: &str, speech: &mut Input<'_>) -> Result<usize> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let mut rate = Converter::new(spec.sample_rate)?;
    let n = spec.channels as usize;
    ensure!((1..=32).contains(&n), "Invalid channel count");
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
                speech.feed(&pcm)?;
                samples += pcm.len();
                chunk.clear();
            }
        }
    }
    ensure!(index == 0, "Incomplete WAV frame");
    let mut pcm = rate.push(&chunk);
    pcm.extend(rate.flush());
    speech.feed(&pcm)?;
    Ok(samples + pcm.len())
}

fn mic(seconds: &str, mut stream: Option<&mut Input<'_>>) -> Result<usize> {
    let duration = Duration::from_secs(seconds.parse()?);
    ensure!(!duration.is_zero(), "Enter a positive duration");
    let mut levels = Levels::default();
    eprintln!("● MICROPHONE ON  ·  {seconds} s  ·  Ctrl+C to stop");
    let start = Instant::now();
    let result = record(
        env::var("KEYBYE_MIC").ok().as_deref(),
        || start.elapsed() >= duration,
        |pcm| {
            if let Some(s) = &mut stream {
                s.feed(pcm)?;
            } else {
                levels.observe(pcm);
            }
            Ok(())
        },
    );
    eprintln!("Microphone off");
    if stream.is_none() {
        eprintln!(
            "{} samples. {}",
            result.as_ref().copied().unwrap_or(0),
            levels.report()
        );
    }
    result
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let root = env::var_os("KEYBYE_MODELS").unwrap_or_else(|| "models".into());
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
        ["fetch", "grammar"] => {
            ensure!(cfg!(windows), "Grammar requires Windows");
            keybye_download::fetch_grammar(root)?;
        }
        ["correct", "en"] => {
            let mut grammar = keybye_engine::grammar::Grammar::default();
            grammar.load(root)?;
            let vocab = keybye_engine::Vocabulary::default();
            for line in std::io::stdin().lines() {
                println!("{}", grammar.correct(&line?, &vocab)?);
            }
        }
        ["fetch", lang] => {
            let pack = for_language(lang)?;
            fetch(root, vad())?;
            fetch(root, pack)?;
        }
        ["devices"] => {
            for name in keybye_capture::devices()? {
                println!("{name}")
            }
        }
        ["meter", secs] => {
            ensure!(mic(secs, None)? > 0, "No microphone samples received");
        }
        [mode @ ("mic" | "wav"), lang, arg] => {
            let file = |name: &str| {
                env::var_os(name)
                    .map(fs::read_to_string)
                    .transpose()
                    .map(Option::unwrap_or_default)
            };
            let enabled = |name: &str| env::var(name).as_deref() == Ok("1");
            let vocabulary = keybye_engine::Vocabulary::new(
                &file("KEYBYE_TERMS")?,
                &file("KEYBYE_REPLACEMENTS")?,
                enabled("KEYBYE_DEVELOPER"),
                enabled("KEYBYE_SPELLING"),
            )?;
            let phrases = vocabulary.hints();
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
            let mut input = Input {
                stream: &mut *stream,
                filter: (env::var("KEYBYE_DENOISE").as_deref() == Ok("1"))
                    .then(NoiseFilter::default),
                preview: env::var("KEYBYE_PREVIEW").as_deref() == Ok("1"),
            };
            let count = if *mode == "wav" {
                wav(arg, &mut input)?
            } else {
                mic(arg, Some(&mut input))?
            };
            ensure!(count > 0, "No audio received");
            let stop = Instant::now();
            let result = stream.finish();
            let result = vocabulary.format(
                &result,
                lang,
                enabled("KEYBYE_CLEAN"),
                enabled("KEYBYE_CONTEXTUAL"),
            );
            let result = if enabled("KEYBYE_GRAMMAR") && lang.eq_ignore_ascii_case("en") {
                let mut grammar = keybye_engine::grammar::Grammar::default();
                grammar.load(root)?;
                grammar.correct(&result, &vocabulary)?
            } else {
                result
            };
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
