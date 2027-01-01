# Verification record

Development host on 31 December 2026 was Windows x64 with an Intel Core i5-1340P. These are engineering observations. They do not establish accuracy, minimum hardware or production readiness.

## Phase 0 — feasibility

Reviewed the [source pins, formats, licensing and platform boundaries](architecture.md). The vendored Rust runtime with c-api passed cargo check for x86_64-pc-windows-msvc, aarch64-apple-darwin, x86_64-unknown-linux-gnu, aarch64-linux-android and aarch64-apple-ios. This checked Rust code before native linking. No mobile app or C ABI wrapper for the project's own engine was built.

## Phase 1 — engine and CLI

- Built the release CLI and exercised actual streaming inference with the pinned English model and Silero VAD. Verified the Hindi/Marathi pack loads and produces empty output for silence in separate concurrent sessions. No quality test on Hindi, Marathi or code-switching.
- Created a separate download directory containing the first 65,536 bytes of the VAD archive as a partial transfer. Running fetch en completed the file at 1,936,861 bytes, verified its pinned digest and reused the verified English pack. This test did not modify the desktop model directory.
- Real default microphone level test returned 34,080 normalized samples and a peak of −24.8 dBFS in a three-second wall-clock window including startup. No audio persisted.
- A local Microsoft speech synthesizer said “Please send the meeting notes to my team tomorrow morning.” The English result changed “the” to “a”. One 3.674 s file run used 1,058.5 ms for initialization, 1,964.1 ms for file decoding including 232.0 ms for finalization, RTF 0.5346. Results varied substantially with load.
- Ran the CLI with the same WAV and verified model files under a separate temporary [Windows AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation) with zero network capabilities. It exited with code 0 and the same text. That run took 4,621.0 ms for decoding, RTF 1.2578. No machine-wide network change was made. The desktop webview has not undergone this isolation test.

## Phase 2 — Windows development build

- Verified release compilation, TypeScript production build, Rust formatting, seven ordinary Rust tests and one model integration test. The upstream crate emits a dead-code warning. Project code passed Clippy with warnings denied.
- In a disposable Windows Forms editor, sent English, Hindi, Marathi and a supplementary Unicode character. The adapter blocked a changed focus, a password box and a read-only field. The synthetic speech regression sent actual CLI output into the same editor.
- With an isolated settings directory, exercised native toggle and push-to-talk with a real microphone. A run produced 17 characters in the target. The text was not retained or scored. A synthetic speaker playback run failed to yield recognized speech over the physical microphone. The direct WAV test was reproducible.
- A simulated Windows key remained down after release. The app now stops when any part of the shortcut is released. With that key still reported down, the new build returned to idle by the first UI check after release. Verified the UI loads saved settings before displaying the shortcut.
- Checked main and preference screens in WebView2, including dark appearance, installed packs and the recording state. Still needed before release are extended device, monitor, permission-denial, screen lock, browser, Word, VS Code, tray, sign-in and sustained performance tests. Windows SendInput success reports accepted events. It cannot guarantee insertion in every editor.

### Floating widget regression, 31 December 2026

The Windows release build passed ten Rust tests with `--include-ignored`, including the installed models, high-DPI geometry, negative monitor origins and work-area clamping. TypeScript, Vite, Rust formatting and project Clippy checks passed. These checks used offline Cargo builds. Physical multi-monitor transitions still need testing.

- Ran the independent WebView2 window at 125% scale with an isolated settings profile. Checked collapsed, hover, both shortcuts in the tooltips, error display, recording timer, varying peak heights and stop. The timeline displays the latest 15 peak samples. No synthetic animation contributes to the levels.
- Clicked the widget over a disposable Windows Forms editor. Verified foreground window and caret after a toggle start, a press and release in hold mode, and a note start and stop. The password case displayed a refusal. The headset input check returned 3.2 seconds of samples with a −12.0 dBFS peak. The widget runs returned no recognized speech. Recognition and insertion of a known spoken sentence were verified separately with the WAV regression.
- Dragged to the left edge and relaunched. The isolated profile restored the monitor, side and relative height. One drag run lost foreground focus. The repeat preserved it. Focus was also interrupted once during an insertion check. The adapter refused that write. Repeat these checks on a quiet desktop.
- `scripts/check-insertion.ps1` passed seven cases, including insertion between two delimiters in RichEdit and refusal after a caret change. In an isolated WebView2 test document, the same adapter sent text into an input, textarea and contenteditable group. Password, read-only and ordinary focusable div cases refused. Other browser builds, VS Code, Word and elevated processes remain unverified.

### Windows field detection

Run `cargo build --release -p keybye-desktop --example check_target` to build the diagnostic. The `--inspect` option checks the current foreground control twice without reading the field value or sending keys. Launch it from a separate process with the target already focused.

On Windows, this check accepted the focused embedded edit control in WhatsApp and the OneNote search box, page title and note body. These checks covered field detection and focus stability. Actual insertion was exercised separately in disposable Windows Forms, Windows Terminal and WebView2 fields. A WebView2 contenteditable control with conflicting HTML and ARIA settings reported itself as writable and accepted text even with `aria-readonly="true"`. Providers that omit protection or read-only metadata can limit detection.

### Windows Terminal

Built the release check_target example and ran `scripts/check-terminal.ps1`. A dedicated Windows Terminal instance using the alternate screen buffer received the exact multilingual test phrase, including the supplementary Unicode character, with no Enter event. A separate normal-buffer check also passed. The terminal test exercises target capture, revalidation and Unicode input. It does not start a microphone or send text to a live Codex session. For a manual check, dictate into a disposable prompt and verify that text appears automatically and stays unsubmitted. Repeat with a selection and a tab change to check that insertion is blocked.

## Phase 3 — native verification required

The macOS and Linux insertion crates passed target-specific Rust checking and linting. The full macOS cross-check on this Windows host stopped at objc2-exception-helper without an Apple Objective-C compiler. Linux stopped at GTK system dependencies without a configured cross pkg-config sysroot. A desktop check workflow is present locally, with no hosted run or published artifacts. It does not exercise microphone hardware or accessibility.

On a real Mac use the Apple command-line tools and a bundled application with Info.plist microphone usage text. Grant microphone access for capture and Accessibility for insertion. For a Linux desktop use the development packages listed in the workflow, a running accessibility bus and a tray host. Build the UI followed by cargo build --release --locked. On both platforms, test with a disposable local editor and a real microphone.

1. Run `cargo run --release -p keybye-desktop --example check_target`. Focus a test editor within five seconds. Confirm acceptance and repeat with a secure field, read-only field and a changed focus. The last three must refuse.
2. Only in a disposable editor, run the same command with `-- --insert`. Confirm Unicode at the caret and an untouched clipboard.
3. Check permissions denied and granted, both shortcut modes, the indicator, tray stop, device disconnect, a missing or corrupt pack and network-disabled dictation. Confirm no automatic insertion if focus changes.
4. On Wayland confirm that automatic typing stays disabled and manual recording, review and copying work. On X11 check active-window process matching, AT-SPI focus and no insertion over a selection.
5. Test the dock with the main window hidden. Hover, check both hints, drag across a display boundary, restart, disconnect that display and reset from the tray. With a field focused, verify that a click starts the mic without activating KeyBye. Move the caret before stopping and check that no write occurs. Record OS, session, app, input route and results.

## Speech quality checks

Build the release CLI and fetch the required language once. The following commands run from the repository root with Python 3 installed. Python is only used for benchmarking. The Windows synthetic check uses the system English speech synthesizer and removes its temporary WAV files.

```powershell
python -B scripts/test_benchmark.py
powershell -ExecutionPolicy Bypass -File scripts/benchmark-speech.ps1
python scripts/benchmark.py en .local/samples.tsv
```

For the last command, supply your own UTF-8 file with one PCM WAV path relative to the manifest, a tab, and the expected words per line. For silence, leave the text after the tab empty. Keep private samples and references under the ignored `.local` directory. Run separate sets for each language, microphone and noise condition.

The script totals edit distances across speech samples, ignoring case and punctuation. WER uses whitespace-delimited words. CER uses Unicode code points after NFC normalization and space removal. For languages without word separators, prioritize CER. Silence is scored separately. End-to-end real-time factor divides wall time by audio length and includes a fresh CLI process and model load per file.

Set `$env:KEYBYE_DENOISE='1'` to compare the optional 80 Hz high-pass filter and quiet background attenuation. Set `$env:KEYBYE_CLEAN='1'` to test English cleanup against edited references. Set either variable to `'0'` to disable it. Use Raw for verbatim dictation or code. Cleanup uses a short list of English fillers and repeated words and can remove intentional speech. Both options default to off.

On Windows, a four-sentence Microsoft David synthetic check (14.38 seconds, 40 words) returned 1 word error and 3 character errors out of 173 characters with the filter both off and on. Adding a 42 Hz sine at 3000 peak amplitude in 16-bit PCM produced the same counts. Human speech, noisy rooms, Bluetooth headsets and mixed-language accuracy require separate evaluation.

The following opt-in test opens the system microphone for three seconds and discards the audio. It checks fallback from a missing device and sample preservation while inference is delayed. On the Windows development machine it delivered 34,400 samples including startup time.

```powershell
cargo test --release -p keybye-desktop microphone_fallback -- --ignored --nocapture
```

## Pending

The [mobile control sources](../apps/mobile-controls/README.md) are isolated UI components. Native capture bindings, mobile app builds and device testing remain gated on desktop verification. Advanced cleanup, voice commands, history, complete download controls, the full privacy and performance audit, signing, installers and release publication remain pending. No representative WER or CER, startup distribution, peak memory, CPU or battery figures have been established. No claims of sub-second or multilingual accuracy are warranted.

## Vocabulary and correction

All new switches start off. Terms remain hints until **Use preferred spellings** is enabled. In **Vocabulary**, enter one phrase per line and one `heard phrase => preferred text` per replacement line. Rules match whole words without regard to case. The longest match wins. Ties favor personal replacements, then preferred spellings, then developer terms. Outputs are never expanded recursively. The first 512 distinct hints go to TinyASR, with replacement targets first. Preview tests formatting only, so speech recognition can still produce different input.

1. Add `GraphQL` as a hint and `key buy => KeyBye` as a replacement. Turn on all three Vocabulary switches with English selected. Preview `Please sender the git hub link to key buy and graphql.` and check for `Please send the GitHub link to KeyBye and GraphQL.`
2. Try `camel case user ID`, `pascal case user ID`, `snake case user ID` and `kebab case user ID` as separate utterances. Expect `userId`, `UserId`, `user_id` and `user-id`. Use one to eight ASCII words, beginning with a letter. Check that `git push --force` and `src/api.ts` stay unchanged. Developer mode is for prose and identifiers. Review commands before running them.
3. Use **Record here**, select a phrase in the draft, choose **Teach KeyBye**, type the preferred text and choose **Review rule**. Discard to cancel, or save and restart to check persistence. Delete the line and save to forget it. Changes affect future dictation.
4. Disable correction and check that **sender** stays unchanged. With correction on, check that `the sender address` stays intact. The experimental classifier scores adjacent English words against bundled examples for 11 confusion groups. It skips ambiguous guesses and other languages. It can still make mistakes. Evaluate on held-out recordings before making accuracy claims.

For CLI tests, point `KEYBYE_TERMS` and `KEYBYE_REPLACEMENTS` at UTF-8 files. Set `KEYBYE_SPELLING`, `KEYBYE_DEVELOPER` and `KEYBYE_CONTEXTUAL` independently to `1` to enable them. Disable all switches and unset the files for a baseline.

## Neural grammar and human speech

The Windows neural grammar switch defaults to off. It runs after local cleanup, vocabulary and quick word correction. Test it independently with the other settings off. In the Vocabulary preview, check that `She have a question.` becomes `She has a question.` and that `I have three books.` stays unchanged. Switch to Hindi and verify English grammar is bypassed. If the runtime or model fails during dictation, the draft remains available for review.

### Runtime and limitations

The [Proofbird GECToR English model](https://huggingface.co/proofbird/gector-bert-en/tree/2afde13759fb56bdb2b3d72ccd94dc16a2adbe10) uses a cased BERT encoder. Four files totaling 438,110,670 bytes download separately into the grammar subdirectory. KeyBye checks pinned SHA-256 hashes before inference and loads Windows system ONNX Runtime (API 17 or newer) with telemetry disabled. It reuses a CPU session. During one isolated Windows preview check the desktop process reached roughly 1.3 GB peak working set. This includes model loading and the app. It is not a minimum RAM specification.

KeyBye uses one inference pass and its own edit policy. Both the error detector and edit classifier must agree before a verb, article, number agreement or other supported change is applied. The app skips lines containing digits, non-ASCII characters, common command syntax or more than 128 tokens. It protects preferred vocabulary words, preserves punctuation and declines more than three edits per line. These checks can miss genuine errors. They do not guarantee that every change preserves meaning.

### Reproduce the paired evaluation

From the repository root on Windows with Python 3.11+, FFmpeg and a release CLI, run the following. The first three commands require network access for missing files. Preparation and evaluation work offline.

```powershell
./target/release/keybye.exe fetch en
./target/release/keybye.exe fetch grammar
curl.exe -fLsS --create-dirs https://www.openslr.org/resources/31/dev-clean-2.tar.gz -o .local/dev-clean-2.tar.gz
python scripts/prepare_librispeech.py .local/dev-clean-2.tar.gz .local/human
python -B scripts/benchmark.py en .local/human/samples.tsv --compare-grammar
```

Preparation checks the archive hash and samples five recordings per speaker in deterministic SHA-256 order from [OpenSLR 31](https://www.openslr.org/31/). It writes 16 kHz mono WAV files and references to the specified folder. The comparison transcribes each file once, then feeds the same hypotheses through one grammar session. Only aggregate results are printed. The CLI accepts `KEYBYE_GRAMMAR=1` for normal English mic and WAV runs, or `keybye correct en` to check English text from standard input.

Use separate manifests for consented headset, laptop and noisy-room samples. Keep personal audio and references outside version control. Score verbatim references for speech accuracy and human-edited references separately for grammar quality. A correction can increase verbatim WER even if the grammar is better.

### Measured results on 1 January 2027

The 130 clean English read-speech clips from 26 speakers totaled 929.93 seconds and 2,585 normalized reference words. TinyASR decoded each clip once. Both scores use the same hypotheses, with neural grammar applied in a second batch for the paired comparison.

| Output | Word errors | Character errors |
| --- | --- | --- |
| Raw TinyASR | 131 / 2,585 (5.07%) | 181 / 11,038 (1.64%) |
| Neural grammar | 132 / 2,585 (5.11%) | 182 / 11,038 (1.65%) |

The only change altered an older English construction in sample 84-121550-0011 and added one error. No recording improved on verbatim WER. The correction batch took 9.87 seconds including one model load, excluding speech recognition. Keep grammar off for verbatim transcription. These recordings do not measure conversational grammar, accented dictation in noisy rooms, Bluetooth performance or code-switching.
