//! Direct accessibility writes avoid clipboard replacement and synthesized keys.
use anyhow::{Result, bail, ensure};
use std::ffi::c_void;
use std::ptr::null;

type Ref = *const c_void;
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementCreateSystemWide() -> Ref;
    fn AXUIElementCopyAttributeValue(element: Ref, attribute: Ref, result: *mut Ref) -> i32;
    fn AXUIElementIsAttributeSettable(element: Ref, attribute: Ref, result: *mut u8) -> i32;
    fn AXUIElementSetAttributeValue(element: Ref, attribute: Ref, value: Ref) -> i32;
    fn AXUIElementGetPid(element: Ref, pid: *mut i32) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: Ref);
    fn CFEqual(a: Ref, b: Ref) -> u8;
    fn CFStringCreateWithCharacters(allocator: Ref, chars: *const u16, count: isize) -> Ref;
    static kCFBooleanTrue: Ref;
}

// Own only Create/Copy results. The OS constants and borrowed arguments aren't released.
struct Owned(Ref);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}
impl Owned {
    fn new(raw: Ref) -> Result<Self> {
        ensure!(!raw.is_null(), "Missing accessibility object");
        Ok(Self(raw))
    }
    fn string(text: &str) -> Result<Self> {
        let units: Vec<u16> = text.encode_utf16().collect();
        Self::new(unsafe {
            CFStringCreateWithCharacters(null(), units.as_ptr(), units.len() as isize)
        })
    }
    fn get(&self, name: &str) -> Result<Self> {
        let mut value = null();
        let key = Self::string(name)?;
        let code = unsafe { AXUIElementCopyAttributeValue(self.0, key.0, &mut value) };
        ensure!(code == 0, "Cannot read {name} ({code})");
        Self::new(value)
    }
    fn equals(&self, other: Ref) -> bool {
        unsafe { CFEqual(self.0, other) != 0 }
    }
    fn matches(&self, text: &str) -> Result<bool> {
        Ok(self.equals(Self::string(text)?.0))
    }
    fn pid(&self) -> Result<i32> {
        let mut id = 0;
        ensure!(
            unsafe { AXUIElementGetPid(self.0, &mut id) } == 0 && id > 0,
            "No focused process"
        );
        Ok(id)
    }
}

fn focused() -> Result<Owned> {
    ensure!(
        unsafe { AXIsProcessTrusted() } != 0,
        "Allow Accessibility in System Settings"
    );
    Owned::new(unsafe { AXUIElementCreateSystemWide() })?.get("AXFocusedUIElement")
}

pub fn foreground() -> isize {
    focused().and_then(|e| e.pid()).unwrap_or(0) as isize
}

pub struct Target {
    field: Owned,
    pid: isize,
    range: Option<Owned>,
}
impl Target {
    pub fn capture(pid: isize) -> Result<Self> {
        let field = focused()?;
        let range = field.get("AXSelectedTextRange").ok();
        let result = Self { field, pid, range };
        result.validate()?;
        Ok(result)
    }

    pub fn validate(&self) -> Result<()> {
        let f = focused()?;
        ensure!(
            f.equals(self.field.0) && self.pid == f.pid()? as isize,
            "Focus changed"
        );
        let role = f.get("AXRole")?;
        let area = role.matches("AXTextArea")?;
        ensure!(
            area || role.matches("AXTextField")?,
            "Focus an editable text control"
        );
        // Do not assume a single-line field with an unknown subrole is safe.
        match f.get("AXSubrole") {
            Ok(sub) if sub.matches("AXSecureTextField")? => bail!("Protected field"),
            Err(_) if !area => bail!("Cannot confirm field privacy"),
            _ => (),
        }
        for name in ["AXFocused", "AXEnabled"] {
            ensure!(
                f.get(name)?.equals(unsafe { kCFBooleanTrue }),
                "Inactive field"
            );
        }
        if let Some(range) = &self.range {
            ensure!(f.get("AXSelectedTextRange")?.equals(range.0), "Caret moved");
        }
        let attr = Owned::string("AXSelectedText")?;
        let mut writable = 0;
        ensure!(
            unsafe { AXUIElementIsAttributeSettable(f.0, attr.0, &mut writable) } == 0
                && writable != 0,
            "Selection is read-only"
        );
        Ok(())
    }

    pub fn insert(&self, text: &str) -> Result<()> {
        let value = Owned::string(text)?;
        let attr = Owned::string("AXSelectedText")?;
        self.validate()?;
        ensure!(
            unsafe { AXUIElementSetAttributeValue(self.field.0, attr.0, value.0) } == 0,
            "Accessibility insertion rejected"
        );
        Ok(())
    }
}
