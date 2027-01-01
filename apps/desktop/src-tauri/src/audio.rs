use super::*;
use anyhow::{Context, Result, ensure};
use keybye_capture::{Levels, NoiseFilter};
use keybye_engine::Recognizer;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub enum Origin {
    Main,
    Test,
    Shortcut,
    Dock,
    Note,
}

pub fn toggle(app: &AppHandle, origin: Origin) {
    let state = app.state::<State>();
    let hotkey_hold = origin == Origin::Shortcut && preferences(app.clone()).hold;
    if state.busy.swap(true, Ordering::AcqRel) {
        if !hotkey_hold {
            stop(app.clone())
        }
        return;
    }
    state.stop.store(false, Ordering::Release);
    state.hotkey_hold.store(hotkey_hold, Ordering::Release);
    let window = matches!(origin, Origin::Shortcut | Origin::Dock).then(platform::foreground);
    let handle = app.clone();
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(&handle, window, origin)
        }));
        let _ = handle.emit("phase", "idle");
        let state = handle.state::<State>();
        state.hotkey_hold.store(false, Ordering::Release);
        match result {
            Ok(Ok(outcome)) => {
                let _ = handle.emit_to("meter", "complete", outcome);
            }
            Ok(Err(e)) => notify(&handle, &format!("{e:#}")),
            Err(_) => notify(&handle, "Audio worker interrupted. Restart KeyBye."),
        }
        state.busy.store(false, Ordering::Release);
    });
}

fn run(app: &AppHandle, window: Option<isize>, origin: Origin) -> Result<&'static str> {
    let test = origin == Origin::Test;
    let state = app.state::<State>();
    let prefs = preferences(app.clone());
    #[cfg(windows)]
    let _apartment = platform::Apartment::enter()?;
    let target = window
        .map(platform::Target::capture)
        .transpose()
        .map_err(|e| {
            anyhow::anyhow!("Cannot confirm an editable field. {e}. Microphone stayed off.")
        })?;
    let meter = app
        .get_webview_window("meter")
        .context("Widget is unavailable")?;
    ensure!(
        meter.is_visible()? && !meter.is_minimized()?,
        "Show the widget before recording"
    );
    app.emit_to(
        "meter",
        "origin",
        if origin == Origin::Note {
            "note"
        } else if test {
            "test"
        } else {
            "dictation"
        },
    )?;
    app.emit("phase", "preparing")?;
    let mut model = state
        .engine
        .lock()
        .map_err(|_| anyhow::anyhow!("Restart KeyBye"))?;
    let vocabulary = prefs.vocabulary()?;
    let phrases = vocabulary.hints();
    let dir = root(app);
    if !test {
        for pack in [vad(), for_language(&prefs.language)?] {
            ensure!(
                dir.join(pack.file)
                    .metadata()
                    .is_ok_and(|m| m.len() == pack.size),
                "Check your language pack in Languages"
            );
        }
    }
    if state.stop.load(Ordering::Acquire) {
        return Ok("cancelled");
    }
    if let Some(t) = &target {
        t.validate()
            .context("Focus changed while preparing. Microphone stayed off.")?;
    }
    app.emit("phase", "opening")?;
    let hold = origin == Origin::Shortcut && prefs.hold;
    // Buffer up to ten seconds while loading or decoding. Close the mic on
    // release even when inference is still working through the queue.
    let (count, finish, levels, text) = std::thread::scope(|scope| -> Result<_> {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(500);
        let capture = scope.spawn(|| capture_audio(app, &prefs, test, hold, tx));
        let mut session = None;
        if !test {
            let prepare = model
                .load(&dir, &prefs.language)
                .and_then(|()| model.start(&prefs.language, &phrases));
            match prepare {
                Ok(mut stream) => {
                    let mut filter = NoiseFilter::default();
                    for mut pcm in rx {
                        if prefs.noise_reduction {
                            filter.apply(&mut pcm);
                        }
                        stream.push(&pcm)?;
                    }
                    session = Some(stream);
                }
                Err(error) => {
                    state.stop.store(true, Ordering::Release);
                    return Err(error.context("Check your language pack in Languages"));
                }
            }
        }
        let (count, finish, levels) = capture
            .join()
            .map_err(|_| anyhow::anyhow!("Microphone worker interrupted"))??;
        Ok((count, finish, levels, session.map(|stream| stream.finish())))
    })?;
    if count == 0 {
        return Ok("cancelled");
    }
    if let Some(text) = text {
        ensure!(levels.peak() >= 0.0001, "{}", levels.report());
        let formatted = prefs.format(&vocabulary, &text);
        let text = match super::correct(app, &prefs, &vocabulary, &formatted) {
            Ok(text) => text,
            Err(e) => {
                app.emit_to("main","result",(&formatted,finish.elapsed().as_millis() as u64,
                    format!("Grammar unavailable. Review the draft, repair the pack or disable grammar. {e}")))?;
                return Ok("review");
            }
        };
        let ms = finish.elapsed().as_millis() as u64;
        ensure!(
            !text.trim().is_empty(),
            "No speech detected. Check your microphone and language."
        );
        if let Some(t) = target {
            if let Err(e) = t.insert(&text) {
                app.emit_to(
                    "main",
                    "result",
                    (&text, ms, format!("Review before copying. {e}")),
                )?;
                return Ok("review");
            }
            app.emit_to("main", "result", ("", ms, "Sent to the active field"))?;
            return Ok("inserted");
        }
        app.emit_to(
            "main",
            "result",
            (
                &text,
                ms,
                if origin == Origin::Note {
                    "Voice note ready"
                } else {
                    "Ready to review"
                },
            ),
        )?;
        return Ok(if origin == Origin::Note {
            "note"
        } else {
            "draft"
        });
    }
    app.emit_to("main", "notice", levels.report())?;
    Ok("tested")
}

fn capture_audio(
    app: &AppHandle,
    prefs: &Prefs,
    test: bool,
    hold: bool,
    tx: std::sync::mpsc::SyncSender<Vec<f32>>,
) -> Result<(usize, Instant, Levels)> {
    let meter = app
        .get_webview_window("meter")
        .context("Recording indicator closed")?;
    let mut opened = false;
    let start = Instant::now();
    let mut last = Instant::now();
    let mut peak = 0.0f32;
    let mut levels = Levels::default();
    let mut pending = Vec::with_capacity(320);
    let mut last_visibility_check = start;
    let state = app.state::<State>();
    let count = keybye_capture::record_preferred(
        (!prefs.device.is_empty()).then_some(prefs.device.as_str()),
        || {
            state.stop.load(Ordering::Acquire)
                || {
                    #[cfg(windows)]
                    {
                        hold && platform::released(&prefs.shortcut)
                    }
                    #[cfg(not(windows))]
                    {
                        let _ = hold;
                        false
                    }
                }
                || (test && start.elapsed() >= Duration::from_secs(5))
        },
        |device| {
            let _ = app.emit_to("main", "active-input", device);
        },
        |pcm| {
            if !opened && !pcm.is_empty() {
                app.emit("phase", "listening")?;
                opened = true;
            }
            if last_visibility_check.elapsed() >= Duration::from_millis(400) {
                ensure!(
                    meter.is_visible()? && !meter.is_minimized()?,
                    "Recording stopped because the indicator was hidden"
                );
                last_visibility_check = Instant::now();
            }
            for sample in pcm {
                peak = peak.max(sample.abs());
            }
            levels.observe(pcm);
            if last.elapsed() >= Duration::from_millis(70) {
                app.emit("level", peak)?;
                last = Instant::now();
                peak = 0.;
            }
            if !test {
                queue_audio(&mut pending, pcm, &tx)?;
            }
            Ok(())
        },
    )
    .context("Capture stopped")?;
    let finish = Instant::now();
    app.emit("phase", "finishing")?;
    if !pending.is_empty() {
        tx.send(pending)
            .context("Transcription stopped before the final audio block")?;
    }
    Ok((count, finish, levels))
}

// Device callbacks vary in size. Give the inference queue a predictable
// duration and preserve the last partial block when the user stops.
fn queue_audio(
    pending: &mut Vec<f32>,
    mut pcm: &[f32],
    tx: &std::sync::mpsc::SyncSender<Vec<f32>>,
) -> Result<()> {
    const FRAME: usize = keybye_engine::RATE as usize / 50;
    while !pcm.is_empty() {
        let (part, rest) = pcm.split_at(pcm.len().min(FRAME - pending.len()));
        pending.extend_from_slice(part);
        pcm = rest;
        if pending.len() == FRAME {
            let block = std::mem::replace(pending, Vec::with_capacity(FRAME));
            tx.try_send(block).map_err(|_| {
                anyhow::anyhow!("Transcription fell behind. Incomplete audio discarded")
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "opens the default microphone for three seconds, run with --nocapture"]
    fn microphone_fallback_with_delayed_consumer() -> Result<()> {
        eprintln!("Microphone on for 3 seconds. Audio will be discarded.");
        let (tx, rx) = std::sync::mpsc::sync_channel(500);
        let mut pending = Vec::new();
        let mut selected = false;
        let start = Instant::now();
        let count = keybye_capture::record_preferred(
            Some("KeyBye intentionally missing device"),
            || start.elapsed() >= Duration::from_secs(3),
            |_| selected = true,
            |pcm| queue_audio(&mut pending, pcm, &tx),
        )?;
        eprintln!("Microphone off. Received {count} samples.");
        assert!(selected && count > 0);
        assert_eq!(
            rx.try_iter().map(|v| v.len()).sum::<usize>() + pending.len(),
            count
        );
        Ok(())
    }

    #[test]
    fn queue_preserves_irregular_callbacks_and_rejects_overflow() {
        let (tx, rx) = std::sync::mpsc::sync_channel(2);
        let input: Vec<_> = (0..713).map(|i| i as f32).collect();
        let mut pending = Vec::new();
        for part in input.chunks(89) {
            queue_audio(&mut pending, part, &tx).unwrap();
        }
        assert_eq!(pending.len(), 73);
        assert_eq!(
            rx.try_iter().flatten().chain(pending).collect::<Vec<_>>(),
            input
        );
        assert!(queue_audio(&mut Vec::new(), &[0.0; 960], &tx).is_err());
    }
}
