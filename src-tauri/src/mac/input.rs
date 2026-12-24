//! Reading and moving the mouse, turning its wheel, and bringing windows to the front.

use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::thread;
use std::time::Duration;

use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, CGPoint};
use objc2_core_graphics::{
    CGAssociateMouseAndMouseCursorPosition, CGError, CGEvent, CGEventSource, CGEventSourceStateID,
    CGEventTapLocation, CGMouseButton, CGScrollEventUnit, CGWarpMouseCursorPosition, CGWindowID,
};

use super::window_list;

/// Where the mouse pointer is.
pub fn cursor() -> Option<(f64, f64)> {
    let event = CGEvent::new(None)?;
    let p = CGEvent::location(Some(&event));
    Some((p.x, p.y))
}

pub fn set_cursor((x, y): (f64, f64)) -> bool {
    let moved = CGWarpMouseCursorPosition(CGPoint::new(x, y)) == CGError::Success;
    // Without this the mouse feels stuck for a moment after a warp.
    CGAssociateMouseAndMouseCursorPosition(true);
    moved
}

/// A mouse button is held down, e.g. while dragging out a region.
pub fn mouse_down() -> bool {
    [CGMouseButton::Left, CGMouseButton::Right]
        .into_iter()
        .any(|b| CGEventSource::button_state(CGEventSourceStateID::CombinedSessionState, b))
}

/// How far one notch scrolls, in points. Small enough to place frames in a short area; long
/// steps take many notches.
const NOTCH: i32 = 40;

/// A scroll of one notch; `down` moves towards the end of the page. Injected events aren't
/// touched by the "natural scrolling" setting, which macOS applies to the device's own events.
///
/// Pixel units, because line units scroll by a different amount in every app.
fn wheel_event(down: bool) -> Option<CFRetained<CGEvent>> {
    let delta = if down { -NOTCH } else { NOTCH };
    CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, delta, 0, 0)
}

/// Between notches, so apps don't drop events that arrive all at once.
const NOTCH_GAP: Duration = Duration::from_millis(3);

/// Turns the wheel under the mouse pointer. Needs the Accessibility permission.
pub fn send_wheel(notches: i32) {
    for _ in 0..notches.unsigned_abs() {
        CGEvent::post(
            CGEventTapLocation::HIDEventTap,
            wheel_event(notches > 0).as_deref(),
        );
        thread::sleep(NOTCH_GAP);
    }
}

/// Sends the wheel turns straight to a program, as if the pointer were at `point`.
pub fn send_wheel_to(pid: i32, (x, y): (f64, f64), notches: i32) {
    for _ in 0..notches.unsigned_abs() {
        let event = wheel_event(notches > 0);
        CGEvent::set_location(event.as_deref(), CGPoint::new(x, y));
        CGEvent::post_to_pid(pid, event.as_deref());
        thread::sleep(NOTCH_GAP);
    }
}

/// Makes a program the active one.
pub fn activate(pid: i32) {
    if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
        #[allow(deprecated)]
        app.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
    }
}

/// Hands the focus to the program whose window is on top once Snipit's own are hidden, as
/// Windows does by itself, so its window looks active in the capture.
pub fn activate_top_program() {
    if let Some(w) = window_list::pickable().iter().find(|w| w.layer == 0) {
        activate(w.pid);
    }
}

type AxElement = *const c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> AxElement;
    fn AXUIElementCopyAttributeValue(
        element: AxElement,
        attribute: &CFString,
        value: *mut *const c_void,
    ) -> i32;
    fn AXUIElementSetAttributeValue(
        element: AxElement,
        attribute: &CFString,
        value: *const c_void,
    ) -> i32;
    fn AXUIElementPerformAction(element: AxElement, action: &CFString) -> i32;
    /// Not in the headers, but the only way to match an accessibility element with a window of
    /// the window list.
    fn _AXUIElementGetWindow(element: AxElement, id: *mut CGWindowID) -> i32;
}

/// Brings one window of a program in front of everything else. Best effort; raising that very
/// window needs the Accessibility permission.
pub fn raise(pid: i32, id: CGWindowID) {
    activate(pid);
    unsafe {
        let Some(app) = owned(AXUIElementCreateApplication(pid)) else {
            return;
        };
        let app: AxElement = (&raw const *app).cast();
        let yes = CFBoolean::new(true);
        AXUIElementSetAttributeValue(
            app,
            &CFString::from_static_str("AXFrontmost"),
            (yes as *const CFBoolean).cast(),
        );
        let mut windows = ptr::null();
        AXUIElementCopyAttributeValue(app, &CFString::from_static_str("AXWindows"), &mut windows);
        let Some(windows) = owned(windows).and_then(|w| w.downcast::<CFArray>().ok()) else {
            return;
        };
        for i in 0..windows.count() {
            let window: AxElement = windows.value_at_index(i);
            let mut found = 0;
            if _AXUIElementGetWindow(window, &mut found) == 0 && found == id {
                AXUIElementPerformAction(window, &CFString::from_static_str("AXRaise"));
            }
        }
    }
}

/// Takes over a reference returned by a "Create" or "Copy" function.
unsafe fn owned(value: *const c_void) -> Option<CFRetained<CFType>> {
    NonNull::new(value.cast_mut().cast::<CFType>()).map(|p| unsafe { CFRetained::from_raw(p) })
}
