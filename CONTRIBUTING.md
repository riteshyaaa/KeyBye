# Contributing

Use the build commands in README.md. Keep audio device handling, downloads and application permissions out of the engine. Test against real pinned models locally. Never commit user audio, transcripts, device identifiers, browser profiles, model binaries or secrets. The synthetic Windows speech test generates its own temporary fixture.

For changes to the model catalog, document the upstream revision and license, verify sizes and SHA-256 against the official repository, check the actual language codes returned by the loaded runtime and run the model integration tests again. Avoid formatting vendored source. Run cargo fmt from the root without --all.

Support dictation across applications by detecting focused, editable controls through the operating system. Keep input detection independent of application names. When improving compatibility, check the focused child in embedded editors and preserve password, read-only, focus and caret protections.

For desktop changes include the tested Windows version, microphone route, target application, screen scaling, focus and protected-field checks and any failures. Report timing with workload, hardware, build profile and sample count. Do not infer language quality from silence or a synthesized sentence. Run interactive tests only in a dedicated session where test keystrokes cannot affect work in progress.

All project contributions are under the MIT license. Keep third-party code and model notices separate. Follow the phase gates in docs/verification.md.
