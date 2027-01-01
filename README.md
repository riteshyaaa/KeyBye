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
| Personal vocabulary | Add names as hints, keep preferred capitalization, or replace a phrase such as `key buy => KeyBye`. Select words in a local draft and choose **Teach KeyBye** to review a new rule. |
| Developer dictation | Format terms like GitHub and TypeScript. In English, say **snake case user ID** to type `user_id`. |
| Quick word correction | Resolve common English mix-ups like **send** and **sender** with bundled examples. |
| Neural grammar (Windows) | Check English grammar offline with an optional 438 MB pack. Try **She have a question** in the Vocabulary preview. |
| Audio quality | Use **Test input** to check for clipping or low volume. Enable **Reduce background noise** in Preferences for rumble and quiet background sounds. |
| Speech cleanup | Choose **Clean** in Preferences to remove common English fillers and accidental repeats. **Raw** skips cleanup. Vocabulary and correction settings apply separately. |

## Get started on Windows

1. Open the [KeyBye website](https://keybye.vercel.app/), click **Download for Windows**, and run **KeyBye-Setup.exe**.
2. Click **Finish** with English setup selected to download 35.3 MB of speech files. For another language, open **Languages** in KeyBye.
3. Once **Available offline** appears, click a text field and start dictating with the floating mic.

### Optional English grammar

Open **Vocabulary**, choose **Download pack** under **Neural grammar for English**, then enable **Use neural grammar** and save. Windows needs ONNX Runtime 1.17 or newer in its system directory. The first check loads the model into memory. Grammar can change correct text, so use **Record here** when exact wording matters. See the [accuracy checks and limitations](docs/verification.md#neural-grammar-and-human-speech).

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

See [speech quality checks](docs/verification.md#speech-quality-checks) to measure word and character errors locally.

### Package the website and installer

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1
```

The script creates `dist/KeyBye-site.zip`. See the [preview and deployment steps](docs/build-and-deploy.md#preview-and-deploy-the-landing-page) to test and publish the site.

## License

KeyBye is licensed under [MIT](LICENSE). TinyASR and the language models retain their [third-party licenses](THIRD_PARTY.md).
