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

1. Open the [KeyBye website](https://keybye.vercel.app/), click **Download for Windows**, and run **KeyBye-Setup.exe**.
2. Click **Finish** with English setup selected to download 35.3 MB of speech files. For another language, open **Languages** in KeyBye.
3. Once **Available offline** appears, click a text field and start dictating with the floating mic.

## Platform status

Windows is the primary development platform. macOS and Linux desktop behavior still needs native verification. Wayland supports local drafts. The Android and iOS controls are source components. See [platform verification](docs/verification.md) and [architecture](docs/architecture.md).

## Contributing

Install Git, then open PowerShell in the folder where you want to keep the project. Clone KeyBye and enter the project folder.

```powershell
git clone https://github.com/riteshyaaa/KeyBye.git
Set-Location KeyBye
```

Run the commands below from the `KeyBye` folder. For development and testing guidance, read the [contribution guide](CONTRIBUTING.md).

### Build the Windows app

Install the [Windows build prerequisites](docs/build-and-deploy.md#build-from-source), then run:

```powershell
npm.cmd ci --prefix apps/desktop
npm.cmd run build --prefix apps/desktop
cargo build --release --locked -p keybye-desktop
.\target\release\keybye-desktop.exe
```

### Try the CLI

```powershell
cargo build --release --locked -p keybye
.\target\release\keybye.exe fetch en
.\target\release\keybye.exe mic en 8
```

### Package the website and installer

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1
```

The script creates `dist/KeyBye-site.zip`. See the [preview and deployment steps](docs/build-and-deploy.md#preview-and-deploy-the-landing-page) to test and publish the site.

## License

KeyBye is licensed under [MIT](LICENSE). TinyASR and the language models retain their [third-party licenses](THIRD_PARTY.md).
