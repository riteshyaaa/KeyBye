# Privacy in the Windows development build

Typeless has no account, hosted transcription, analytics SDK or cloud speech fallback. The application does not send audio, text or vocabulary to a server. Microphone audio is processed in memory. A visible indicator accompanies desktop capture. The optional input check measures levels and discards the samples. CLI microphone commands print a notice to standard error.

The desktop app writes preferences, including vocabulary, as plain JSON under %LOCALAPPDATA%\org.typeless.dictation. The widget saves its monitor, edge and relative height in widget.json. Downloaded models live in the models subdirectory. The TYPELESS_CONFIG_DIR and TYPELESS_MODELS environment variables can override these paths. WebView2 maintains its own local browser profile. Settings and packs inherit filesystem permissions. Quit from the tray before removing data.

The app does not maintain a transcription history. A manual draft or a result that could not be inserted stays visible in the window until cleared, replaced or the process exits. Closing the window hides it. CLI output and optional partials can remain in the terminal buffer. Avoid recording into shared sessions. System paging, crash dumps and the destination application's own storage or synchronization are outside Typeless's control.

The Windows adapter checks the focused UI Automation element for password status, editability and focus. It repeats validation before sending Unicode keystrokes. It does not read the field's text or use the clipboard. Misreported accessibility information and focus races remain possible. Do not dictate secrets. Manual review is available through Record here.

Windows Terminal can expose a password prompt as a normal writable terminal. Check the prompt before recording and before clicking **Insert**. Typeless does not inspect the command line or terminal output. The confirmation expires after 15 seconds and retains the result as a manual draft. A terminal application can process or transmit typed input immediately.

A user-requested pack download launches curl over HTTPS to Hugging Face and its file delivery providers. They receive ordinary request metadata such as IP address and pack name. Files are checked against bundled SHA-256 digests. An interrupted transfer may leave a .part file. The app has no update service. OS services and WebView2 may independently perform network operations. Network isolation still needs verification for the full desktop application.
