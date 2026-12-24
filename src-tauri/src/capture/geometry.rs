use serde::{Deserialize, Serialize};

/// A point in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// An axis-aligned rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> i32 {
        self.x + self.width as i32
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.height as i32
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    /// The overlapping area of two rectangles, or `None` if they don't overlap.
    pub fn intersect(&self, other: &Rect) -> Option<Rect> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        (right > x && bottom > y).then(|| Rect::new(x, y, (right - x) as u32, (bottom - y) as u32))
    }

    pub fn translate(&self, dx: i32, dy: i32) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.width, self.height)
    }
}

/// A rectangle in the units the system places windows and the cursor in: physical pixels on
/// Windows, points on macOS.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Frame {
    pub fn contains(&self, (x, y): (f64, f64)) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

impl From<Rect> for Frame {
    fn from(r: Rect) -> Self {
        Self {
            x: r.x.into(),
            y: r.y.into(),
            width: r.width.into(),
            height: r.height.into(),
        }
    }
}

/// One monitor, in both of the coordinate spaces a capture deals with.
///
/// On Windows they are the same. macOS lays its desktop out in points, and each monitor has its
/// own number of pixels per point, so there is no single pixel grid that covers them all.
/// Everything in a capture is therefore in pixels local to a monitor, and this converts to and
/// from the system's units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    /// Global pixel rectangle: the size of the monitor's image, at an origin that keeps monitors
    /// from overlapping. Only ever compared with other rectangles made from a `Screen`.
    pub bounds: Rect,
    /// Where the monitor is on the desktop, in the system's units.
    pub frame: Frame,
    /// Pixels per system unit.
    pub scale: f64,
}

/// Apart from their size, monitors' pixel rectangles are laid out as if every monitor had this
/// many pixels per point. No Mac display has more, so they can't overlap.
#[cfg(any(target_os = "macos", test))]
const POINT_SPREAD: f64 = 4.0;

impl Screen {
    /// A monitor whose system units are pixels.
    #[cfg(any(not(target_os = "macos"), test))]
    pub fn from_pixels(bounds: Rect) -> Self {
        Self {
            bounds,
            frame: bounds.into(),
            scale: 1.0,
        }
    }

    /// A monitor at `frame` in points whose image is `width` × `height` pixels.
    #[cfg(any(target_os = "macos", test))]
    pub fn from_points(frame: Frame, width: u32, height: u32) -> Self {
        let origin = |v: f64| (v * POINT_SPREAD).round() as i32;
        Self {
            bounds: Rect::new(origin(frame.x), origin(frame.y), width, height),
            frame,
            scale: if frame.width > 0.0 {
                f64::from(width) / frame.width
            } else {
                1.0
            },
        }
    }

    /// The part of a system-unit rectangle that is on this monitor, in local pixels.
    pub fn local_rect(&self, r: Frame) -> Option<Rect> {
        let x = |v: f64| ((v - self.frame.x) * self.scale).round() as i32;
        let y = |v: f64| ((v - self.frame.y) * self.scale).round() as i32;
        let (left, top) = (x(r.x), y(r.y));
        let (right, bottom) = (x(r.x + r.width), y(r.y + r.height));
        if right <= left || bottom <= top {
            return None;
        }
        Rect::new(left, top, (right - left) as u32, (bottom - top) as u32).intersect(&self.local())
    }

    /// A point in system units in local pixels, if it is on this monitor.
    pub fn local_point(&self, (x, y): (f64, f64)) -> Option<Point> {
        let p = Point {
            x: ((x - self.frame.x) * self.scale).floor() as i32,
            y: ((y - self.frame.y) * self.scale).floor() as i32,
        };
        self.local().contains(p).then_some(p)
    }

    /// The centre of a local pixel rectangle, in system units.
    pub fn centre_of(&self, local: Rect) -> (f64, f64) {
        (
            self.frame.x + (f64::from(local.x) + f64::from(local.width) / 2.0) / self.scale,
            self.frame.y + (f64::from(local.y) + f64::from(local.height) / 2.0) / self.scale,
        )
    }

    /// The smallest rectangle of whole system units around `local`, and the same in local pixels.
    #[cfg(any(target_os = "macos", test))]
    pub fn whole_points(&self, local: Rect) -> (Frame, Rect) {
        let floor = |v: i32| (f64::from(v) / self.scale).floor();
        let ceil = |v: i32| (f64::from(v) / self.scale).ceil();
        let (left, top) = (floor(local.x), floor(local.y));
        let (right, bottom) = (ceil(local.right()), ceil(local.bottom()));
        let pixels = |v: f64| (v * self.scale).round() as i32;
        let (x, y) = (pixels(left), pixels(top));
        (
            Frame {
                x: self.frame.x + left,
                y: self.frame.y + top,
                width: right - left,
                height: bottom - top,
            },
            Rect::new(
                x,
                y,
                (pixels(right) - x) as u32,
                (pixels(bottom) - y) as u32,
            ),
        )
    }

    /// The whole monitor in its own pixels.
    pub fn local(&self) -> Rect {
        Rect::new(0, 0, self.bounds.width, self.bounds.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intersect_overlapping() {
        let a = Rect::new(0, 0, 100, 100);
        let b = Rect::new(50, -20, 100, 40);
        assert_eq!(a.intersect(&b), Some(Rect::new(50, 0, 50, 20)));
    }

    #[test]
    fn intersect_disjoint_or_touching() {
        let a = Rect::new(0, 0, 100, 100);
        assert_eq!(a.intersect(&Rect::new(200, 0, 10, 10)), None);
        assert_eq!(a.intersect(&Rect::new(100, 0, 10, 10)), None);
    }

    #[test]
    fn whole_points_cover_odd_pixels() {
        let screen = Screen::from_points(frame(1920.0, 0.0, 1280.0, 800.0), 2560, 1600);
        assert_eq!(
            screen.whole_points(Rect::new(240, 321, 601, 200)),
            (
                frame(2040.0, 160.0, 301.0, 101.0),
                Rect::new(240, 320, 602, 202)
            )
        );
        let even = Rect::new(240, 320, 600, 200);
        assert_eq!(screen.whole_points(even).1, even);
    }

    #[test]
    fn contains_is_half_open() {
        let r = Rect::new(-10, -10, 20, 20);
        assert!(r.contains(Point { x: -10, y: -10 }));
        assert!(r.contains(Point { x: 9, y: 9 }));
        assert!(!r.contains(Point { x: 10, y: 0 }));
    }

    #[test]
    fn translate_to_monitor_local() {
        let window = Rect::new(-1500, 200, 800, 600);
        assert_eq!(window.translate(1920, 0), Rect::new(420, 200, 800, 600));
    }

    fn frame(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
        }
    }

    /// A Retina MacBook with a 1x monitor to its right and a Retina one to its left.
    fn mixed() -> [Screen; 3] {
        [
            Screen::from_points(frame(0.0, 0.0, 1440.0, 900.0), 2880, 1800),
            Screen::from_points(frame(1440.0, -180.0, 1920.0, 1080.0), 1920, 1080),
            Screen::from_points(frame(-1280.0, 0.0, 1280.0, 800.0), 2560, 1600),
        ]
    }

    #[test]
    fn pixel_screens_keep_their_coordinates() {
        let screen = Screen::from_pixels(Rect::new(1920, -200, 1920, 1080));
        assert_eq!(
            screen.local_rect(frame(1900.0, 0.0, 120.0, 50.0)),
            Some(Rect::new(0, 200, 100, 50))
        );
        assert_eq!(
            screen.local_point((1925.0, -190.0)),
            Some(Point { x: 5, y: 10 })
        );
        assert_eq!(screen.local_point((1919.0, 0.0)), None);
        assert_eq!(screen.centre_of(Rect::new(0, 0, 100, 50)), (1970.0, -175.0));
    }

    #[test]
    fn point_screens_scale_to_their_own_pixels() {
        let [retina, plain, left] = mixed();
        assert_eq!((retina.scale, plain.scale, left.scale), (2.0, 1.0, 2.0));
        // A window straddling the first two monitors.
        let window = frame(1340.0, 100.0, 300.0, 200.0);
        assert_eq!(
            retina.local_rect(window),
            Some(Rect::new(2680, 200, 200, 400))
        );
        assert_eq!(plain.local_rect(window), Some(Rect::new(0, 280, 200, 200)));
        assert_eq!(left.local_rect(window), None);
        assert_eq!(
            left.local_point((-1279.5, 10.0)),
            Some(Point { x: 1, y: 20 })
        );
        assert_eq!(
            retina.centre_of(Rect::new(200, 100, 400, 200)),
            (200.0, 100.0)
        );
        assert_eq!(plain.centre_of(Rect::new(0, 0, 100, 100)), (1490.0, -130.0));
    }

    #[test]
    fn mixed_scale_screens_never_overlap_in_pixels() {
        let screens = mixed();
        for (i, a) in screens.iter().enumerate() {
            for b in &screens[i + 1..] {
                assert_eq!(a.bounds.intersect(&b.bounds), None);
            }
        }
    }
}
