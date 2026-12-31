//! Call on a dedicated MTA thread. Keep the automation element on that thread.
use anyhow::{Context, Result, ensure};
use windows::Win32::{
    Foundation::HWND,
    System::Com::*,
    UI::{
        Accessibility::*,
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::{
            ES_PASSWORD, ES_READONLY, GUITHREADINFO, GWL_STYLE, GetClassNameW, GetForegroundWindow,
            GetGUIThreadInfo, GetWindowLongW, GetWindowThreadProcessId, STATE_SYSTEM_PROTECTED,
            STATE_SYSTEM_READONLY,
        },
    },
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
    window: HWND,
    input: InputField,
}

struct InputField {
    element: IUIAutomationElement,
    range: Option<IUIAutomationTextRange>,
    native: NativeFocus,
}

#[derive(Clone, Copy)]
struct NativeFocus {
    handle: HWND,
    caret: Option<(isize, i32, i32)>,
}

impl NativeFocus {
    fn capture(window: HWND) -> Result<Self> {
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let thread = GetWindowThreadProcessId(window, None);
            ensure!(thread != 0, "Window closed");
            GetGUIThreadInfo(thread, &mut info)?;
        }
        Ok(Self {
            handle: info.hwndFocus,
            caret: (info.hwndCaret.0 != 0).then_some((
                info.hwndCaret.0,
                info.rcCaret.left,
                info.rcCaret.top,
            )),
        })
    }

    // Native Edit controls can omit the UIA password property. Check the
    // styles only on controls where those bits have Edit semantics.
    fn writable_edit(&self) -> Result<bool> {
        let mut name = [0; 128];
        let n = unsafe { GetClassNameW(self.handle, &mut name) };
        let class = String::from_utf16_lossy(&name[..n as usize]).to_ascii_lowercase();
        if class != "edit"
            && !class.starts_with("richedit")
            && !class.starts_with("windowsforms10.edit.")
            && !class.starts_with("windowsforms10.richedit")
        {
            return Ok(false);
        }
        let style = unsafe { GetWindowLongW(self.handle, GWL_STYLE) };
        ensure!(style != 0, "Cannot verify input style");
        ensure!(style & ES_PASSWORD == 0, "Protected field");
        ensure!(style & ES_READONLY == 0, "Read-only field");
        Ok(true)
    }
}

// Query only selection metadata. Never fetch the field value or selected text.
fn selection(element: &IUIAutomationElement) -> Result<Option<IUIAutomationTextRange>> {
    unsafe {
        if let Ok(pattern) =
            element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
            && let Ok(ranges) = pattern.GetSelection()
        {
            let count = ranges.Length()?;
            ensure!(count <= 1, "Multiple selections");
            if count == 1 {
                let range = ranges.GetElement(0)?;
                return Ok(Some(range.Clone().unwrap_or(range)));
            }
        }
        Ok(None)
    }
}

fn read_only(range: &IUIAutomationTextRange) -> Option<bool> {
    let attr = unsafe { range.GetAttributeValue(UIA_IsReadOnlyAttributeId) }.ok()?;
    bool::try_from(&attr).ok()
}

fn active_caret(element: &IUIAutomationElement) -> Option<IUIAutomationTextRange> {
    unsafe {
        let pattern = element
            .GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id)
            .ok()?;
        let mut active = windows::Win32::Foundation::BOOL(0);
        let range = pattern.GetCaretRange(&mut active).ok()?;
        active.as_bool().then_some(range)
    }
}

fn focused_element(automation: &IUIAutomation, focus: HWND) -> Result<IUIAutomationElement> {
    unsafe {
        let mut element = automation
            .GetFocusedElement()
            .or_else(|_| automation.ElementFromHandle(focus))?;
        let focused = automation.CreatePropertyCondition(
            UIA_HasKeyboardFocusPropertyId,
            &windows::core::VARIANT::from(true),
        )?;
        // A WebView or an Office canvas can report focus on the host and
        // the editor. Stop at the first focused leaf, even in a long document.
        for _ in 0..12 {
            let role = element.CurrentControlType()?;
            if ![
                UIA_WindowControlTypeId,
                UIA_PaneControlTypeId,
                UIA_CustomControlTypeId,
                UIA_GroupControlTypeId,
                UIA_DocumentControlTypeId,
                UIA_ComboBoxControlTypeId,
            ]
            .contains(&role)
            {
                break;
            }
            ensure!(!element.CurrentIsPassword()?.as_bool(), "Protected field");
            let Ok(child) = element.FindFirst(TreeScope_Descendants, &focused) else {
                break;
            };
            element = child;
        }
        Ok(element)
    }
}

impl InputField {
    fn capture(automation: &IUIAutomation, window: HWND) -> Result<Self> {
        let native = NativeFocus::capture(window)?;
        let native_edit = native.writable_edit()?;
        let element = focused_element(automation, native.handle)?;
        unsafe {
            let password = element
                .GetCurrentPropertyValueEx(UIA_IsPasswordPropertyId, true)
                .ok()
                .and_then(|value| bool::try_from(&value).ok());
            ensure!(
                password != Some(true) && !element.CurrentIsPassword()?.as_bool(),
                "Protected field"
            );
            ensure!(
                element.CurrentHasKeyboardFocus()?.as_bool()
                    && element.CurrentIsEnabled()?.as_bool(),
                "No active field"
            );
            let role = element.CurrentControlType()?;
            let legacy = element
                .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                    UIA_LegacyIAccessiblePatternId,
                )
                .ok();
            let state = legacy.as_ref().and_then(|p| p.CurrentState().ok());
            ensure!(
                !state.is_some_and(|s| s & STATE_SYSTEM_PROTECTED != 0),
                "Protected field"
            );
            let legacy_text = legacy.as_ref().and_then(|p| p.CurrentRole().ok())
                == Some(ROLE_SYSTEM_TEXT)
                && state.is_some();
            ensure!(
                !legacy_text || !state.is_some_and(|s| s & STATE_SYSTEM_READONLY != 0),
                "Read-only field"
            );
            let native_field =
                native_edit && element.CurrentNativeWindowHandle().ok() == Some(native.handle);
            ensure!(
                password == Some(false) || native_field || legacy_text,
                "Cannot confirm field privacy"
            );

            let value = element
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                .ok()
                .and_then(|v| v.CurrentIsReadOnly().ok())
                .map(|v| v.as_bool());
            let caret = active_caret(&element);
            let range = selection(&element)?.or_else(|| caret.clone());
            let readonly = range.as_ref().and_then(read_only);
            let aria_readonly = element.CurrentAriaProperties().is_ok_and(|props| {
                props
                    .to_string()
                    .split(';')
                    .any(|prop| prop.trim().eq_ignore_ascii_case("readonly=true"))
            });
            ensure!(
                !aria_readonly
                    && value != Some(true)
                    && readonly != Some(true)
                    && caret.as_ref().and_then(read_only) != Some(true),
                "Read-only field"
            );

            let aria_text = element
                .CurrentAriaRole()
                .is_ok_and(|role| matches!(role.to_string().as_str(), "textbox" | "searchbox"));
            let text_control = role == UIA_EditControlTypeId
                || role == UIA_DocumentControlTypeId
                || legacy_text
                || aria_text;
            let has_caret =
                caret.is_some() || native.caret.is_some_and(|(id, _, _)| id == native.handle.0);
            let editable = native_field
                || readonly == Some(false)
                || (text_control && (value == Some(false) || has_caret || legacy_text))
                || (has_caret && (range.is_some() || value == Some(false)));
            ensure!(editable, "Cannot confirm edit access");

            // Text surfaces can use selection for copying terminal output.
            if role == UIA_TextControlTypeId
                && let Some(r) = &range
            {
                ensure!(
                    r.CompareEndpoints(
                        TextPatternRangeEndpoint_Start,
                        r,
                        TextPatternRangeEndpoint_End
                    )? == 0,
                    "Clear the terminal selection first"
                );
            }
            Ok(Self {
                element,
                range,
                native,
            })
        }
    }
}

impl Target {
    pub fn capture(window: isize) -> Result<Self> {
        ensure!(window != 0 && foreground() == window, "Focus changed");
        let automation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)? };
        let input = InputField::capture(&automation, HWND(window))?;
        ensure!(window == foreground(), "Focus changed");
        Ok(Self {
            automation,
            input,
            window: HWND(window),
        })
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(foreground() == self.window.0, "Window changed");
        let current = InputField::capture(&self.automation, self.window)?;
        let before = &self.input;
        unsafe {
            ensure!(
                before.native.handle == current.native.handle
                    && self
                        .automation
                        .CompareElements(&before.element, &current.element)?
                        .as_bool(),
                "Text field changed"
            );
            if before.native.caret.is_some() {
                ensure!(current.native.caret == before.native.caret, "Caret moved");
            }
            if let Some(range) = &before.range {
                let now = current.range.context("Cannot verify the original caret")?;
                ensure!(range.Compare(&now)?.as_bool(), "Caret moved");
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
