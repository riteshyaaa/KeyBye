# Third-party material

* [TinyASR runtime](https://github.com/dkaraush/tinyasr/tree/c2e03f26442ab2e4b9e14c3919a85eede2f86d84), Apache-2.0. Unmodified Cargo.toml, README, LICENSE, src and include files under vendor/tinyasr. The repository also contains the original attribution in [its README](vendor/tinyasr/README.md). Language mappings derive from the demo at this revision.
* [Telegram Messenger TinyASR packs](https://huggingface.co/TelegramMessenger/TinyASR/tree/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models), [Apache-2.0](licenses/TinyASR-models.txt), downloaded separately. Training attribution from upstream includes [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) by ESPnet, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), and [kotib.ai](https://kotib.ai/) for Uzbek data collection and benchmarking.
* [Silero VAD](https://github.com/snakers4/silero-vad), [MIT](licenses/Silero-MIT.txt), downloaded separately.

* [Proofbird GECToR English](https://huggingface.co/proofbird/gector-bert-en/tree/2afde13759fb56bdb2b3d72ccd94dc16a2adbe10), copyright 2026 Patrick Andrew Hartnett. Optional model, vocabulary, configuration and verb table downloaded separately. [Apache-2.0](licenses/Proofbird-LICENSE.txt) and [upstream attribution](licenses/Proofbird-NOTICE.txt). KeyBye implements its own restricted edit policy.
* [Mini LibriSpeech, OpenSLR 31](https://www.openslr.org/31/), derived from LibriSpeech by Vassil Panayotov, Guoguo Chen, Daniel Povey and Sanjeev Khudanpur, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Used only for speech evaluation. The preparation script selects a subset and converts FLAC to PCM. No recordings or transcripts are shipped.

Cargo.lock pins the remaining source dependencies. The Windows installer build collects runtime notices in licenses/Dependencies.txt. The WebView2 bindings use the [MIT license](licenses/WebView2-rs.txt). Review the notices when dependencies change.
