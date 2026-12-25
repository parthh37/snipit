//! The macOS side of what Windows' API does elsewhere: grabbing the screen, listing windows,
//! input, overlay windows and permissions.
//!
//! Coordinates are the ones CoreGraphics and the window list use: points, with the origin at the
//! top left of the main display and y going down. AppKit's bottom-up ones only appear in
//! [`windows`].

pub mod cursor;
pub mod dialogs;
pub mod input;
pub mod permissions;
pub mod screen;
pub mod window_list;
pub mod windows;

use std::sync::mpsc;
use std::time::Duration;

use objc2::MainThreadMarker;
use tauri::AppHandle;

/// Runs `task` on the main thread, where AppKit has to be called, and waits for its result.
/// `None` if the main thread is too busy to answer within `timeout`.
pub fn on_main<T: Send + 'static>(
    app: &AppHandle,
    timeout: Duration,
    task: impl FnOnce(MainThreadMarker) -> T + Send + 'static,
) -> Option<T> {
    if let Some(mtm) = MainThreadMarker::new() {
        return Some(task(mtm));
    }
    let (done, result) = mpsc::sync_channel(1);
    app.run_on_main_thread(move || {
        let mtm = MainThreadMarker::new().expect("runs on the main thread");
        let _ = done.send(task(mtm));
    })
    .ok()?;
    result.recv_timeout(timeout).ok()
}

/// Queues `task` for the main thread without waiting; runs it right away when already there.
pub fn queue_main(app: &AppHandle, task: impl FnOnce(MainThreadMarker) + Send + 'static) {
    let _ = app.run_on_main_thread(move || {
        task(MainThreadMarker::new().expect("runs on the main thread"));
    });
}
