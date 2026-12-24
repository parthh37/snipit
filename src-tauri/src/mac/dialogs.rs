//! The folder picker, and the JavaScript dialogs the web view doesn't show by itself.

use std::ffi::CStr;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::mpsc;

use block2::{Block, RcBlock};
use objc2::MainThreadMarker;
use objc2::ffi::class_addMethod;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, Imp, Sel};
use objc2::sel;
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSModalResponse, NSModalResponseOK, NSOpenPanel, NSWindow,
};
use objc2_foundation::{NSString, NSURL};
use objc2_web_kit::WKWebView;
use tauri::{AppHandle, Manager, WebviewWindow};

use super::queue_main;

/// Shows the folder picker, starting in `start`. Returns `None` when cancelled. Blocks until it
/// closes, so call it off the main thread.
pub fn pick_folder(app: &AppHandle, start: Option<&Path>) -> Result<Option<PathBuf>, String> {
    let (done, result) = mpsc::sync_channel(1);
    let start = start.filter(|p| p.is_dir()).map(Path::to_path_buf);
    let main = app.get_webview_window("main");
    queue_main(app, move |mtm| {
        let panel = NSOpenPanel::openPanel(mtm);
        panel.setCanChooseFiles(false);
        panel.setCanChooseDirectories(true);
        panel.setCanCreateDirectories(true);
        panel.setAllowsMultipleSelection(false);
        panel.setMessage(Some(&NSString::from_str("Save snips in")));
        panel.setPrompt(Some(&NSString::from_str("Choose")));
        if let Some(start) = &start {
            let path = NSString::from_str(&start.to_string_lossy());
            panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&path)));
        }
        let picked = {
            let panel = panel.clone();
            move |response: NSModalResponse| {
                let folder = (response == NSModalResponseOK)
                    .then(|| panel.URL()?.path())
                    .flatten()
                    .map(|p| PathBuf::from(p.to_string()));
                let _ = done.send(folder);
            }
        };
        let owner = main.filter(|w| w.is_visible().unwrap_or(false));
        match owner.as_ref().and_then(ns_window) {
            Some(owner) => {
                panel.beginSheetModalForWindow_completionHandler(&owner, &RcBlock::new(picked));
            }
            None => picked(panel.runModal()),
        }
    });
    result
        .recv()
        .map_err(|_| "Couldn't open the folder picker".into())
}

fn ns_window(window: &WebviewWindow) -> Option<Retained<NSWindow>> {
    let pointer = window.ns_window().ok()?;
    unsafe { Retained::retain(pointer.cast::<NSWindow>()) }
}

/// Makes `window.confirm()` and `window.alert()` work in `window`. A web view leaves them to the
/// app, and Tauri's doesn't implement them: `confirm()` would always answer "Cancel" without
/// asking, so nothing could ever be deleted.
pub fn enable_js_dialogs(window: &WebviewWindow) {
    let result = window.with_webview(|webview| {
        let webview = unsafe { &*webview.inner().cast::<WKWebView>() };
        let Some(delegate) = (unsafe { webview.UIDelegate() }) else {
            return;
        };
        let object: &AnyObject = delegate.as_ref();
        let class = std::ptr::from_ref(object.class()).cast_mut();
        // Method types: returns void; self, _cmd, web view, message, frame, completion block.
        const TYPES: &CStr = c"v@:@@@@?";
        let confirm: extern "C-unwind" fn(_, _, _, _, _, _) = confirm;
        let alert: extern "C-unwind" fn(_, _, _, _, _, _) = alert;
        unsafe {
            class_addMethod(
                class,
                sel!(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:),
                std::mem::transmute::<Dialog<Bool>, Imp>(confirm),
                TYPES.as_ptr(),
            );
            class_addMethod(
                class,
                sel!(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:),
                std::mem::transmute::<AlertDialog, Imp>(alert),
                TYPES.as_ptr(),
            );
            // The web view looks up what its delegate can do when it is set.
            webview.setUIDelegate(None);
            webview.setUIDelegate(Some(&delegate));
        }
    });
    if let Err(err) = result {
        eprintln!("Couldn't set up the page's dialogs: {err}");
    }
}

type Dialog<A> = extern "C-unwind" fn(
    NonNull<AnyObject>,
    Sel,
    NonNull<WKWebView>,
    NonNull<NSString>,
    *const AnyObject,
    NonNull<Block<dyn Fn(A)>>,
);
type AlertDialog = extern "C-unwind" fn(
    NonNull<AnyObject>,
    Sel,
    NonNull<WKWebView>,
    NonNull<NSString>,
    *const AnyObject,
    NonNull<Block<dyn Fn()>>,
);

extern "C-unwind" fn confirm(
    _this: NonNull<AnyObject>,
    _cmd: Sel,
    webview: NonNull<WKWebView>,
    message: NonNull<NSString>,
    _frame: *const AnyObject,
    completion: NonNull<Block<dyn Fn(Bool)>>,
) {
    let completion = unsafe { completion.as_ref() }.copy();
    show(webview, message, true, move |ok| {
        completion.call((Bool::new(ok),))
    });
}

extern "C-unwind" fn alert(
    _this: NonNull<AnyObject>,
    _cmd: Sel,
    webview: NonNull<WKWebView>,
    message: NonNull<NSString>,
    _frame: *const AnyObject,
    completion: NonNull<Block<dyn Fn()>>,
) {
    let completion = unsafe { completion.as_ref() }.copy();
    show(webview, message, false, move |_| completion.call(()));
}

/// Shows `message` as a sheet over the page's window.
fn show(
    webview: NonNull<WKWebView>,
    message: NonNull<NSString>,
    can_cancel: bool,
    answer: impl Fn(bool) + 'static,
) {
    let mtm = MainThreadMarker::new().expect("the web view calls its delegate on the main thread");
    let alert = NSAlert::new(mtm);
    alert.setMessageText(unsafe { message.as_ref() });
    alert.addButtonWithTitle(&NSString::from_str("OK"));
    if can_cancel {
        alert.addButtonWithTitle(&NSString::from_str("Cancel"));
    }
    match unsafe { webview.as_ref() }.window() {
        Some(window) => {
            let block = RcBlock::new(move |response: NSModalResponse| {
                answer(response == NSAlertFirstButtonReturn);
            });
            alert.beginSheetModalForWindow_completionHandler(&window, Some(&block));
        }
        None => answer(alert.runModal() == NSAlertFirstButtonReturn),
    }
}
