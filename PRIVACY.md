# KeyBye privacy

On Windows, leaving the English download option checked at the end of setup requests the speech detector and English pack from Hugging Face if no pack is installed. Uncheck it to defer the download. The installer may fetch WebView2 from Microsoft if missing.

KeyBye has no account, hosted transcription, analytics SDK or cloud speech fallback. The application does not send audio, text or vocabulary to a server. Microphone audio is processed in memory. A visible indicator accompanies desktop capture. The optional input check measures levels and discards the samples. CLI microphone commands print a notice to standard error.

The desktop app writes preferences, including vocabulary, as plain JSON under %LOCALAPPDATA%\org.keybye.dictation. The widget saves its monitor, edge and relative height in widget.json. Downloaded models live in the models subdirectory. On first launch after an upgrade from the previous name, KeyBye copies existing preferences, widget placement and completed packs into this directory. The KEYBYE_CONFIG_DIR and KEYBYE_MODELS environment variables can override these paths. WebView2 maintains its own local browser profile. Settings and packs inherit filesystem permissions. Quit from the tray before removing data.

The app does not maintain a transcription history. A manual draft or a result that could not be inserted stays visible in the window until cleared, replaced or the process exits. Closing the window hides it. CLI output and optional partials can remain in the terminal buffer. Avoid recording into shared sessions. System paging, crash dumps and the destination application's own storage or synchronization are outside KeyBye's control.

The Windows adapter checks the focused UI Automation element for password status, editability and focus. It repeats validation before sending Unicode keystrokes. It does not read the field's text or use the clipboard. Misreported accessibility information and focus races remain possible. Do not dictate secrets. Manual review is available through Record here.

KeyBye types directly into the focused Windows Terminal pane. Windows Terminal can expose a password prompt as ordinary writable text. KeyBye relies on accessibility metadata and does not inspect terminal content. A terminal application can process or transmit typed input immediately.

A user-requested pack download launches curl over HTTPS to Hugging Face and its file delivery providers. They receive ordinary request metadata such as IP address and pack name. Files are checked against bundled SHA-256 digests. An interrupted transfer may leave a .part file. The app has no update service. OS services and WebView2 may independently perform network operations. Network isolation still needs verification for the full desktop application.
