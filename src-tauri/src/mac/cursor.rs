//! What the mouse pointer looks like, for drawing it into captures.

use std::time::Duration;

use objc2_app_kit::NSCursor;
use objc2_foundation::NSRect;
use tauri::AppHandle;

use super::{input, on_main, screen};
use crate::capture::cursor::{Cursor, Pixel};
use crate::capture::geometry::Point;

/// The pointer as it is on screen now, in the pixels of the monitor it is on.
pub fn grab(app: &AppHandle) -> Option<Cursor> {
    let position = input::cursor()?;
    let scale = screen::screens()
        .ok()?
        .iter()
        .find(|s| s.local_point(position).is_some())?
        .scale;
    on_main(app, Duration::from_millis(500), move |_| {
        render(position, scale)
    })?
}

fn render((x, y): (f64, f64), scale: f64) -> Option<Cursor> {
    #[allow(deprecated)]
    let cursor = NSCursor::currentSystemCursor()?;
    let image = cursor.image();
    let hotspot = cursor.hotSpot();
    let size = image.size();
    let width = (size.width * scale).round() as u32;
    let height = (size.height * scale).round() as u32;
    if width == 0 || height == 0 || width > 1024 || height > 1024 {
        return None;
    }
    // Asking for the size in pixels picks the sharp version of the pointer on a Retina display.
    let mut wanted = NSRect::default();
    wanted.size.width = width.into();
    wanted.size.height = height.into();
    let picture = unsafe { image.CGImageForProposedRect_context_hints(&mut wanted, None, None) }?;
    let pixels = screen::draw(&picture, width, height).ok()?;
    Some(Cursor {
        origin: Point {
            x: ((x - hotspot.x) * scale).round() as i32,
            y: ((y - hotspot.y) * scale).round() as i32,
        },
        scale,
        width,
        height,
        pixels: pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&px| Pixel::Color(straighten(px)))
            .collect(),
    })
}

/// Undoes premultiplied alpha.
fn straighten([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    if a == 0 {
        return [0; 4];
    }
    let channel = |v: u8| ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
    [channel(r), channel(g), channel(b), a]
}
