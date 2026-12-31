use super::*;
use anyhow::{Context, Result, ensure};
use std::time::{Duration, Instant};
use typeless_engine::Recognizer;

#[tauri::command]
pub fn terminal_response(window: tauri::WebviewWindow, id: usize, insert: bool) {
    if window.label() != "meter" {
        return;
    }
    let state = window.state::<State>();
    let mut request = state.terminal.lock().unwrap();
    if request.as_ref().is_some_and(|(pending, _)| *pending == id)
        && let Some((_, tx)) = request.take()
    {
        let _ = tx.send(insert);
    }
}

#[cfg(windows)]
fn confirm_terminal(app: &AppHandle) -> bool {
    use std::sync::atomic::AtomicUsize;
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let state = app.state::<State>();
    let (tx, rx) = std::sync::mpsc::channel();
    *state.terminal.lock().unwrap() = Some((id, tx));
    // Audio capture has ended. Keep the original UIA objects on this worker.
    let accepted = app.emit_to("meter", "terminal-confirm", id).is_ok()
        && rx.recv_timeout(Duration::from_secs(15)).unwrap_or(false);
    state.terminal.lock().unwrap().take();
    accepted
}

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
            Err(_) => notify(&handle, "Audio worker interrupted. Restart Typeless."),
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
        .map_err(|_| anyhow::anyhow!("Restart Typeless"))?;
    let phrases: Vec<_> = prefs
        .terms
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut session = if test {
        None
    } else {
        model
            .load(&root(app), &prefs.language)
            .context("Check your language pack in Languages")?;
        Some(model.start(&prefs.language, &phrases)?)
    };
    if state.stop.load(Ordering::Acquire) {
        return Ok("cancelled");
    }
    if let Some(t) = &target {
        t.validate()
            .context("Focus changed while preparing. Microphone stayed off.")?;
    }
    app.emit("phase", "opening")?;
    let hold = origin == Origin::Shortcut && prefs.hold;
    // The device must close on release even during a slow full-context pass.
    let (count, finish, max_level) = std::thread::scope(|scope| -> Result<_> {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(192);
        let capture = scope.spawn(|| capture_audio(app, &prefs, test, hold, tx));
        for pcm in rx {
            if let Some(stream) = session.as_mut() {
                stream.push(&pcm)?;
            }
        }
        capture
            .join()
            .map_err(|_| anyhow::anyhow!("Microphone worker interrupted"))?
    })?;
    if count == 0 {
        return Ok("cancelled");
    }
    ensure!(
        max_level >= 0.0001,
        "No input signal. Check mute or select a microphone in Preferences."
    );
    if let Some(s) = session {
        let text = s.finish();
        let ms = finish.elapsed().as_millis() as u64;
        ensure!(
            !text.trim().is_empty(),
            "No speech detected. Check your microphone and language."
        );
        if let Some(t) = target {
            #[cfg(windows)]
            if t.is_terminal() && (t.validate().is_err() || !confirm_terminal(app)) {
                app.emit_to(
                    "main",
                    "result",
                    (&text, ms, "Terminal typing skipped. Review your draft."),
                )?;
                return Ok("review");
            }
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
    app.emit_to(
        "main",
        "notice",
        format!(
            "Received {:.1} seconds of audio. Peak level {:.1} dBFS.",
            count as f64 / 16000.,
            20. * max_level.log10()
        ),
    )?;
    Ok("tested")
}

fn capture_audio(
    app: &AppHandle,
    prefs: &Prefs,
    test: bool,
    hold: bool,
    tx: std::sync::mpsc::SyncSender<Vec<f32>>,
) -> Result<(usize, Instant, f32)> {
    let meter = app
        .get_webview_window("meter")
        .context("Recording indicator closed")?;
    let mut opened = false;
    let start = Instant::now();
    let mut last = Instant::now();
    let mut peak = 0.0f32;
    let mut max_level = 0.0f32;
    let mut last_visibility_check = start;
    let state = app.state::<State>();
    let count = typeless_capture::record(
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
            max_level = max_level.max(peak);
            if last.elapsed() >= Duration::from_millis(70) {
                app.emit("level", peak)?;
                last = Instant::now();
                peak = 0.;
            }
            if !test {
                tx.try_send(pcm.to_vec()).map_err(|_| {
                    anyhow::anyhow!("Transcription fell behind. Incomplete audio discarded")
                })?;
            }
            Ok(())
        },
    )
    .map_err(|e| {
        anyhow::anyhow!("Capture stopped. {e}. Check the input device and permissions.")
    })?;
    let finish = Instant::now();
    app.emit("phase", "finishing")?;
    Ok((count, finish, max_level))
}
