// Mouse, keyboard, window list and image checks for the smoke test.
//
//   clang -fobjc-arc -framework AppKit tool.m -o tool
#import <AppKit/AppKit.h>

static void mouse(CGEventType type, CGPoint p) {
  CGEventRef e = CGEventCreateMouseEvent(NULL, type, p, kCGMouseButtonLeft);
  if (type != kCGEventMouseMoved) CGEventSetIntegerValueField(e, kCGMouseEventClickState, 1);
  CGEventSetFlags(e, 0); // or it has the modifiers of the last `key`
  CGEventPost(kCGHIDEventTap, e);
  CFRelease(e);
  usleep(30000);
}

static void glide(CGPoint to, CGEventType type) {
  CGEventRef now = CGEventCreate(NULL);
  CGPoint from = CGEventGetLocation(now);
  CFRelease(now);
  for (int i = 1; i <= 12; i++) {
    CGFloat t = i / 12.0;
    mouse(type, CGPointMake(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t));
  }
}

static int fail(NSString *message) {
  fprintf(stderr, "%s\n", message.UTF8String);
  return 1;
}

/// The image as sRGB RGBA rows.
static NSData *pixels(NSString *path, size_t *w, size_t *h) {
  NSBitmapImageRep *raw = (id)[NSBitmapImageRep imageRepWithContentsOfFile:path];
  if (!raw) return nil;
  *w = raw.pixelsWide;
  *h = raw.pixelsHigh;
  NSMutableData *data = [NSMutableData dataWithLength:*w * *h * 4];
  CGColorSpaceRef srgb = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
  CGContextRef c = CGBitmapContextCreate(data.mutableBytes, *w, *h, 8, *w * 4, srgb,
                                         kCGImageAlphaPremultipliedLast);
  CGContextDrawImage(c, CGRectMake(0, 0, *w, *h), raw.CGImage);
  CGContextRelease(c);
  CGColorSpaceRelease(srgb);
  return data;
}

int main(int argc, char **argv) {
  @autoreleasepool {
    NSMutableArray<NSString *> *a = [NSMutableArray array];
    for (int i = 1; i < argc; i++) [a addObject:@(argv[i])];
    NSString *cmd = a.count ? a[0] : @"";
    double (^n)(NSUInteger) = ^(NSUInteger i) { return a[i].doubleValue; };

    if ([cmd isEqual:@"move"]) {
      glide(CGPointMake(n(1), n(2)), kCGEventMouseMoved);
    } else if ([cmd isEqual:@"click"]) {
      CGPoint p = CGPointMake(n(1), n(2));
      glide(p, kCGEventMouseMoved);
      usleep(150000);
      mouse(kCGEventLeftMouseDown, p);
      mouse(kCGEventLeftMouseUp, p);
    } else if ([cmd isEqual:@"drag"]) {
      // drag x1 y1 x2 y2 [ms to hold on at the end, for a screenshot of the selection]
      CGPoint from = CGPointMake(n(1), n(2)), to = CGPointMake(n(3), n(4));
      glide(from, kCGEventMouseMoved);
      usleep(150000);
      mouse(kCGEventLeftMouseDown, from);
      glide(to, kCGEventLeftMouseDragged);
      usleep(a.count > 5 ? n(5) * 1000 : 150000);
      mouse(kCGEventLeftMouseUp, to);
    } else if ([cmd isEqual:@"key"]) {
      // key <virtual key code> [cmd] [shift] [alt] [ctrl]
      CGEventFlags flags = 0;
      if ([a containsObject:@"cmd"]) flags |= kCGEventFlagMaskCommand;
      if ([a containsObject:@"shift"]) flags |= kCGEventFlagMaskShift;
      if ([a containsObject:@"alt"]) flags |= kCGEventFlagMaskAlternate;
      if ([a containsObject:@"ctrl"]) flags |= kCGEventFlagMaskControl;
      for (int down = 1; down >= 0; down--) {
        CGEventRef e = CGEventCreateKeyboardEvent(NULL, (CGKeyCode)n(1), down);
        CGEventSetFlags(e, flags);
        CGEventPost(kCGHIDEventTap, e);
        CFRelease(e);
        usleep(60000);
      }
    } else if ([cmd isEqual:@"windows"]) {
      // windows [owner]: id layer x,y wxh alpha owner | title
      NSArray *all = CFBridgingRelease(
          CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly, kCGNullWindowID));
      for (NSDictionary *w in all) {
        NSString *owner = w[(id)kCGWindowOwnerName];
        if (a.count > 1 && ![owner isEqual:a[1]]) continue;
        NSDictionary *b = w[(id)kCGWindowBounds];
        NSString *title = w[(id)kCGWindowName] ?: @"";
        printf("%d layer=%d %g,%g %gx%g alpha=%g %s | %s\n", [w[(id)kCGWindowNumber] intValue],
               [w[(id)kCGWindowLayer] intValue], [b[@"X"] doubleValue], [b[@"Y"] doubleValue],
               [b[@"Width"] doubleValue], [b[@"Height"] doubleValue],
               [w[(id)kCGWindowAlpha] doubleValue], owner.UTF8String, title.UTF8String);
      }
    } else if ([cmd isEqual:@"displays"]) {
      // id x y width height scale, main first
      CGDirectDisplayID ids[8];
      uint32_t count = 0;
      CGGetActiveDisplayList(8, ids, &count);
      for (uint32_t i = 0; i < count; i++) {
        CGRect b = CGDisplayBounds(ids[i]);
        CGDisplayModeRef m = CGDisplayCopyDisplayMode(ids[i]);
        printf("%u %g %g %g %g %g\n", ids[i], b.origin.x, b.origin.y, b.size.width, b.size.height,
               CGDisplayModeGetPixelWidth(m) / (double)CGDisplayModeGetWidth(m));
        CGDisplayModeRelease(m);
      }
    } else if ([cmd isEqual:@"front"]) {
      printf("%s\n", NSWorkspace.sharedWorkspace.frontmostApplication.localizedName.UTF8String);
    } else if ([cmd isEqual:@"image"]) {
      // image <png> [x y ...]: width height distinct-colours, then the pixels asked for
      size_t w, h;
      NSData *data = pixels(a[1], &w, &h);
      if (!data) return fail(@"Not an image");
      const uint8_t *px = data.bytes;
      NSMutableSet *colours = [NSMutableSet set];
      for (size_t i = 0; i < w * h; i += 97)
        [colours addObject:@(px[i * 4] << 16 | px[i * 4 + 1] << 8 | px[i * 4 + 2])];
      printf("%zu %zu %lu\n", w, h, (unsigned long)colours.count);
      for (NSUInteger i = 2; i + 1 < a.count; i += 2) {
        size_t x = n(i), y = n(i + 1);
        if (x >= w || y >= h) return fail(@"Pixel outside the image");
        const uint8_t *p = px + (y * w + x) * 4;
        printf("%d %d %d\n", p[0], p[1], p[2]);
      }
    } else if ([cmd isEqual:@"rows"]) {
      // rows <png> <x> <row height in px>: which rows of target.m the column at x shows. Fails
      // unless they count up by one and all but the first and last are whole.
      size_t w, h;
      NSData *data = pixels(a[1], &w, &h);
      if (!data || n(2) >= w) return fail(@"Not an image, or too narrow");
      const uint8_t *px = data.bytes;
      int first = -1, last = -1, run = 0;
      BOOL ok = YES;
      for (size_t y = 0; y < h; y++) {
        const uint8_t *p = px + (y * w + (size_t)n(2)) * 4;
        // Colours may be off by a little after two conversions, so blue decides between rows.
        int odd = p[2] > 130;
        int row = (int)lround((p[0] - 40 - 2 * odd) / 4.0) * 2 + odd;
        if (row < 0 || row > 99 || abs(p[0] - (40 + 2 * row)) > 1 || abs(p[1] - 200) > 2 ||
            abs(p[2] - (odd ? 160 : 100)) > 2)
          continue;
        if (row != last) {
          if (first < 0) {
            first = row;
          } else {
            if (row != last + 1) {
              printf("row %d follows %d at y=%zu\n", row, last, y);
              ok = NO;
            }
            if (last != first && run != (int)n(3)) {
              printf("row %d is %d px high\n", last, run);
              ok = NO;
            }
          }
          last = row;
          run = 0;
        }
        run++;
      }
      printf("rows %d to %d\n", first, last);
      return ok && first >= 0 ? 0 : 1;
    } else {
      return fail(@"Unknown command");
    }
  }
  return 0;
}
