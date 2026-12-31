//! X11 identifies the active app. AT-SPI writes only to its focused text object.
//! A Wayland compositor is never accessed through XWayland as a fallback.
use anyhow::{Context, Result, ensure};
use std::{
    ffi::{CString, c_char, c_void},
    ptr::null_mut,
    sync::OnceLock,
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection,
    protocol::xproto::{AtomEnum, ConnectionExt},
    rust_connection::RustConnection,
};

pub fn x11_session() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_none()
        && !std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s.eq_ignore_ascii_case("wayland"))
        && std::env::var_os("DISPLAY").is_some()
}

fn property(conn: &RustConnection, window: u32, name: &[u8], kind: AtomEnum) -> Result<u32> {
    let atom = conn.intern_atom(true, name)?.reply()?.atom;
    ensure!(atom != 0, "Missing X11 window metadata");
    let reply = conn
        .get_property(false, window, atom, kind, 0, 1)?
        .reply()?;
    reply
        .value32()
        .and_then(|mut v| v.next())
        .filter(|v| *v != 0)
        .context("No active window")
}

fn active() -> Result<(u32, u32)> {
    ensure!(
        x11_session(),
        "Use Record here for manual review under Wayland"
    );
    let (conn, screen) = x11rb::connect(None)?;
    let window = property(
        &conn,
        conn.setup().roots[screen].root,
        b"_NET_ACTIVE_WINDOW",
        AtomEnum::WINDOW,
    )?;
    Ok((
        window,
        property(&conn, window, b"_NET_WM_PID", AtomEnum::CARDINAL)?,
    ))
}
pub fn foreground() -> isize {
    active().map(|(w, _)| w as isize).unwrap_or(0)
}

type Ptr = *mut c_void;
type ErrorSlot = *mut Ptr;
#[link(name = "atspi")]
unsafe extern "C" {
    fn atspi_init() -> i32;
    fn atspi_get_desktop(index: i32) -> Ptr;
    fn atspi_accessible_get_child_count(obj: Ptr, err: ErrorSlot) -> i32;
    fn atspi_accessible_get_child_at_index(obj: Ptr, index: i32, err: ErrorSlot) -> Ptr;
    fn atspi_accessible_get_process_id(obj: Ptr, err: ErrorSlot) -> u32;
    fn atspi_accessible_get_role(obj: Ptr, err: ErrorSlot) -> i32;
    fn atspi_accessible_get_state_set(obj: Ptr) -> Ptr;
    fn atspi_accessible_clear_cache(obj: Ptr);
    fn atspi_state_set_contains(set: Ptr, state: i32) -> i32;
    fn atspi_accessible_get_editable_text_iface(obj: Ptr) -> Ptr;
    fn atspi_accessible_get_text_iface(obj: Ptr) -> Ptr;
    fn atspi_text_get_caret_offset(obj: Ptr, err: ErrorSlot) -> i32;
    fn atspi_text_get_n_selections(obj: Ptr, err: ErrorSlot) -> i32;
    fn atspi_editable_text_insert_text(
        obj: Ptr,
        offset: i32,
        text: *const c_char,
        len: i32,
        err: ErrorSlot,
    ) -> i32;
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_unref(obj: Ptr);
}

// AT-SPI2 public enum values from atspi-constants.h. Password text (40) is excluded.
const ACTIVE: i32 = 1;
const EDITABLE: i32 = 7;
const ENABLED: i32 = 8;
const FOCUSED: i32 = 12;
const TEXT: i32 = 61;
const ENTRY: i32 = 79;

// These AT-SPI functions return owned references. Never dereference the pointers.
struct Object(Ptr);
impl Drop for Object {
    fn drop(&mut self) {
        unsafe { g_object_unref(self.0) }
    }
}
impl Object {
    fn from(p: Ptr) -> Option<Self> {
        (!p.is_null()).then(|| Self(p))
    }
    fn children(&self) -> impl Iterator<Item = Self> + '_ {
        let n = unsafe { atspi_accessible_get_child_count(self.0, null_mut()) }.clamp(0, 256);
        (0..n).filter_map(|i| {
            Self::from(unsafe { atspi_accessible_get_child_at_index(self.0, i, null_mut()) })
        })
    }
    fn has(&self, state: i32) -> bool {
        Self::from(unsafe { atspi_accessible_get_state_set(self.0) })
            .is_some_and(|set| unsafe { atspi_state_set_contains(set.0, state) != 0 })
    }
}

pub struct Target {
    window: u32,
    pid: u32,
    frame: Object,
    field: Object,
    caret: i32,
}
fn caret(field: &Object) -> Result<i32> {
    unsafe {
        let source =
            Object::from(atspi_accessible_get_text_iface(field.0)).context("No Text interface")?;
        let at = atspi_text_get_caret_offset(source.0, null_mut());
        ensure!(
            at >= 0 && atspi_text_get_n_selections(source.0, null_mut()) == 0,
            "Use an unselected insertion point"
        );
        Ok(at)
    }
}
impl Target {
    pub fn capture(window: isize) -> Result<Self> {
        static INIT: OnceLock<i32> = OnceLock::new();
        ensure!(
            matches!(*INIT.get_or_init(|| unsafe { atspi_init() }), 0 | 1),
            "AT-SPI is unavailable"
        );
        let (current, pid) = active()?;
        ensure!(current as isize == window, "Window changed");
        let desktop =
            Object::from(unsafe { atspi_get_desktop(0) }).context("No accessible desktop")?;
        let app = desktop
            .children()
            .find(|child| unsafe { atspi_accessible_get_process_id(child.0, null_mut()) == pid })
            .context("No accessible app")?;
        unsafe { atspi_accessible_clear_cache(app.0) };
        let frame = app
            .children()
            .find(|w| w.has(ACTIVE))
            .context("No active frame")?;
        let mut queue = std::collections::VecDeque::from_iter(frame.children());
        let start = Instant::now();
        let mut found = None;
        for _ in 0..512 {
            let Some(node) = queue.pop_front() else { break };
            ensure!(
                start.elapsed() < Duration::from_secs(2),
                "Focus search timed out"
            );
            if node.has(FOCUSED) {
                found = Some(node);
                break;
            }
            queue.extend(node.children().take(512 - queue.len().min(512)));
        }
        let field = found.context("Cannot confirm text focus")?;
        let target = Self {
            window: current,
            pid,
            frame,
            caret: caret(&field)?,
            field,
        };
        target.validate()?;
        Ok(target)
    }

    pub fn validate(&self) -> Result<()> {
        let f = &self.field;
        unsafe { atspi_accessible_clear_cache(self.frame.0) };
        let role = unsafe { atspi_accessible_get_role(f.0, null_mut()) };
        ensure!(
            matches!(role, TEXT | ENTRY) && f.has(FOCUSED) && f.has(EDITABLE) && f.has(ENABLED),
            "Unsupported or protected field"
        );
        ensure!(
            self.frame.has(ACTIVE) && active()? == (self.window, self.pid),
            "Focus changed"
        );
        ensure!(caret(f)? == self.caret, "Caret moved");
        Ok(())
    }

    pub fn insert(&self, text: &str) -> Result<()> {
        let text = CString::new(text)?;
        let len = i32::try_from(text.as_bytes().len())?;
        self.validate()?;
        unsafe {
            let editable = Object::from(atspi_accessible_get_editable_text_iface(self.field.0))
                .context("No EditableText")?;
            self.validate()?;
            ensure!(
                atspi_editable_text_insert_text(
                    editable.0,
                    self.caret,
                    text.as_ptr(),
                    len,
                    null_mut()
                ) != 0,
                "AT-SPI insertion rejected"
            );
        }
        Ok(())
    }
}
