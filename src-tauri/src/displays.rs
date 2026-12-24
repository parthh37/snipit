//! Where the small floating windows (widget, countdown, scrolling status) can go.
//!
//! Windows places windows in physical pixels, and a monitor's scale factor says how large a
//! logical pixel is there. macOS places them in points, which already are logical pixels, on one
//! desktop whatever the scale of each monitor; Tauri's "physical" positions are ambiguous there
//! once two monitors have different scales. So on macOS all of this is in points and the scale
//! is always 1.

use tauri::{AppHandle, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow};

/// A rectangle on the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub fn right(self) -> i32 {
        self.x + self.width
    }

    pub fn bottom(self) -> i32 {
        self.y + self.height
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Display {
    pub bounds: Area,
    /// The part not covered by the taskbar, or by the menu bar and the Dock.
    pub work_area: Area,
    /// Desktop units per logical pixel.
    pub scale: f64,
}

impl Display {
    fn new(monitor: &Monitor) -> Self {
        let own = monitor.scale_factor();
        // Tauri multiplies each monitor's points by that monitor's scale.
        let (divide, scale) = if cfg!(target_os = "macos") {
            (own, 1.0)
        } else {
            (1.0, own)
        };
        let area = |p: PhysicalPosition<i32>, s: PhysicalSize<u32>| {
            let unit = |v: f64| (v / divide).round() as i32;
            Area {
                x: unit(p.x.into()),
                y: unit(p.y.into()),
                width: unit(s.width.into()),
                height: unit(s.height.into()),
            }
        };
        let work = monitor.work_area();
        Self {
            bounds: area(*monitor.position(), *monitor.size()),
            work_area: area(work.position, work.size),
            scale,
        }
    }

    /// The logical size `(width, height)` in desktop units.
    pub fn size(&self, (width, height): (f64, f64)) -> PhysicalSize<u32> {
        let unit = |v: f64| (v * self.scale).round() as u32;
        PhysicalSize::new(unit(width), unit(height))
    }
}

/// The display containing the point, if any is connected there.
pub fn containing(app: &AppHandle, x: i32, y: i32) -> Option<Display> {
    let monitors = app.available_monitors().ok()?;
    monitors
        .iter()
        .map(Display::new)
        .find(|d| d.bounds.contains(x, y))
}

pub fn primary(app: &AppHandle) -> Option<Display> {
    app.primary_monitor()
        .ok()
        .flatten()
        .or_else(|| app.available_monitors().ok()?.into_iter().next())
        .map(|m| Display::new(&m))
}

/// The display with the mouse pointer on it, or the primary one.
pub fn under_cursor(app: &AppHandle) -> Option<Display> {
    cursor(app)
        .and_then(|(x, y)| containing(app, x.floor() as i32, y.floor() as i32))
        .or_else(|| primary(app))
}

/// Where the mouse pointer is.
#[cfg(target_os = "macos")]
pub fn cursor(_app: &AppHandle) -> Option<(f64, f64)> {
    crate::mac::input::cursor()
}

#[cfg(not(target_os = "macos"))]
pub fn cursor(app: &AppHandle) -> Option<(f64, f64)> {
    app.cursor_position().ok().map(|p| (p.x, p.y))
}

/// Moves and resizes a window.
#[cfg(target_os = "macos")]
pub fn place(window: &WebviewWindow, position: PhysicalPosition<i32>, size: PhysicalSize<u32>) {
    use crate::capture::geometry::Rect;
    use tauri::Manager;
    let rect = Rect::new(position.x, position.y, size.width, size.height);
    crate::mac::windows::set_frame(window.app_handle(), window.label(), rect.into());
}

#[cfg(not(target_os = "macos"))]
pub fn place(window: &WebviewWindow, position: PhysicalPosition<i32>, size: PhysicalSize<u32>) {
    // Moving first lets Windows apply the new monitor's DPI before the final size is set.
    let _ = window.set_position(position);
    if window.outer_size().ok() != Some(size) {
        let _ = window.set_size(size);
        let _ = window.set_position(position);
    }
}

/// Where a window is.
#[cfg(target_os = "macos")]
pub fn placement(window: &WebviewWindow) -> Option<(PhysicalPosition<i32>, PhysicalSize<u32>)> {
    use tauri::Manager;
    let f = crate::mac::windows::frame(window.app_handle(), window.label())?;
    Some((
        PhysicalPosition::new(f.x.round() as i32, f.y.round() as i32),
        PhysicalSize::new(f.width.round() as u32, f.height.round() as u32),
    ))
}

#[cfg(not(target_os = "macos"))]
pub fn placement(window: &WebviewWindow) -> Option<(PhysicalPosition<i32>, PhysicalSize<u32>)> {
    Some((window.outer_position().ok()?, window.outer_size().ok()?))
}

/// What a floating window is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Floating {
    /// The widget, over ordinary windows.
    Widget,
    /// The countdown and the scrolling status, over everything.
    Pill,
}

/// Finishes a floating window that was just built hidden. The builder's options are enough
/// everywhere but on macOS.
pub fn prepare(window: &WebviewWindow, floating: Floating) {
    #[cfg(target_os = "macos")]
    {
        use crate::mac::windows::{Kind, make_panel};
        make_panel(
            window,
            match floating {
                Floating::Widget => Kind::Widget,
                Floating::Pill => Kind::Pill,
            },
        );
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (window, floating);
}

/// Shows a floating window without touching the focus.
pub fn show(window: &WebviewWindow) {
    #[cfg(target_os = "macos")]
    {
        use tauri::Manager;
        crate::mac::windows::order_in(window.app_handle(), window.label());
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window.show();
}
