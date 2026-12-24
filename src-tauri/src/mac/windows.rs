//! Makes Snipit's floating windows the kind of panel that macOS lets cover the menu bar and
//! other programs' full-screen spaces, and places them.
//!
//! A program with a Dock icon can't put an ordinary window over someone else's full-screen
//! space, and giving a window the keyboard means switching to its program, which changes what is
//! on screen. An `NSPanel` that doesn't activate its program has neither problem, but Tauri only
//! makes `NSWindow`s. Changing the class of a finished window is a common way out, but AppKit
//! throws when such a window goes away: it can't find the observers it added under the old
//! class. So here the windows are panels from the moment their memory is allocated.

use std::ffi::c_void;

use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{ClassType, MainThreadMarker, define_class, ffi, msg_send, sel};
use objc2_app_kit::{
    NSEvent, NSPanel, NSResponder, NSScreen, NSWindow, NSWindowAnimationBehavior,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_graphics::CGWindowID;
use objc2_foundation::{NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize};
use tauri::{AppHandle, Manager, WebviewWindow};

use super::queue_main;
use crate::capture::geometry::Frame;

define_class!(
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = objc2::MainThreadOnly]
    #[name = "SnipitPanel"]
    struct Panel;

    impl Panel {
        /// Only the overlays take the keyboard, not the widget and the status pills.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            self.level() == OVERLAY_LEVEL
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }

        /// AppKit would push the window out from under the menu bar.
        #[unsafe(method(constrainFrameRect:toScreen:))]
        fn constrain_frame_rect(&self, frame: NSRect, _screen: Option<&NSScreen>) -> NSRect {
            frame
        }
    }
);

/// The window class of tao, the library under Tauri that makes the windows.
fn tao_window() -> Option<&'static AnyClass> {
    AnyClass::get(c"TaoWindow")
}

/// Makes every window that Tauri builds from now on a [`Panel`]. To be called once the main
/// window, the only one that isn't, exists.
pub fn build_panels(_mtm: MainThreadMarker) {
    let Some(tao) = tao_window() else {
        eprintln!("Snipit's overlays won't be panels: Tauri's window class is gone");
        return;
    };
    // A panel must be nothing but a window with other behaviour, as tao initialises and uses it
    // as one.
    if NSPanel::class().instance_size() != NSWindow::class().instance_size()
        || tao.superclass() != Some(NSWindow::class())
    {
        eprintln!("Snipit's overlays won't be panels: this macOS lays them out differently");
        return;
    }
    unsafe {
        let allocate: unsafe extern "C-unwind" fn(&AnyClass, Sel, *mut c_void) -> *mut AnyObject =
            allocate_panel;
        ffi::class_addMethod(
            std::ptr::from_ref(tao.metaclass()).cast_mut(),
            sel!(allocWithZone:),
            std::mem::transmute::<
                unsafe extern "C-unwind" fn(&AnyClass, Sel, *mut c_void) -> *mut AnyObject,
                Imp,
            >(allocate),
            c"@@:^v".as_ptr(),
        );
    }
}

/// `+[TaoWindow allocWithZone:]`: a panel with room for the fields tao adds to its windows. They
/// are only read through tao's own code, and none needs cleaning up.
unsafe extern "C-unwind" fn allocate_panel(
    tao: &AnyClass,
    _: Sel,
    _zone: *mut c_void,
) -> *mut AnyObject {
    let panel = Panel::class();
    let fields = tao.instance_size().saturating_sub(panel.instance_size());
    unsafe { ffi::class_createInstance(panel, fields) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Covers a whole monitor, menu bar and Dock included, and takes the keyboard.
    Overlay,
    /// Information over everything, overlays included.
    Pill,
    /// Floats over ordinary windows, on every desktop but not over full-screen programs.
    Widget,
}

/// `NSScreenSaverWindowLevel`: over the menu bar, the Dock, menus and notifications.
const OVERLAY_LEVEL: isize = 1000;
/// `NSFloatingWindowLevel`.
const FLOATING_LEVEL: isize = 3;

/// Lets the overlays change the pointer although Snipit isn't the active program; otherwise the
/// arrow of the program underneath would cover the crosshair. There is no public way to ask for
/// this, so it is looked up by name and skipped if it is gone.
pub fn control_pointer_in_background() {
    use objc2_core_foundation::{CFBoolean, CFString};
    use std::ffi::{CStr, c_char, c_void};

    type Connection = unsafe extern "C" fn() -> i32;
    type SetProperty = unsafe extern "C" fn(i32, i32, &CFString, &CFBoolean) -> i32;
    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    /// `RTLD_DEFAULT`: search everything that is loaded.
    const EVERYWHERE: *mut c_void = -2isize as *mut c_void;
    let find = |name: &CStr| {
        let symbol = unsafe { dlsym(EVERYWHERE, name.as_ptr()) };
        (!symbol.is_null()).then_some(symbol)
    };
    if let (Some(connection), Some(set)) = (
        find(c"CGSMainConnectionID"),
        find(c"CGSSetConnectionProperty"),
    ) {
        unsafe {
            let connection = std::mem::transmute::<*mut c_void, Connection>(connection)();
            std::mem::transmute::<*mut c_void, SetProperty>(set)(
                connection,
                connection,
                &CFString::from_static_str("SetsCursorInBackground"),
                CFBoolean::new(true),
            );
        }
    }
}

fn ns_window<'a>(window: &WebviewWindow, _mtm: MainThreadMarker) -> Option<&'a NSWindow> {
    unsafe { window.ns_window().ok()?.cast::<NSWindow>().as_ref() }
}

/// Runs `task` on the main thread with the window labelled `label`, if it still exists.
fn with_window(app: &AppHandle, label: &str, task: impl FnOnce(&NSWindow) + Send + 'static) {
    let label = label.to_owned();
    let handle = app.clone();
    queue_main(app, move |mtm| {
        if let Some(window) = handle
            .get_webview_window(&label)
            .and_then(|w| ns_window(&w, mtm))
        {
            task(window);
        }
    });
}

/// Prepares a window that was just built, before it is shown for the first time.
pub fn make_panel(window: &WebviewWindow, kind: Kind) {
    with_window(window.app_handle(), window.label(), move |window| {
        if window.isKindOfClass(Panel::class()) {
            window.setStyleMask(window.styleMask() | NSWindowStyleMask::NonactivatingPanel);
        }
        // The style only counts for windows that start out with it, unless told like this.
        if window.respondsToSelector(sel!(_setPreventsActivation:)) {
            let _: () = unsafe { msg_send![window, _setPreventsActivation: true] };
        }
        window.setHidesOnDeactivate(false);
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        let everywhere = NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle;
        let (level, behavior) = match kind {
            Kind::Overlay => (
                OVERLAY_LEVEL,
                everywhere | NSWindowCollectionBehavior::FullScreenAuxiliary,
            ),
            Kind::Pill => (
                OVERLAY_LEVEL + 1,
                everywhere | NSWindowCollectionBehavior::FullScreenAuxiliary,
            ),
            Kind::Widget => (
                FLOATING_LEVEL,
                everywhere | NSWindowCollectionBehavior::FullScreenNone,
            ),
        };
        window.setLevel(level);
        window.setCollectionBehavior(behavior);
    });
}

/// The height of the main display, where AppKit's upside-down coordinates start.
fn main_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm)
        .firstObject()
        .map_or(0.0, |s| s.frame().size.height)
}

/// Moves and resizes the window labelled `label`.
pub fn set_frame(app: &AppHandle, label: &str, f: Frame) {
    with_window(app, label, move |window| {
        let mtm = MainThreadMarker::from(window);
        let rect = NSRect::new(
            NSPoint::new(f.x, main_height(mtm) - f.y - f.height),
            NSSize::new(f.width, f.height),
        );
        window.setFrame_display(rect, true);
    });
}

/// Where a window is.
pub fn frame(app: &AppHandle, label: &str) -> Option<Frame> {
    let window = app.get_webview_window(label)?;
    super::on_main(app, std::time::Duration::from_millis(500), move |mtm| {
        let r = ns_window(&window, mtm)?.frame();
        Some(Frame {
            x: r.origin.x,
            y: main_height(mtm) - r.origin.y - r.size.height,
            width: r.size.width,
            height: r.size.height,
        })
    })?
}

/// Puts an overlay on screen, still invisible so its page can draw first; see [`reveal`].
pub fn order_front(app: &AppHandle, label: &str) {
    with_window(app, label, |window| {
        window.setAlphaValue(0.0);
        window.orderFrontRegardless();
    });
}

/// Puts a window on screen without activating Snipit.
pub fn order_in(app: &AppHandle, label: &str) {
    with_window(app, label, |window| window.orderFrontRegardless());
}

pub fn reveal(app: &AppHandle, label: &str) {
    with_window(app, label, |window| window.setAlphaValue(1.0));
}

/// Gives an overlay the keyboard, unless a mouse button is held: a drag stays with its overlay.
pub fn focus(app: &AppHandle, label: &str) {
    with_window(app, label, |window| {
        if NSEvent::pressedMouseButtons() == 0 && !window.isKeyWindow() {
            window.makeKeyWindow();
        }
    });
}

/// The window server's number for a window that is on screen.
pub fn number(app: &AppHandle, label: &str) -> Option<CGWindowID> {
    let window = app.get_webview_window(label)?;
    super::on_main(app, std::time::Duration::from_secs(1), move |mtm| {
        CGWindowID::try_from(ns_window(&window, mtm)?.windowNumber()).ok()
    })?
    .filter(|&n| n > 0)
}
