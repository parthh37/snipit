use std::{
    collections::BTreeMap,
    path::PathBuf,
    str::FromStr,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_global_shortcut::{
    Code, GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState,
};

use crate::{
    capture::{self, CaptureMode},
    gallery,
    settings::{self, Settings, ShortcutAction},
    tray,
};

/// The main window replaces its settings view with this event's payload (a `SettingsView`)
/// when they change outside it, e.g. launch at login from the tray.
pub const SETTINGS_VIEW_EVENT: &str = "settings-view";

/// Registration problems per action (e.g. the key is already taken by another app).
#[derive(Default)]
pub struct ShortcutErrors(pub Mutex<BTreeMap<ShortcutAction, String>>);

/// Shortcuts switched off from the tray until switched back on (not saved across restarts).
#[derive(Default)]
pub struct ShortcutsPaused(AtomicBool);

pub fn is_paused(app: &AppHandle) -> bool {
    app.state::<ShortcutsPaused>().0.load(Ordering::Relaxed)
}

pub fn set_paused(app: &AppHandle, paused: bool) {
    app.state::<ShortcutsPaused>()
        .0
        .store(paused, Ordering::Relaxed);
    register_all(app);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    settings: Settings,
    shortcut_errors: BTreeMap<ShortcutAction, String>,
    /// Preset shortcuts that could not be registered, by preset id.
    preset_errors: BTreeMap<String, String>,
    autostart: bool,
    /// Windows' "Use the Print screen key to open screen capture" setting is on, which
    /// swallows PrintScreen before Snipit sees it.
    printscreen_reserved_by_windows: bool,
    /// The folder snips are saved in.
    gallery_dir: Option<PathBuf>,
}

pub fn handle(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state != ShortcutState::Pressed {
        return;
    }
    // Only registered while the capture overlays are open.
    if shortcut.id() == escape().id() {
        capture::cancel(app);
        return;
    }
    let settings = settings::get(app);
    let matches = |accel: &str| Shortcut::from_str(accel).is_ok_and(|s| s.id() == shortcut.id());
    if let Some(preset) = settings
        .presets
        .iter()
        .find(|p| p.shortcut.as_deref().is_some_and(matches))
    {
        capture::start_preset(app, &preset.id, false);
        return;
    }
    let action = settings
        .shortcuts
        .iter()
        .find_map(|(action, accel)| matches(accel).then_some(*action));
    match action {
        Some(ShortcutAction::RepeatLastCapture) => capture::repeat(app, false),
        Some(ShortcutAction::CaptureRegion) => capture::start(app, CaptureMode::Interactive, false),
        Some(ShortcutAction::CaptureFullscreen) => {
            capture::start(app, CaptureMode::Fullscreen, false)
        }
        Some(ShortcutAction::CaptureScrolling) => {
            capture::start(app, CaptureMode::Scrolling, false)
        }
        Some(ShortcutAction::AnnotateClipboard) => capture::annotate_clipboard(app),
        None => {}
    }
}

/// Registers every configured shortcut, recording the ones that failed, or none while paused.
pub fn register_all(app: &AppHandle) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if is_paused(app) {
        tray::refresh(app);
        return;
    }
    let register = |accel: &str| {
        Shortcut::from_str(accel)
            .map_err(|e| e.to_string())
            .and_then(|s| gs.register(s).map_err(|e| e.to_string()))
    };
    let settings = settings::get(app);
    let mut errors = BTreeMap::new();
    for (action, accel) in settings.shortcuts {
        if let Err(e) = register(&accel) {
            eprintln!("Could not register {accel} for {action:?}: {e}");
            errors.insert(action, describe_error(&accel, &e));
        }
    }
    let mut preset_errors = BTreeMap::new();
    for preset in settings.presets {
        let Some(accel) = preset.shortcut else {
            continue;
        };
        if let Err(e) = register(&accel) {
            eprintln!("Could not register {accel} for preset {}: {e}", preset.name);
            preset_errors.insert(preset.id, describe_error(&accel, &e));
        }
    }
    *app.state::<ShortcutErrors>().0.lock().unwrap() = errors;
    *app.state::<PresetShortcutErrors>().0.lock().unwrap() = preset_errors;
    tray::refresh(app);
}

/// Registration problems per preset id.
#[derive(Default)]
pub struct PresetShortcutErrors(pub Mutex<BTreeMap<String, String>>);

/// Who already uses `accelerator`, other than `except_action` or the preset `except_preset`.
pub fn clash(
    settings: &Settings,
    accelerator: &str,
    except_action: Option<ShortcutAction>,
    except_preset: Option<&str>,
) -> Result<Option<String>, String> {
    let parsed = Shortcut::from_str(accelerator).map_err(|e| format!("Invalid shortcut: {e}"))?;
    let same = |other: &str| Shortcut::from_str(other).is_ok_and(|s| s.id() == parsed.id());
    if let Some((action, _)) = settings
        .shortcuts
        .iter()
        .find(|(action, accel)| Some(**action) != except_action && same(accel))
    {
        return Ok(Some(format!("\"{}\"", label(*action))));
    }
    Ok(settings
        .presets
        .iter()
        .find(|p| Some(p.id.as_str()) != except_preset && p.shortcut.as_deref().is_some_and(same))
        .map(|p| format!("the {} preset", p.name)))
}

fn describe_error(accel: &str, error: &str) -> String {
    if !error.contains("already registered") {
        format!("Couldn't use this shortcut: {error}")
    } else if accel.contains("PrintScreen") {
        "Another app is using Print Screen (e.g. Snagit, ShareX, Greenshot or OneDrive \
         screenshots, or Windows' \"Use the Print screen key to open screen capture\"). \
         Close or reconfigure it, or pick a different shortcut."
            .into()
    } else {
        "Another app is already using this shortcut. Pick a different one.".into()
    }
}

pub fn view(app: &AppHandle) -> SettingsView {
    use tauri_plugin_autostart::ManagerExt;
    SettingsView {
        settings: settings::get(app),
        shortcut_errors: app.state::<ShortcutErrors>().0.lock().unwrap().clone(),
        preset_errors: app
            .state::<PresetShortcutErrors>()
            .0
            .lock()
            .unwrap()
            .clone(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        printscreen_reserved_by_windows: printscreen_reserved_by_windows(),
        gallery_dir: gallery::configured_dir(app).ok(),
    }
}

/// Tells the main window its settings view changed.
pub fn broadcast_view(app: &AppHandle) {
    let _ = app.emit_to("main", SETTINGS_VIEW_EVENT, &view(app));
}

fn escape() -> Shortcut {
    Shortcut::new(None, Code::Escape)
}

/// Makes Esc cancel the capture whichever window has focus; held only while overlays are open.
/// The plugin blocks until the main thread has registered it, so call this from a worker thread
/// and before the overlays open, so it is always in place before anything can release it.
pub fn grab_escape(app: &AppHandle) {
    if let Err(err) = app.global_shortcut().register(escape()) {
        eprintln!("Couldn't register Esc for the capture overlay: {err}");
    }
}

/// Releases Esc before returning. Call it from a worker thread: it waits for the main thread.
pub fn release_escape_now(app: &AppHandle) {
    if app.global_shortcut().is_registered(escape()) {
        let _ = app.global_shortcut().unregister(escape());
    }
}

/// Safe to call from any thread, including the shortcut handler itself.
pub fn release_escape(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        if app.global_shortcut().is_registered(escape()) {
            let _ = app.global_shortcut().unregister(escape());
        }
    });
}

#[cfg(windows)]
fn printscreen_reserved_by_windows() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;

    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Control Panel\\Keyboard"),
            w!("PrintScreenKeyForSnippingEnabled"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    result.is_ok() && value != 0
}

#[cfg(not(windows))]
fn printscreen_reserved_by_windows() -> bool {
    false
}

#[tauri::command]
pub fn open_keyboard_settings() -> Result<(), String> {
    tauri_plugin_opener::open_url("ms-settings:easeofaccess-keyboard", None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> SettingsView {
    view(&app)
}

/// Binds `action` to `accelerator` (or unbinds it when `None`).
#[tauri::command]
pub fn set_shortcut(
    app: AppHandle,
    action: ShortcutAction,
    accelerator: Option<String>,
) -> Result<SettingsView, String> {
    if let Some(accel) = &accelerator
        && let Some(other) = clash(&settings::get(&app), accel, Some(action), None)?
    {
        return Err(format!("Already used by {other}"));
    }

    settings::update(&app, |s| match accelerator {
        Some(accel) => {
            s.shortcuts.insert(action, accel);
        }
        None => {
            s.shortcuts.remove(&action);
        }
    })?;
    register_all(&app);
    Ok(view(&app))
}

/// Temporarily releases all global shortcuts so the settings recorder can capture them.
#[tauri::command]
pub fn pause_shortcuts(app: AppHandle, paused: bool) {
    if paused {
        let _ = app.global_shortcut().unregister_all();
    } else {
        register_all(&app);
    }
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<SettingsView, String> {
    change_autostart(&app, enabled)?;
    Ok(view(&app))
}

/// Turns launch at login on or off and tells the tray and the main window.
pub fn change_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let launcher = app.autolaunch();
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result.map_err(|e| e.to_string())?;
    settings::update(app, |s| s.autostart_initialized = true)?;
    tray::refresh(app);
    broadcast_view(app);
    Ok(())
}

/// Whether the program is somewhere it will still be at the next login. On macOS a freshly
/// downloaded app may be running from its disk image, or from a random read-only path that
/// macOS makes up until the app has been moved to Applications.
fn installed() -> bool {
    !cfg!(target_os = "macos")
        || std::env::current_exe().is_ok_and(|exe| {
            !exe.starts_with("/Volumes") && !exe.to_string_lossy().contains("/AppTranslocation/")
        })
}

/// Turns launch-at-login on the first time a release build runs.
pub fn init_autostart<R: Runtime>(app: &AppHandle<R>) {
    use tauri_plugin_autostart::ManagerExt;
    if cfg!(debug_assertions) || settings::get(app).autostart_initialized || !installed() {
        return;
    }
    if app.autolaunch().enable().is_ok() {
        let _ = settings::update(app, |s| s.autostart_initialized = true);
    }
}

fn label(action: ShortcutAction) -> &'static str {
    match action {
        ShortcutAction::CaptureRegion => "Capture region or window",
        ShortcutAction::CaptureFullscreen => "Capture full screen",
        ShortcutAction::CaptureScrolling => "Scrolling capture",
        ShortcutAction::AnnotateClipboard => "Annotate clipboard image",
        ShortcutAction::RepeatLastCapture => "Repeat last capture",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_recorder_accelerators() {
        for accel in [
            "PrintScreen",
            "Shift+PrintScreen",
            "Ctrl+Shift+KeyS",
            "Alt+Digit1",
            "Ctrl+Alt+Shift+Super+KeyS",
            "F9",
        ] {
            assert!(Shortcut::from_str(accel).is_ok(), "{accel}");
        }
        assert_eq!(
            Shortcut::from_str("Ctrl+Shift+KeyS").unwrap().id(),
            Shortcut::from_str("shift+control+S").unwrap().id()
        );
    }
}
