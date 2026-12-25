//! Monitors and screen grabs.

use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGDirectDisplayID, CGDisplayBounds,
    CGDisplayCopyDisplayMode, CGDisplayMode, CGError, CGGetActiveDisplayList, CGImage,
    CGImageAlphaInfo, CGImageByteOrderInfo, CGWindowID, CGWindowImageOption, CGWindowListOption,
    kCGColorSpaceSRGB,
};
use xcap::image::{RgbaImage, imageops};

use crate::capture::geometry::{Frame, Rect, Screen};

/// Every active monitor, the main one first.
pub fn screens() -> Result<Vec<Screen>, String> {
    let mut ids: [CGDirectDisplayID; 16] = [0; 16];
    let mut count = 0;
    let status = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
    if status != CGError::Success {
        return Err(format!("Couldn't list the monitors ({status:?})"));
    }
    Ok(ids[..count as usize].iter().map(|&id| screen(id)).collect())
}

fn screen(id: CGDirectDisplayID) -> Screen {
    let b = CGDisplayBounds(id);
    let frame = Frame {
        x: b.origin.x,
        y: b.origin.y,
        width: b.size.width,
        height: b.size.height,
    };
    // The mode's pixel size is that of the image macOS renders, which is what a grab returns.
    // On a scaled display it isn't the panel's own resolution.
    let mode = CGDisplayCopyDisplayMode(id);
    let pixels = CGDisplayMode::pixel_width(mode.as_deref());
    let points = CGDisplayMode::width(mode.as_deref());
    let scale = if pixels > 0 && points > 0 {
        pixels as f64 / points as f64
    } else {
        1.0
    };
    Screen::from_points(
        frame,
        (frame.width * scale).round() as u32,
        (frame.height * scale).round() as u32,
    )
}

/// What to leave out of a grab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Windows {
    All,
    /// Only what is underneath this window, so the window itself stays out of the picture.
    Below(CGWindowID),
}

/// Grabs `area` (local pixels) of `screen`, in sRGB so colours look the same everywhere.
pub fn grab(screen: &Screen, area: Rect, windows: Windows) -> Result<RgbaImage, String> {
    // macOS only grabs whole points. An area that ends halfway through one would come back
    // stretched, so grab the points it touches and cut it out of those.
    let (points, grabbed) = screen.whole_points(area);
    let rect = CGRect::new(
        CGPoint::new(points.x, points.y),
        CGSize::new(points.width, points.height),
    );
    let (option, window) = match windows {
        Windows::All => (CGWindowListOption::OptionOnScreenOnly, 0),
        Windows::Below(id) => (CGWindowListOption::OptionOnScreenBelowWindow, id),
    };
    // ScreenCaptureKit is the newer way, but it only works through callbacks and can't grab
    // several monitors at one moment.
    #[allow(deprecated)]
    let image = objc2_core_graphics::CGWindowListCreateImage(
        rect,
        option,
        window,
        // A plain grab uses the pixels of the monitor it is on.
        CGWindowImageOption::Default,
    )
    .ok_or("macOS didn't return an image")?;
    let image = to_rgba(&image, grabbed.width, grabbed.height)?;
    if grabbed == area {
        return Ok(image);
    }
    let (x, y) = (area.x - grabbed.x, area.y - grabbed.y);
    Ok(imageops::crop_imm(&image, x as u32, y as u32, area.width, area.height).to_image())
}

/// Draws `image` into a `width` × `height` RGBA buffer in sRGB.
fn to_rgba(image: &CGImage, width: u32, height: u32) -> Result<RgbaImage, String> {
    let mut pixels = draw(image, width, height)?;
    // The screen is opaque; don't let a rounding quirk make a see-through PNG.
    for px in pixels.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    RgbaImage::from_raw(width, height, pixels).ok_or_else(|| "Bad image size".into())
}

/// `image` scaled to `width` × `height`, as sRGB RGBA rows with premultiplied alpha.
pub fn draw(image: &CGImage, width: u32, height: u32) -> Result<Vec<u8>, String> {
    let (w, h) = (width as usize, height as usize);
    let mut pixels = vec![0u8; w * h * 4];
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
        .ok_or("No sRGB colour space")?;
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            w,
            h,
            8,
            w * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0,
        )
    }
    .ok_or("Couldn't make room for the image")?;
    CGContext::draw_image(
        Some(&context),
        CGRect::new(
            CGPoint::new(0.0, 0.0),
            CGSize::new(f64::from(width), f64::from(height)),
        ),
        Some(image),
    );
    // `context` writes into `pixels`, so it has to be gone before they are handed out.
    drop(context);
    Ok(pixels)
}
