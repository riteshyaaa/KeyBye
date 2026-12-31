//! Only the visible part of the dock owns desktop space. All coordinates outside
//! the webview are physical pixels, including negative monitor origins.
use super::*;
use anyhow::{Context, Result};
use tauri::{Monitor, PhysicalPosition, PhysicalSize, WebviewWindow};

#[derive(Serialize, Deserialize, Clone)]
pub struct Dock {
    monitor: Option<String>,
    left: bool,
    fraction: f64,
}
impl Default for Dock {
    fn default() -> Self {
        Self {
            monitor: None,
            left: false,
            fraction: 0.54,
        }
    }
}
fn path(app: &AppHandle) -> PathBuf {
    settings(app).with_file_name("widget.json")
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Handle,
    Controls,
    Hint,
    Live,
    Problem,
    Drag,
    Snap,
    Reset,
}

#[derive(Serialize)]
pub struct Placement {
    left: bool,
    above: bool,
}

struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    scale: f64,
}
impl Area {
    fn from(m: &Monitor) -> Self {
        let work = m.work_area();
        Self {
            x: work.position.x,
            y: work.position.y,
            width: work.size.width as i32,
            height: work.size.height as i32,
            scale: m.scale_factor(),
        }
    }
    fn px(&self, v: i32) -> i32 {
        (v as f64 * self.scale).round() as i32
    }
    fn snap(&self, x: i32, y: i32, dock: &mut Dock) {
        dock.left = x < self.x + self.width / 2;
        dock.fraction = ((y - self.y) as f64 / self.height.max(1) as f64).clamp(0., 1.);
    }
    fn bounds(&self, dock: &Dock, shape: Shape) -> (i32, i32, i32, i32, bool) {
        let (width, height) = match shape {
            Shape::Handle | Shape::Snap | Shape::Reset | Shape::Drag => (22, 66),
            Shape::Controls => (132, 66),
            Shape::Hint => (132, 122),
            Shape::Live => (236, 66),
            Shape::Problem => (304, 106),
        };
        let w = self.px(width).min(self.width);
        let h = self.px(height).min(self.height);
        let x = if dock.left {
            self.x
        } else {
            self.x + self.width - w
        };
        let center = (dock.fraction.clamp(0., 1.) * self.height as f64).round() as i32;
        let y = center - self.px(33);
        let above = shape == Shape::Hint && y + h > self.height;
        let top = if above { y + self.px(66) - h } else { y };
        (x, self.y + top.clamp(0, self.height - h), w, h, above)
    }
}

pub fn load(app: &AppHandle) -> Dock {
    fs::read(path(app))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn place(app: &AppHandle, shape: Shape) -> Result<Placement> {
    let w = app.get_webview_window("meter").context("Widget closed")?;
    let state = app.state::<State>();
    let mut dock = state.dock.lock().unwrap().clone();
    if shape == Shape::Reset {
        dock = Dock::default();
    }
    let wayland = desktop_env() == "wayland";
    let cursor = if !wayland && matches!(shape, Shape::Drag | Shape::Snap) {
        Some(app.cursor_position()?)
    } else {
        None
    };
    let monitor = if let Some(p) = cursor {
        app.monitor_from_point(p.x, p.y)?
    } else {
        app.available_monitors()?
            .into_iter()
            .find(|m| dock.monitor.as_ref().is_some() && m.name() == dock.monitor.as_ref())
    }
    .or(app.primary_monitor()?)
    .or(w.current_monitor()?)
    .context("No visible screen")?;
    let area = Area::from(&monitor);
    if shape == Shape::Snap
        && let Some(p) = cursor
    {
        area.snap(p.x as i32, p.y as i32, &mut dock);
    }
    if matches!(shape, Shape::Snap | Shape::Reset) {
        dock.monitor = monitor.name().cloned();
        let file = path(app);
        fs::create_dir_all(file.parent().unwrap())?;
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec(&dock)?)?;
        fs::rename(tmp, file)?;
        *state.dock.lock().unwrap() = dock.clone();
    }
    let (mut x, mut y, width, height, above) = area.bounds(&dock, shape);
    if shape == Shape::Drag
        && let Some(p) = cursor
    {
        x = p.x as i32 - width / 2;
        y = p.y as i32 - height / 2;
    }
    let size = PhysicalSize::new(width as u32, height as u32);
    if !wayland {
        let point = PhysicalPosition::new(x, y);
        #[cfg(windows)]
        platform::place_widget(w.hwnd()?.0 as isize, x, y, width, height)?;
        #[cfg(not(windows))]
        {
            w.set_position(point)?;
            w.set_size(size)?;
        }
        #[cfg(windows)]
        let _ = point;
    } else {
        w.set_size(size)?;
    }
    if !w.is_visible()? {
        w.show()?;
    }
    Ok(Placement {
        left: dock.left,
        above,
    })
}

#[tauri::command]
pub fn widget_layout(window: WebviewWindow, shape: Shape) -> Result<Placement, String> {
    if window.label() != "meter" {
        return Err("Expected widget".into());
    }
    if desktop_env() == "wayland" && shape == Shape::Drag {
        window.start_dragging().map_err(|e| e.to_string())?;
        return Ok(Placement {
            left: false,
            above: false,
        });
    }
    place(window.app_handle(), shape).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn widget_start(window: WebviewWindow, note: bool) {
    if window.label() == "meter" {
        audio::toggle(
            window.app_handle(),
            if note || desktop_env() == "wayland" {
                audio::Origin::Note
            } else {
                audio::Origin::Dock
            },
        )
    }
}

#[tauri::command]
pub fn widget_open(app: AppHandle) {
    show(&app)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snaps_to_nearest_edge_and_respects_taskbar() {
        let area = Area {
            x: -1920,
            y: -100,
            width: 1920,
            height: 1040,
            scale: 1.5,
        };
        let mut dock = Dock::default();
        area.snap(-1700, 930, &mut dock);
        assert!(dock.left);
        let (x, y, w, h, above) = area.bounds(&dock, Shape::Hint);
        assert!(above);
        assert_eq!((x, w, y + h), (-1920, 198, 940));
        area.snap(-55, -99, &mut dock);
        let (x, y, w, _, _) = area.bounds(&dock, Shape::Live);
        assert_eq!((x + w, y), (0, -100));
    }
    #[test]
    fn expands_inward_without_moving_grip() {
        let area = Area {
            x: 1920,
            y: 0,
            width: 2560,
            height: 1440,
            scale: 1.25,
        };
        let dock = Dock::default();
        let (x, y, w, _, _) = area.bounds(&dock, Shape::Handle);
        for shape in [Shape::Controls, Shape::Hint, Shape::Live] {
            let (a, b, c, _, _) = area.bounds(&dock, shape);
            assert_eq!((a + c, b), (x + w, y));
        }
    }
}
