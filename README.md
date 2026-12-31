# Typeless

An experimental offline dictation client with a Rust TinyASR engine, a native microphone capture crate, a CLI and a Tauri 2 / React desktop app. This repository is under development. There is no hosted recognition service or account. See [verification status](docs/verification.md) before using it for important work.

## Windows development build

Use Windows x64 with WebView2, the Windows SDK, the MSVC C++ build tools, current stable MSVC Rust, Node 24 and npm. The development host used Rust 1.101.0. In PowerShell from the repository root run

```powershell
npm.cmd ci --prefix apps/desktop
npm.cmd run build --prefix apps/desktop
cargo build --release --locked
.\target\release\typeless-desktop.exe
```

The desktop executable embeds the local UI. This is a development binary, without a signed installer. If using an existing build, launch the last command directly.

For a live shortcut test, run `.\scripts\try-windows.ps1` from Windows PowerShell. It opens Typeless if needed and displays a disposable editor with instructions for your saved shortcut. The editor has no microphone access of its own and discards text on close.

1. In **Languages**, get a pack. The first install includes the speech detector. Downloads use the system curl and require Internet access. The app verifies the compressed files before loading them.
2. Select a language in **Dictation**. English uses the English/Russian/Ukrainian pack. Hindi and Marathi share one pack with Urdu. Select an individual code such as `hi` or `mr` and save. There is no validated Hinglish mode.
3. In Windows Settings under Privacy & security → Microphone, allow desktop apps. Choose an input device in **Preferences**, save, then use **Test input**. Test input reports signal strength without transcribing.
4. Choose **Record here** to review a local draft or enable the global shortcut. The initial combination is Ctrl+Alt+D. Change it if another app uses it. Press once to start in an editable field, wait for **Listening**, then press again to finish. In push-to-talk mode hold the full combination while speaking.
5. The indicator and tray menu can stop recording. A failed focus check prevents automatic typing. Review the draft manually if the target rejects insertion. The app cannot guarantee that an editor processed injected events. Closing the main window leaves Typeless in the tray. Use **Quit** there to exit.

The shortcut uses Windows UI Automation and Unicode input events. Some web editors, elevated windows, remote sessions and custom controls lack the required accessibility information. Target apps can sync text independently. Avoid secrets. See the [privacy policy](PRIVACY.md).

## Floating microphone

Hover over the green handle halfway down the right screen edge. Drag the striped grip to another height or monitor and release to dock at the nearest side. Use **Reset widget position** in the tray to return to the primary screen.

- Click inside a text box first. Click the mic, wait for the waveform and timer, speak, then click the square. In **Push to talk**, hold the mic and release to finish. The same mode applies to the dictation shortcut when enabled.
- Click the notebook to record a voice note. Click stop, then **Open** to review it. This works even when the destination does not support automatic typing. The note shortcut is optional and always toggles. A new draft replaces the previous one. Copy anything you want to keep.
- Leave the cursor in place until typing finishes. If the target changes, open the draft and copy it manually. For protected fields, switch to a regular text box. The widget never asks to elevate permissions.
- On Wayland the compositor controls placement. Use the local draft and copy it manually. Global shortcuts and automatic insertion are disabled there.

### Codex CLI in Windows Terminal

Focus the prompt, clear any selected terminal text, then start and stop dictation as usual. Click **Insert** on the floating widget after checking that the prompt accepts ordinary text. Review the result before pressing Enter yourself. The widget never submits a command. **Keep draft** or a 15-second timeout sends the transcript to Typeless for manual review.

Windows Terminal can report password prompts as ordinary terminal text. Never dictate at a secret prompt. The extra confirmation applies to Windows Terminal only. Other terminal emulators and embedded consoles may require Voice note.

## Command line

Build just the CLI with `cargo build -p typeless --release --locked`. In PowerShell run

```powershell
$cli = ".\target\release\typeless.exe"
& $cli list
& $cli fetch en
& $cli fetch hi
& $cli devices
& $cli meter 5
& $cli mic en 8
& $cli wav en .\example.wav
```

Use a PCM or float WAV. Set TYPELESS_PREVIEW to 1 to show partial results on stderr. TYPELESS_MIC selects a named device. TYPELESS_TERMS accepts a path to a UTF-8 file of bias phrases, one per line. Transcription uses the native model's output, including punctuation. A vocabulary hint is not an exact replacement rule.

The CLI defaults to ./models. The Windows desktop defaults to %LOCALAPPDATA%\org.typeless.dictation\models. Set TYPELESS_MODELS to an absolute shared directory to use the same files. To resume a partial CLI download, repeat fetch. To remove an unused pack, quit the app and delete that pack's .tzf.gz file. Keep silero_vad.onnx.gz for the remaining packs. Multiple languages can share a single file.

## Tests

Build the UI before invoking Cargo for the desktop package. For integration tests, install both en and hi as above.

```powershell
cargo fmt --check
cargo test --release --workspace --locked
cargo clippy --workspace --release --no-deps --locked -- -D warnings
cargo test --release -p typeless-engine --test models -- --ignored
.\scripts\speech-test.ps1
cargo build --release -p typeless-desktop --example check_target
.\scripts\check-insertion.ps1
```

Run interactive tests in a dedicated Windows session with Windows PowerShell and an installed local English speech synthesis voice. Focus the disposable test window when prompted and avoid switching applications during the test. Test audio is synthesized locally and deleted afterward. The voice test is a regression check, not a benchmark of human speech.

## Project layout

- crates/engine contains the recognizer abstraction, streaming logic, pack catalog and hash verification.
- crates/capture handles native audio, channel mixing and resampling.
- crates/desktop-target contains Windows UI Automation, macOS Accessibility and Linux X11/AT-SPI adapters. Only the Windows adapter has had a native editor test. Wayland uses manual review.
- crates/download runs explicit model downloads. The engine itself has no HTTP client.
- apps/cli and apps/desktop contain the clients.
- vendor/tinyasr contains the pinned upstream runtime. See [architecture](docs/architecture.md), [notices](THIRD_PARTY.md) and [contributing](CONTRIBUTING.md).

The [MIT license](LICENSE) covers project code. TinyASR and its models retain their respective pinned licenses.
