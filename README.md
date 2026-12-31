# KeyBye

**Privacy-first voice dictation that runs on your device.**

Speak into your microphone and KeyBye types into the app you’re using or opens a local draft. It uses TinyASR to transcribe speech on your computer and works offline after you download a language pack.

## Privacy

- Audio is processed in memory. KeyBye sends neither recordings nor transcripts to a server.
- Dictation requires no account, cloud service, or analytics.
- A visible indicator shows when the microphone is active. Drafts stay in memory until you clear or replace them, or quit KeyBye.
- Language packs are downloaded on request and verified before use.

See the [privacy policy](PRIVACY.md) for local storage and supported input details.

## Features

| Feature | What you can do |
| --- | --- |
| Voice typing | Dictate into supported text fields and Codex CLI in Windows Terminal. Press Enter yourself to submit a terminal prompt. |
| Global shortcut | Use a configurable shortcut or the floating microphone. Choose toggle or push-to-talk. |
| Automatic microphone selection | Use your preferred microphone when available and the system default when it’s disconnected. |
| Voice notes | Review and copy a local draft when you want to decide where the text goes. |
| Language packs | Choose from English, Hindi, Marathi, Russian, Ukrainian, Urdu, and other languages shown in the app. |
| Custom vocabulary | Give the recognizer hints for names and technical terms. |

## Get started on Windows

KeyBye is available as a development build for Windows x64. Install Git, Node.js 24 with npm, stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools with the Windows SDK, and WebView2.

Clone the repository, open PowerShell in its folder, and run the following.

```powershell
npm.cmd ci --prefix apps/desktop
npm.cmd run build --prefix apps/desktop
cargo build --release --locked -p keybye-desktop
.\target\release\keybye-desktop.exe
```

1. Open **Languages**, download a pack, and select your language in **Dictation**.
2. Hover over the green handle at the screen edge or enable the global shortcut in **Preferences**. The default shortcut is **Ctrl+Alt+D**.
3. Focus a text field, start dictation, speak when the waveform appears, then stop. For a draft inside KeyBye, use **Record here**.

If the microphone is silent, allow desktop apps to access the microphone in Windows settings and use **Test input** in KeyBye. Use the tray menu to reopen or quit the app.

## Command line

Build and run the CLI from the repository root:

```powershell
cargo build --release --locked -p keybye
.\target\release\keybye.exe fetch en
.\target\release\keybye.exe mic en 8
```

Use `keybye.exe wav en recording.wav` for an existing WAV file. The CLI stores packs in `./models` by default. Set `KEYBYE_MODELS` to share a model directory with the desktop app.

## Platform status

Windows is the primary development platform. macOS and Linux desktop behavior still needs native verification. Wayland supports local drafts. The Android and iOS controls are source components. See [platform verification](docs/verification.md) and [architecture](docs/architecture.md).

## Contributing and license

See [Contributing](CONTRIBUTING.md) for development guidance. KeyBye is licensed under [MIT](LICENSE). TinyASR and the language models retain their [third-party licenses](THIRD_PARTY.md).
