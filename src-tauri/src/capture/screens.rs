//! Reads the monitors and grabs their pixels.

#[cfg(target_os = "macos")]
pub use mac::*;
#[cfg(not(target_os = "macos"))]
pub use other::*;

#[cfg(not(target_os = "macos"))]
mod other {
    use xcap::image::RgbaImage;
    use xcap::{Monitor, XCapError};

    use crate::capture::geometry::{Rect, Screen};

    /// Every monitor with what it shows now.
    pub fn freeze() -> Result<Vec<(Screen, RgbaImage)>, String> {
        Monitor::all()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|m| Ok((screen(&m)?, m.capture_image()?)))
            .collect::<Result<_, XCapError>>()
            .map_err(|e| format!("Screen capture failed: {e}"))
    }

    fn screen(m: &Monitor) -> Result<Screen, XCapError> {
        Ok(Screen::from_pixels(Rect::new(
            m.x()?,
            m.y()?,
            m.width()?,
            m.height()?,
        )))
    }

    /// Snipit's windows are excluded from captures here, or gone after a fixed pause.
    pub fn wait_until_clear() {}

    /// Grabs one area again and again.
    pub struct Grabber {
        monitor: Monitor,
        area: Rect,
    }

    impl Grabber {
        /// `area` is local to `on`.
        pub fn new(_app: &tauri::AppHandle, on: Screen, area: Rect) -> Result<Self, String> {
            let monitor = Monitor::all()
                .map_err(|e| e.to_string())?
                .into_iter()
                .find(|m| {
                    screen(m).is_ok_and(|s| (s.bounds.x, s.bounds.y) == (on.bounds.x, on.bounds.y))
                })
                .ok_or("The monitor went away")?;
            Ok(Self { monitor, area })
        }

        /// The monitor's pixels per logical pixel.
        pub fn scale(&self) -> f64 {
            self.monitor.scale_factor().map_or(1.0, f64::from)
        }

        pub fn grab(&self) -> Result<RgbaImage, String> {
            let a = self.area;
            self.monitor
                .capture_region(a.x as u32, a.y as u32, a.width, a.height)
                .map_err(|e| format!("Screen capture failed: {e}"))
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::thread;
    use std::time::{Duration, Instant};

    use xcap::image::RgbaImage;

    use crate::capture::geometry::{Rect, Screen};
    use crate::capture::scroll::STATUS_LABEL;
    use crate::mac::screen::{self, Windows};
    use crate::mac::{window_list, windows};

    /// Every monitor with what it shows now.
    pub fn freeze() -> Result<Vec<(Screen, RgbaImage)>, String> {
        screen::screens()?
            .into_iter()
            .map(|s| Ok((s, screen::grab(&s, s.local(), Windows::All)?)))
            .collect::<Result<_, String>>()
            .map_err(|e| format!("Screen capture failed: {e}"))
    }

    /// Waits until the window server has taken Snipit's own windows off the screen. macOS can't
    /// be relied on to leave protected windows out of captures.
    pub fn wait_until_clear() {
        let deadline = Instant::now() + Duration::from_secs(1);
        let mut waited = false;
        while window_list::own_windows_showing() && Instant::now() < deadline {
            waited = true;
            thread::sleep(Duration::from_millis(10));
        }
        if waited {
            // One more frame, for the screen itself to be redrawn.
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// Grabs one area again and again, without the status pill that floats over it.
    pub struct Grabber {
        screen: Screen,
        area: Rect,
        windows: Windows,
    }

    impl Grabber {
        /// `area` is local to `on`.
        pub fn new(app: &tauri::AppHandle, on: Screen, area: Rect) -> Result<Self, String> {
            if !screen::screens()?.contains(&on) {
                return Err("The monitor went away".into());
            }
            // The pill is above everything else.
            let windows = windows::number(app, STATUS_LABEL).map_or(Windows::All, Windows::Below);
            Ok(Self {
                screen: on,
                area,
                windows,
            })
        }

        /// The monitor's pixels per point.
        pub fn scale(&self) -> f64 {
            self.screen.scale
        }

        pub fn grab(&self) -> Result<RgbaImage, String> {
            screen::grab(&self.screen, self.area, self.windows)
                .map_err(|e| format!("Screen capture failed: {e}"))
        }
    }
}
