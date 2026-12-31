//! Call on a dedicated MTA thread. Keep the automation element on that thread.
use anyhow::{Context, Result, ensure};
use windows::Win32::{
    Foundation::HWND,
    System::Com::*,
    UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::GetForegroundWindow},
};

pub fn foreground() -> isize {
    unsafe { GetForegroundWindow().0 }
}

/// Resize and reposition atomically. In particular, expanding from the right
/// edge must never activate the widget or briefly move it to the next screen.
pub fn place_widget(hwnd: isize, x: i32, y: i32, width: i32, height: i32) -> Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SetWindowPos,
    };
    unsafe {
        SetWindowPos(
            HWND(hwnd),
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        )?;
    }
    Ok(())
}

pub fn released(shortcut: &str) -> bool {
    chord_released(shortcut, |key| unsafe { GetAsyncKeyState(key.into()) < 0 })
}

fn chord_released(shortcut: &str, down: impl Fn(u16) -> bool) -> bool {
    shortcut.split('+').any(|token| {
        let key = match token {
            "Ctrl" => VK_CONTROL.0,
            "Shift" => VK_SHIFT.0,
            "Alt" => VK_MENU.0,
            s if s.len() == 1 && s.as_bytes()[0].is_ascii_uppercase() => s.as_bytes()[0] as u16,
            _ => return true,
        };
        !down(key)
    })
}

pub fn startup(enable: bool) -> Result<()> {
    use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};
    let system = PathBuf::from(std::env::var_os("SystemRoot").context("No Windows directory")?);
    let mut cmd = Command::new(system.join("System32/reg.exe"));
    cmd.creation_flags(0x08000000).args([
        if enable { "add" } else { "delete" },
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        "/v",
        "KeyBye",
        "/f",
    ]);
    if enable {
        cmd.args(["/t", "REG_SZ", "/d"])
            .arg(format!("\"{}\" --tray", std::env::current_exe()?.display()));
    }
    ensure!(
        cmd.status()?.success(),
        "Windows could not change sign-in preferences"
    );
    if enable {
        // Remove the old sign-in entry after the replacement has been saved.
        let _ = Command::new(system.join("System32/reg.exe"))
            .creation_flags(0x08000000)
            .args([
                "delete",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "Typeless",
                "/f",
            ])
            .output();
    }
    Ok(())
}

pub struct Apartment;
impl Apartment {
    pub fn enter() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

pub struct Target {
    automation: IUIAutomation,
    field: IUIAutomationElement,
    window: HWND,
    selection: Option<IUIAutomationTextRange>,
    caret: Option<(isize, i32, i32)>,
}

// Some rich edit providers expose live ranges which move with the cursor.
// Snapshot the native caret as well, without reading any text.
fn caret(window: isize) -> Option<(isize, i32, i32)> {
    use windows::Win32::UI::WindowsAndMessaging::{
        GUITHREADINFO, GetGUIThreadInfo, GetWindowThreadProcessId,
    };
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let tid = GetWindowThreadProcessId(HWND(window), None);
        GetGUIThreadInfo(tid, &mut info).ok()?;
    }
    (info.hwndCaret.0 != 0).then_some((info.hwndCaret.0, info.rcCaret.left, info.rcCaret.top))
}

// TextPattern is common in rich text editors and web content. Query range
// metadata only. Never request the page, selected text or field value.
fn selection(e: &IUIAutomationElement) -> Option<IUIAutomationTextRange> {
    unsafe {
        let pattern: IUIAutomationTextPattern = e.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
        let ranges = pattern.GetSelection().ok()?;
        if ranges.Length().ok()? != 1 {
            return None;
        }
        ranges.GetElement(0).ok()?.Clone().ok()
    }
}

fn terminal(e: &IUIAutomationElement) -> bool {
    unsafe {
        e.CurrentControlType()
            .is_ok_and(|role| role == UIA_TextControlTypeId)
            && e.CurrentClassName()
                .is_ok_and(|class| class == "TermControl")
            && e.CurrentFrameworkId().is_ok_and(|id| id == "XAML")
    }
}

fn editable(automation: &IUIAutomation) -> Result<IUIAutomationElement> {
    unsafe {
        let e = automation.GetFocusedElement()?;
        let password = e.GetCurrentPropertyValueEx(UIA_IsPasswordPropertyId, true)?;
        ensure!(
            !bool::try_from(&password).context("Cannot confirm field privacy")?
                && !e.CurrentIsPassword()?.as_bool(),
            "Protected field"
        );
        ensure!(
            e.CurrentHasKeyboardFocus()?.as_bool() && e.CurrentIsEnabled()?.as_bool(),
            "No active field"
        );
        let role = e.CurrentControlType()?;
        let simple = role == UIA_EditControlTypeId || role == UIA_DocumentControlTypeId;
        let value = e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId);
        if let Ok(v) = &value {
            ensure!(!v.CurrentIsReadOnly()?.as_bool(), "Read-only field");
        }
        let range = selection(&e);
        let read_only = range
            .as_ref()
            .and_then(|r| r.GetAttributeValue(UIA_IsReadOnlyAttributeId).ok())
            .and_then(|v| bool::try_from(&v).ok());
        ensure!(read_only != Some(true), "Read-only field");
        // Windows Terminal exposes TextPattern without a TextPattern2 caret.
        // Only accept an explicitly writable insertion point, never a selection.
        if terminal(&e) {
            ensure!(read_only == Some(false), "Cannot verify terminal input");
            let r = range.context("No terminal caret")?;
            ensure!(
                r.CompareEndpoints(
                    TextPatternRangeEndpoint_Start,
                    &r,
                    TextPatternRangeEndpoint_End
                )? == 0,
                "Clear the terminal selection first"
            );
            return Ok(e);
        }
        if !simple || value.is_err() {
            ensure!(read_only == Some(false), "Cannot confirm edit access");
            // Chromium contenteditable roots expose a focused Group with an
            // editable TextPattern selection, but do not implement TextPattern2.
            let web_editor = role == UIA_GroupControlTypeId
                && e.CurrentFrameworkId().is_ok_and(|id| id == "Chrome");
            if !simple && !web_editor {
                let text = e
                    .GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id)
                    .context("Cannot verify an active caret")?;
                let mut active = windows::Win32::Foundation::BOOL(0);
                text.GetCaretRange(&mut active)?;
                ensure!(active.as_bool(), "Focus an editable text box");
            }
        }
        Ok(e)
    }
}

impl Target {
    pub fn is_terminal(&self) -> bool {
        terminal(&self.field)
    }

    pub fn capture(window: isize) -> Result<Self> {
        ensure!(window != 0 && foreground() == window, "Focus changed");
        let automation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)? };
        let field = editable(&automation)?;
        ensure!(window == foreground(), "Focus changed");
        Ok(Self {
            automation,
            selection: selection(&field),
            caret: caret(window),
            field,
            window: HWND(window),
        })
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(foreground() == self.window.0, "Window changed");
        let current = editable(&self.automation)?;
        unsafe {
            ensure!(
                self.automation
                    .CompareElements(&self.field, &current)?
                    .as_bool(),
                "Text field changed"
            );
            if let Some(before) = self.caret {
                ensure!(caret(self.window.0) == Some(before), "Caret moved");
            }
            if let Some(before) = &self.selection {
                let now = selection(&current).context("Cannot verify the original caret")?;
                ensure!(before.Compare(&now)?.as_bool(), "Caret moved");
            }
        }
        ensure!(foreground() == self.window.0, "Window changed");
        Ok(())
    }

    pub fn insert(&self, text: &str) -> Result<()> {
        ensure!(
            !text.is_empty() && !text.chars().any(char::is_control),
            "Review multiline or empty text manually"
        );
        let events: Vec<_> = text
            .encode_utf16()
            .flat_map(|unit| {
                [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP].map(|flags| INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wScan: unit,
                            dwFlags: flags,
                            ..Default::default()
                        },
                    },
                })
            })
            .collect();
        ensure!(events.len() <= 16000, "Review long text manually");
        for _ in 0..30 {
            if !modifiers() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        self.validate()?;
        unsafe {
            ensure!(
                foreground() == self.window.0 && !modifiers(),
                "Window or modifier state changed"
            );
            let sent = SendInput(&events, std::mem::size_of::<INPUT>() as i32);
            ensure!(
                sent as usize == events.len(),
                "Windows accepted only {sent} input events. Check the target before retrying"
            );
        }
        Ok(())
    }
}

fn modifiers() -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        .any(|vk| unsafe { GetAsyncKeyState(vk.0 as i32) < 0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_any_part_of_the_chord_stops_capture() {
        for key in [VK_CONTROL.0, VK_MENU.0, b'J' as u16] {
            assert!(chord_released("Ctrl+Alt+J", |k| k != key));
        }
        assert!(!chord_released("Ctrl+Shift+Z", |_| true));
        assert!(chord_released("Ctrl+Invalid+Z", |_| true));
    }
}
