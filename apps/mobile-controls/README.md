# Native mobile controls

These are source components for the widget interaction. Neither has been built or run on a device. There is no mobile host, model binding or microphone driver in this directory. A desktop overlay cannot be carried over directly to a phone.

## Android

Attach `DictationStrip` to the top of a visible [InputMethodService](https://developer.android.com/reference/android/inputmethodservice/InputMethodService) input view on API 23 or later. Keep it inside the IME window. No accessibility service or system overlay is required. It can only commit to the active connection of the selected keyboard.

- Request RECORD_AUDIO in a visible companion activity. The strip checks that grant before it starts. Call `invalidateTarget()` from onStartInput, onFinishInput, onFinishInputView, onWindowHidden and onUpdateSelection when the selection changes.
- Supply a Capture implementation that processes audio in memory on a worker and calls Events on the UI thread. Send listening once the device opens and normalized absolute PCM peaks during capture. Stop must release the device before finalizing. Cancel must discard the session. On failure, release the device and return a short corrective action.
- Results are guarded by a generation, editor identity, input type, IME visibility and connection identity before [commitText](https://developer.android.com/reference/android/view/inputmethod/InputConnection#commitText(java.lang.CharSequence,%20int)). Test password variations, editor restarts, cursor changes, app switching, revocation and stale callbacks on physical hardware.

## iOS

Use `DictationControl` in a foreground SwiftUI companion on iOS 16 or later. Supply the current phase, a recording start date and real amplitude history. The host must own consent, local inference and cancellation on interruptions. The control requests cancellation when hidden or inactive.

The explicit copy button replaces the pasteboard with the draft, marks it local to the device and sets a two-minute expiration. Clearing the draft is separate from clearing the pasteboard. Users paste into their chosen editor. There is no automatic pasteboard read, extension recording, system overlay or background capture. Apple's [custom keyboard restrictions](https://developer.apple.com/library/archive/documentation/General/Conceptual/ExtensibilityPG/CustomKeyboard.html) apply. Test consent denial, leaving the app during startup and recording, clipboard expiration and microphone interruption before integrating a keyboard extension.
