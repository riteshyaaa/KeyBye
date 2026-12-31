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

Run **KeyBye-Setup.exe** from the Windows download page or from `dist/landing/` after packaging. Leave the English setup option checked and click **Finish**. KeyBye downloads and verifies 35.3 MB of speech files on a fresh install. Once **Available offline** appears, click in a text field and use the floating microphone. To choose another language, open **Languages**. If setup is interrupted, choose **Retry** or resume from **Languages**.

### Build the installer and download page

On a Windows x64 build machine with the tools below, run this from the repository root.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1
```

The script creates the site at `dist/landing/` and the deployment archive at `dist/KeyBye-site.zip`, both inside the repository folder. In File Explorer, open the repository, then open **dist** to find **KeyBye-site.zip**. You can also run the **Windows installer and landing page** workflow in GitHub Actions and download its **KeyBye-site** artifact.

### Preview and deploy the landing page

Edit the source files in [apps/landing](apps/landing/). If you already built the installer locally, refresh the site and ZIP with the following command.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1 -SkipBuild
```

To preview the packaged site with Python installed, run the command below and open [the local preview](http://127.0.0.1:8765/).

```powershell
python -m http.server 8765 --bind 127.0.0.1 --directory dist/landing
```

For deployment, extract `dist/KeyBye-site.zip` and upload its contents to the site root on a static host that serves `.exe` files. Keep `KeyBye-Setup.exe` beside `index.html` so the download button works. The installer is unsigned, installs for the current user, and may download WebView2 if needed.

### Build from source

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
