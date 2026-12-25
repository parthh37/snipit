// A program with known contents to capture: a window whose view is 100 numbered rows, each
// painted in a colour that encodes its number, in a scroll view.
//
//   clang -fobjc-arc -framework AppKit target.m -o target
//   ./target <x> <y> <width> <height> [fullscreen]    in points, from the top left
#import <AppKit/AppKit.h>

static const int ROWS = 100;
static const CGFloat ROW = 40;

@interface Rows : NSView
@end
@implementation Rows
- (BOOL)isFlipped {
  return YES;
}
- (void)drawRect:(NSRect)dirty {
  for (int i = 0; i < ROWS; i++) {
    NSRect r = NSMakeRect(0, i * ROW, self.bounds.size.width, ROW);
    // sRGB (40 + 2i, 200, 100 or 160).
    [[NSColor colorWithSRGBRed:(40 + 2 * i) / 255.0
                         green:200 / 255.0
                          blue:(i % 2 ? 160 : 100) / 255.0
                         alpha:1] setFill];
    NSRectFill(r);
    NSString *bar = [@"" stringByPaddingToLength:i % 30 withString:@"#" startingAtIndex:0];
    [[NSString stringWithFormat:@"Row %d %@", i, bar]
           drawAtPoint:NSMakePoint(80, r.origin.y + 8)
        withAttributes:@{NSFontAttributeName : [NSFont systemFontOfSize:18]}];
  }
}
@end

int main(int argc, char **argv) {
  @autoreleasepool {
    if (argc < 5) return 1;
    [NSApplication sharedApplication];
    NSApp.activationPolicy = NSApplicationActivationPolicyRegular;
    CGFloat x = atof(argv[1]), y = atof(argv[2]), w = atof(argv[3]), h = atof(argv[4]);
    CGFloat top = NSScreen.screens[0].frame.size.height;
    NSWindow *window = [[NSWindow alloc]
        initWithContentRect:NSMakeRect(0, 0, w, h)
                  styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskResizable
                    backing:NSBackingStoreBuffered
                      defer:NO];
    window.title = @"Smoke target";
    window.collectionBehavior = NSWindowCollectionBehaviorFullScreenPrimary;
    [window setFrame:NSMakeRect(x, top - y - h, w, h) display:YES];
    NSScrollView *scroll = [[NSScrollView alloc] initWithFrame:window.contentView.bounds];
    scroll.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    scroll.hasVerticalScroller = YES;
    Rows *rows = [[Rows alloc] initWithFrame:NSMakeRect(0, 0, w, ROWS * ROW)];
    rows.autoresizingMask = NSViewWidthSizable;
    scroll.documentView = rows;
    window.contentView = scroll;
    [window makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
    if (argc > 5) {
      dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
        [window toggleFullScreen:nil];
      });
    }
    [NSApp run];
  }
}
