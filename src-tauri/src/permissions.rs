//! macOS asks people before a program may read the screen or control other programs. Snipit
//! checks first: without the permission macOS would quietly hand it pictures of the bare
//! wallpaper. Windows has no such permissions, so there everything is always allowed.

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

/// A capture couldn't start for want of a permission; payload [`Permission`].
#[cfg(target_os = "macos")]
const NEEDED_EVENT: &str = "permission:needed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    ScreenRecording,
    /// Turning the mouse wheel for scrolling captures.
    Accessibility,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
    screen_recording: bool,
    accessibility: bool,
}

#[cfg(target_os = "macos")]
fn current() -> Permissions {
    use crate::mac::permissions;
    Permissions {
        screen_recording: permissions::can_record_screen(),
        accessibility: permissions::can_control(),
    }
}

#[cfg(not(target_os = "macos"))]
fn current() -> Permissions {
    Permissions {
        screen_recording: true,
        accessibility: true,
    }
}

/// Whether a capture may go ahead. If not, macOS' prompt appears (it only does the first time)
/// and the main window explains what to do.
#[cfg(target_os = "macos")]
pub fn ensure(app: &AppHandle, scrolling: bool) -> bool {
    use crate::mac::permissions;
    use tauri::Emitter;

    let now = current();
    let missing = if !now.screen_recording {
        permissions::ask_to_record_screen();
        Permission::ScreenRecording
    } else if scrolling && !now.accessibility {
        permissions::ask_to_control();
        Permission::Accessibility
    } else {
        return true;
    };
    eprintln!("Not capturing: Snipit has no {missing:?} permission");
    crate::tray::show_main_window(app);
    let _ = app.emit_to("main", NEEDED_EVENT, missing);
    false
}

#[tauri::command]
pub fn get_permissions() -> Permissions {
    current()
}

/// Opens the page of System Settings where `permission` is switched on.
#[tauri::command]
pub fn open_permission_settings(permission: Permission) -> Result<(), String> {
    let page = match permission {
        Permission::ScreenRecording => "Privacy_ScreenCapture",
        Permission::Accessibility => "Privacy_Accessibility",
    };
    tauri_plugin_opener::open_url(
        format!("x-apple.systempreferences:com.apple.preference.security?{page}"),
        None::<&str>,
    )
    .map_err(|e| e.to_string())
}

/// macOS only lets a program record the screen after it has been started again.
#[tauri::command]
pub fn restart_app(app: AppHandle) {
    app.request_restart();
}
