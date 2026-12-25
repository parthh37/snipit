//! The windows on screen, from the window server.

use std::ffi::c_void;

use objc2_core_foundation::{CFDictionary, CFNumber, CFNumberType, CFString, CGRect};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowID, CGWindowListCopyWindowInfo,
    CGWindowListOption,
};

use crate::capture::geometry::Frame;

pub struct Window {
    pub id: CGWindowID,
    pub pid: i32,
    pub layer: i32,
    pub frame: Frame,
    pub alpha: f64,
    /// The program's name, e.g. `Safari`.
    pub app: Option<String>,
    /// Only readable with the Screen Recording permission.
    pub title: Option<String>,
}

/// Normal windows, and the panels and dialogs that float over them (`NSMainMenuWindowLevel` is
/// 24, the Dock 20).
const NORMAL_LAYERS: std::ops::Range<i32> = 0..20;
/// Menus and pop-ups (`NSPopUpMenuWindowLevel`).
const MENU_LAYER: i32 = 101;

/// System furniture that has windows on ordinary layers.
const SKIPPED_APPS: [&str; 4] = [
    "Dock",
    "Window Server",
    "WindowManager",
    "Notification Center",
];

/// Everything on screen, topmost first, except the desktop.
fn on_screen() -> Vec<Window> {
    let options =
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(list) = CGWindowListCopyWindowInfo(options, 0) else {
        return Vec::new();
    };
    (0..list.count())
        .filter_map(|i| {
            let entry = unsafe { list.value_at_index(i) } as *const CFDictionary;
            unsafe { entry.as_ref() }.and_then(read)
        })
        .collect()
}

/// The windows of other programs that a capture can pick: no menu bar, Dock or desktop, and
/// none of Snipit's own.
pub fn pickable() -> Vec<Window> {
    let me = std::process::id() as i32;
    on_screen()
        .into_iter()
        .filter(|w| {
            w.pid != me
                && (NORMAL_LAYERS.contains(&w.layer) || w.layer == MENU_LAYER)
                && w.alpha > 0.0
                && w.frame.width > 1.0
                && w.frame.height > 1.0
                && !w.app.as_deref().is_some_and(|a| SKIPPED_APPS.contains(&a))
        })
        .collect()
}

/// Whether any window of Snipit is still on screen, other than its menu bar icon.
pub fn own_windows_showing() -> bool {
    let me = std::process::id() as i32;
    on_screen()
        .iter()
        .any(|w| w.pid == me && w.layer != 24 && w.layer != 25 && w.alpha > 0.0)
}

fn read(entry: &CFDictionary) -> Option<Window> {
    Some(Window {
        id: number(entry, "kCGWindowNumber")? as CGWindowID,
        pid: number(entry, "kCGWindowOwnerPID")? as i32,
        layer: number(entry, "kCGWindowLayer")? as i32,
        frame: frame(entry)?,
        alpha: number(entry, "kCGWindowAlpha").unwrap_or(1.0),
        app: string(entry, "kCGWindowOwnerName"),
        title: string(entry, "kCGWindowName"),
    })
}

fn value(entry: &CFDictionary, key: &str) -> Option<*const c_void> {
    let key = CFString::from_str(key);
    let value = unsafe { entry.value((&*key as *const CFString).cast()) };
    (!value.is_null()).then_some(value)
}

fn number(entry: &CFDictionary, key: &str) -> Option<f64> {
    let value = value(entry, key)?.cast::<CFNumber>();
    let mut out = 0f64;
    // Converts from whatever kind of number it holds.
    unsafe { (*value).value(CFNumberType::DoubleType, (&raw mut out).cast()) }.then_some(out)
}

fn string(entry: &CFDictionary, key: &str) -> Option<String> {
    let value = value(entry, key)?.cast::<CFString>();
    let text = unsafe { &*value }.to_string();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn frame(entry: &CFDictionary) -> Option<Frame> {
    let bounds = value(entry, "kCGWindowBounds")?.cast::<CFDictionary>();
    let mut r = CGRect::default();
    unsafe { CGRectMakeWithDictionaryRepresentation(Some(&*bounds), &mut r) }.then_some(Frame {
        x: r.origin.x,
        y: r.origin.y,
        width: r.size.width,
        height: r.size.height,
    })
}
