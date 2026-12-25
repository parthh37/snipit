//! The two privacy permissions Snipit can need.

use objc2_core_foundation::{CFBoolean, CFDictionary, CFString};
use objc2_core_graphics::{CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess};

/// Without it macOS hands out captures of nothing but the wallpaper and Snipit's own windows.
pub fn can_record_screen() -> bool {
    CGPreflightScreenCaptureAccess()
}

/// Lists Snipit in System Settings, and shows macOS' own prompt the first time.
pub fn ask_to_record_screen() {
    CGRequestScreenCaptureAccess();
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrustedWithOptions(options: Option<&CFDictionary>) -> u8;
}

/// Needed to turn the mouse wheel in other programs.
pub fn can_control() -> bool {
    unsafe { AXIsProcessTrustedWithOptions(None) != 0 }
}

/// Lists Snipit in System Settings, and shows macOS' own prompt the first time.
pub fn ask_to_control() {
    let key = CFString::from_static_str("AXTrustedCheckOptionPrompt");
    let options =
        CFDictionary::<CFString, CFBoolean>::from_slices(&[&*key], &[CFBoolean::new(true)]);
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) };
}
