#![windows_subsystem = "windows"]
mod audio;
mod widget;
use keybye_engine::grammar::{self, Grammar};
use keybye_engine::{Tiny, catalog, for_language, vad};
use keybye_target as platform;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{
    AppHandle, Emitter, Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Prefs {
    language: String,
    device: String,
    #[serde(default)]
    noise_reduction: bool,
    #[serde(default)]
    clean_text: bool,
    shortcut: String,
    hold: bool,
    terms: String,
    #[serde(default)]
    replacements: String,
    #[serde(default)]
    developer: bool,
    #[serde(default)]
    spelling: bool,
    #[serde(default)]
    contextual: bool,
    #[serde(default)]
    grammar: bool,
    dark: bool,
    enabled: bool,
    #[serde(default)]
    note_key: String,
    startup: bool,
}

impl Prefs {
    fn vocabulary(&self) -> anyhow::Result<keybye_engine::Vocabulary> {
        keybye_engine::Vocabulary::new(
            &self.terms,
            &self.replacements,
            self.developer,
            self.spelling,
        )
    }

    fn format(&self, vocab: &keybye_engine::Vocabulary, text: &str) -> String {
        vocab.format(text, &self.language, self.clean_text, self.contextual)
    }
}

#[tauri::command]
fn grammar_installed(app: AppHandle) -> bool {
    cfg!(windows) && grammar::installed(&root(&app))
}

fn correct(
    app: &AppHandle,
    prefs: &Prefs,
    vocab: &keybye_engine::Vocabulary,
    text: &str,
) -> anyhow::Result<String> {
    if !prefs.grammar || prefs.language != "en" {
        return Ok(text.to_owned());
    }
    let state = app.state::<State>();
    let mut model = state
        .grammar
        .lock()
        .map_err(|_| anyhow::anyhow!("Restart KeyBye"))?;
    model.load(&root(app))?;
    model.correct(text, vocab)
}

#[tauri::command]
async fn preview_dictation(app: AppHandle, prefs: Prefs, text: String) -> Result<String, String> {
    if text.len() > 4096 {
        return Err("Preview up to 4096 bytes".into());
    }
    let vocab = prefs.vocabulary().map_err(|e| e.to_string())?;
    let formatted = prefs.format(&vocab, &text);
    tauri::async_runtime::spawn_blocking(move || {
        correct(&app, &prefs, &vocab, &formatted).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            language: "en".into(),
            device: String::new(),
            noise_reduction: false,
            clean_text: false,
            shortcut: "Ctrl+Alt+D".into(),
            hold: false,
            terms: String::new(),
            replacements: String::new(),
            developer: false,
            spelling: false,
            contextual: false,
            grammar: false,
            dark: false,
            enabled: false,
            note_key: String::new(),
            startup: false,
        }
    }
}

#[derive(Default)]
struct State {
    prefs: Mutex<Prefs>,
    engine: Mutex<Tiny>,
    grammar: Mutex<Grammar>,
    busy: AtomicBool,
    stop: AtomicBool,
    downloading: AtomicBool,
    dock: Mutex<widget::Dock>,
    hotkey_hold: AtomicBool,
    configuring: AtomicBool,
}

#[tauri::command]
fn desktop_env() -> &'static str {
    #[cfg(target_os = "linux")]
    if !platform::x11_session() {
        return "wayland";
    }
    std::env::consts::OS
}

fn startup(_app: &AppHandle, enable: bool) -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        platform::startup(enable)
    }
    #[cfg(not(windows))]
    {
        use tauri_plugin_autostart::ManagerExt;
        let manager = _app.autolaunch();
        if enable {
            manager.enable()?
        } else {
            manager.disable()?
        }
        Ok(())
    }
}

fn root(app: &AppHandle) -> PathBuf {
    std::env::var_os("KEYBYE_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            app.path()
                .app_local_data_dir()
                .expect("Local app data unavailable")
                .join("models")
        })
}
fn settings(app: &AppHandle) -> PathBuf {
    std::env::var_os("KEYBYE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            app.path()
                .app_local_data_dir()
                .expect("Local app data unavailable")
        })
        .join("settings.json")
}

fn import_previous_data(app: &AppHandle) -> anyhow::Result<bool> {
    let current = app.path().app_local_data_dir()?;
    let previous = current.with_file_name("org.typeless.dictation");
    let copy = |file: &std::path::Path| -> anyhow::Result<bool> {
        let source = previous.join(file);
        let destination = current.join(file);
        if !source.is_file() || destination.exists() {
            return Ok(false);
        }
        fs::create_dir_all(destination.parent().expect("Data directory"))?;
        let temporary = destination.with_extension("import");
        fs::copy(source, &temporary)?;
        fs::rename(temporary, destination)?;
        Ok(true)
    };
    let models = current.join("models");
    if std::env::var_os("KEYBYE_MODELS").is_none()
        && !models.exists()
        && previous.join("models").is_dir()
    {
        let staging = current.join("models.import");
        fs::create_dir_all(&staging)?;
        for pack in catalog().chain(std::iter::once(vad())) {
            let source = previous.join("models").join(pack.file);
            if source.is_file() {
                fs::copy(source, staging.join(pack.file))?;
            }
        }
        fs::rename(staging, models)?;
    }
    if std::env::var_os("KEYBYE_CONFIG_DIR").is_some() {
        return Ok(false);
    }
    copy(std::path::Path::new("widget.json"))?;
    copy(std::path::Path::new("settings.json"))
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn notify(app: &AppHandle, msg: &str) {
    let _ = app.emit_to("main", "notice", msg);
    let _ = app.emit_to("meter", "problem", msg);
}

fn shortcuts(p: &Prefs) -> Vec<&str> {
    let mut keys = Vec::new();
    if p.enabled {
        keys.push(p.shortcut.as_str());
    }
    if !p.note_key.is_empty() {
        keys.push(p.note_key.as_str());
    }
    keys
}

fn matches_key(value: &str, key: &tauri_plugin_global_shortcut::Shortcut) -> bool {
    !value.is_empty()
        && value
            .parse::<tauri_plugin_global_shortcut::Shortcut>()
            .as_ref()
            .ok()
            == Some(key)
}

#[tauri::command]
fn preferences(app: AppHandle) -> Prefs {
    app.state::<State>().prefs.lock().unwrap().clone()
}

#[tauri::command]
async fn configure(app: AppHandle, prefs: Prefs) -> Result<(), String> {
    let state = app.state::<State>();
    if state.configuring.swap(true, Ordering::AcqRel) {
        return Err("Already saving preferences".into());
    }
    let result = save_preferences(&app, prefs);
    state.configuring.store(false, Ordering::Release);
    result
}

fn save_preferences(app: &AppHandle, prefs: Prefs) -> Result<(), String> {
    let state = app.state::<State>();
    if state.busy.load(Ordering::Acquire) {
        return Err("Stop recording first".into());
    }
    prefs.vocabulary().map_err(|e| e.to_string())?;
    let pack = for_language(&prefs.language).map_err(|e| e.to_string())?;
    if prefs.enabled || !prefs.note_key.is_empty() {
        if desktop_env() == "wayland" {
            return Err("Use Record here under Wayland".into());
        }
        for file in [vad(), pack] {
            file.verify(&root(app).join(file.file))
                .map_err(|e| e.to_string())?;
        }
    }
    let old = preferences(app.clone());
    if !prefs.note_key.is_empty() {
        let letter = prefs.note_key.strip_prefix("Ctrl+Alt+Shift+").unwrap_or("");
        if letter.len() != 1 || !letter.as_bytes()[0].is_ascii_uppercase() {
            return Err("Invalid note shortcut".into());
        }
    }
    let keys: Vec<_> = prefs.shortcut.split('+').collect();
    if keys.len() != 3
        || !matches!(keys[0], "Ctrl" | "Alt")
        || !matches!(keys[1], "Alt" | "Shift")
        || keys[0] == keys[1]
        || keys[2].len() != 1
        || !keys[2].as_bytes()[0].is_ascii_uppercase()
    {
        return Err("Choose two modifiers and a letter".into());
    }
    let previous = shortcuts(&old);
    let next = shortcuts(&prefs);
    let mut added: Vec<&str> = vec![];
    for &key in next.iter().filter(|k| !previous.contains(k)) {
        if let Err(e) = app.global_shortcut().register(key) {
            for k in added {
                let _ = app.global_shortcut().unregister(k);
            }
            return Err(format!("Shortcut unavailable. {e}"));
        }
        added.push(key);
    }
    let save = || -> anyhow::Result<()> {
        let path = settings(app);
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&prefs)?)?;
        if old.startup != prefs.startup {
            startup(app, prefs.startup)?;
        }
        if let Err(e) = fs::rename(tmp, path) {
            if old.startup != prefs.startup {
                let _ = startup(app, old.startup);
            }
            return Err(e.into());
        }
        Ok(())
    };
    if let Err(e) = save() {
        for k in added {
            let _ = app.global_shortcut().unregister(k);
        }
        return Err(e.to_string());
    }
    for &key in previous.iter().filter(|k| !next.contains(k)) {
        let _ = app.global_shortcut().unregister(key);
    }
    if !prefs.grammar || prefs.language != "en" {
        *state.grammar.lock().map_err(|_| "Restart KeyBye")? = Grammar::default();
    }
    *state.prefs.lock().unwrap() = prefs;
    let _ = app.emit_to("meter", "bindings-changed", ());
    Ok(())
}

#[tauri::command]
async fn devices() -> Result<Vec<String>, String> {
    keybye_capture::devices().map_err(|e| e.to_string())
}

#[tauri::command]
async fn packs(app: AppHandle) -> Vec<(String, String, u64, bool)> {
    let dir = root(&app);
    let speech = vad().verify(&dir.join(vad().file)).is_ok();
    catalog()
        .skip(1)
        .map(|p| {
            (
                p.name.into(),
                p.codes.into(),
                p.size,
                speech && p.verify(&dir.join(p.file)).is_ok(),
            )
        })
        .collect()
}

#[tauri::command]
fn installer_setup() -> bool {
    static CHECKED: AtomicBool = AtomicBool::new(false);
    !CHECKED.swap(true, Ordering::Relaxed) && std::env::args().any(|a| a == "--setup-english")
}

#[tauri::command]
fn download_progress(app: AppHandle, language: String) -> Result<(u64, u64), String> {
    let files = if language == "grammar" {
        grammar::FILES.to_vec()
    } else {
        vec![vad(), for_language(&language).map_err(|e| e.to_string())?]
    };
    let mut dir = root(&app);
    if language == "grammar" {
        dir = dir.join("grammar");
    }
    let mut bytes = 0;
    let mut total = 0;
    for p in files {
        total += p.size;
        let path = dir.join(p.file);
        let file = fs::metadata(path.with_extension("gz.part")).or_else(|_| fs::metadata(path));
        bytes += file.map_or(0, |m| m.len().min(p.size));
    }
    Ok((bytes, total))
}

#[tauri::command]
async fn download(app: AppHandle, language: String) -> Result<(), String> {
    let state = app.state::<State>();
    if state.downloading.swap(true, Ordering::AcqRel) {
        return Err("A download is already running".into());
    }
    let dir = root(&app);
    let res = tauri::async_runtime::spawn_blocking(move || {
        if language == "grammar" && cfg!(windows) {
            return keybye_download::fetch_grammar(&dir);
        }
        let pack = for_language(&language)?;
        for p in [vad(), pack] {
            keybye_download::fetch(&dir, p)?;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await;
    state.downloading.store(false, Ordering::Release);
    res.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

#[tauri::command]
fn record(app: AppHandle, test: bool) {
    audio::toggle(
        &app,
        if test {
            audio::Origin::Test
        } else {
            audio::Origin::Main
        },
    )
}

#[tauri::command]
fn stop(app: AppHandle) {
    app.state::<State>().stop.store(true, Ordering::Release)
}

fn main() {
    let builder = tauri::Builder::default().manage(State::default());
    #[cfg(not(windows))]
    let builder = builder.plugin(tauri_plugin_autostart::init(
        tauri_plugin_autostart::MacosLauncher::LaunchAgent,
        Some(vec!["--tray"]),
    ));
    let builder = if desktop_env() == "wayland" {
        builder
    } else {
        builder.plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    let p = preferences(app.clone());
                    if matches_key(&p.note_key, shortcut) {
                        if event.state == ShortcutState::Pressed {
                            audio::toggle(app, audio::Origin::Note)
                        }
                        return;
                    }
                    if !p.enabled || !matches_key(&p.shortcut, shortcut) {
                        return;
                    }
                    if event.state == ShortcutState::Pressed {
                        audio::toggle(app, audio::Origin::Shortcut)
                    } else if app.state::<State>().hotkey_hold.load(Ordering::Acquire) {
                        stop(app.clone());
                    }
                })
                .build(),
        )
    };
    builder
        .setup(|app| {
            let handle = app.handle();
            let imported_settings = import_previous_data(handle)?;
            let mut p: Prefs = fs::read(settings(handle))
                .ok()
                .and_then(|data| serde_json::from_slice(&data).ok())
                .unwrap_or_default();
            if imported_settings && p.startup {
                startup(handle, true)?;
            }
            if desktop_env() == "wayland" {
                p.enabled = false;
                p.note_key.clear();
            }
            if p.enabled
                && handle
                    .global_shortcut()
                    .register(p.shortcut.as_str())
                    .is_err()
            {
                p.enabled = false;
            }
            if !p.note_key.is_empty()
                && handle
                    .global_shortcut()
                    .register(p.note_key.as_str())
                    .is_err()
            {
                p.note_key.clear();
            }
            *handle.state::<State>().prefs.lock().unwrap() = p;
            *handle.state::<State>().dock.lock().unwrap() = widget::load(handle);
            let widget = handle
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == "meter")
                .expect("Missing widget");
            tauri::WebviewWindowBuilder::from_config(handle, widget)?.build()?;
            // Never let the webview read temporary defaults before registration.
            let mut config = handle
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == "main")
                .expect("Missing main window")
                .clone();
            config.visible = !(std::env::args().any(|arg| arg == "--tray")
                && preferences(handle.clone()).enabled);
            tauri::WebviewWindowBuilder::from_config(handle, &config)?.build()?;
            let open = MenuItem::with_id(app, "open", "Open KeyBye", true, None::<&str>)?;
            let stop_item = MenuItem::with_id(app, "stop", "Stop recording", true, None::<&str>)?;
            let reset =
                MenuItem::with_id(app, "reset", "Reset widget position", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &stop_item, &reset, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .tooltip("KeyBye")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show(app),
                    "stop" => stop(app.clone()),
                    "reset" => {
                        let _ = app.emit_to("meter", "reset-dock", ());
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main"
                && let tauri::WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            desktop_env,
            widget::widget_layout,
            widget::widget_start,
            widget::widget_open,
            preferences,
            configure,
            preview_dictation,
            grammar_installed,
            devices,
            packs,
            installer_setup,
            download_progress,
            download,
            record,
            stop
        ])
        .run(tauri::generate_context!())
        .expect("Unable to start KeyBye");
}
