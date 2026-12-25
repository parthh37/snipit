// Adds a virtual Retina (2x) monitor for as long as it runs, so the smoke test covers a
// mixed-scale, two-monitor desktop. CGVirtualDisplay is a private CoreGraphics API: fine for a
// throwaway CI machine, never used by the app itself.
//
//   clang -fobjc-arc -framework Foundation -framework CoreGraphics virtual-display.m -o vd
//   ./vd <width> <height>     size in points; the pixels are twice that
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>

@interface CGVirtualDisplayDescriptor : NSObject
@property(retain, nonatomic) NSString *name;
@property(nonatomic) unsigned int maxPixelsWide, maxPixelsHigh, productID, vendorID, serialNum;
@property(nonatomic) CGSize sizeInMillimeters;
- (void)setDispatchQueue:(dispatch_queue_t)queue;
@end
@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(unsigned int)w height:(unsigned int)h refreshRate:(double)r;
@end
@interface CGVirtualDisplaySettings : NSObject
@property(retain, nonatomic) NSArray *modes;
@property(nonatomic) unsigned int hiDPI;
@end
@interface CGVirtualDisplay : NSObject
@property(readonly, nonatomic) unsigned int displayID;
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)descriptor;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)settings;
@end

int main(int argc, char **argv) {
  @autoreleasepool {
    unsigned w = argc > 2 ? atoi(argv[1]) : 1280, h = argc > 2 ? atoi(argv[2]) : 800;
    CGVirtualDisplayDescriptor *d = [NSClassFromString(@"CGVirtualDisplayDescriptor") new];
    [d setDispatchQueue:dispatch_get_main_queue()];
    d.name = @"Retina test";
    d.maxPixelsWide = w * 2;
    d.maxPixelsHigh = h * 2;
    d.sizeInMillimeters = CGSizeMake(w * 0.12, h * 0.12);
    d.productID = 0x1234;
    d.vendorID = 0x3456;
    d.serialNum = 1;
    CGVirtualDisplay *display =
        [[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:d];
    CGVirtualDisplaySettings *s = [NSClassFromString(@"CGVirtualDisplaySettings") new];
    s.hiDPI = 1;
    Class modeClass = NSClassFromString(@"CGVirtualDisplayMode");
    s.modes = @[
      [[modeClass alloc] initWithWidth:w * 2 height:h * 2 refreshRate:60],
      [[modeClass alloc] initWithWidth:w height:h refreshRate:60],
    ];
    if (![display applySettings:s]) {
      fprintf(stderr, "Couldn't create the virtual display\n");
      return 1;
    }
    // macOS starts it out at one pixel per point, so ask for the Retina mode.
    [NSThread sleepForTimeInterval:1];
    NSDictionary *all = @{(id)kCGDisplayShowDuplicateLowResolutionModes : @YES};
    NSArray *modes = CFBridgingRelease(
        CGDisplayCopyAllDisplayModes(display.displayID, (__bridge CFDictionaryRef)all));
    BOOL found = NO;
    for (id m in modes) {
      CGDisplayModeRef mode = (__bridge CGDisplayModeRef)m;
      if (CGDisplayModeGetWidth(mode) == w && CGDisplayModeGetPixelWidth(mode) == w * 2) {
        found = CGDisplaySetDisplayMode(display.displayID, mode, NULL) == kCGErrorSuccess;
        break;
      }
    }
    if (!found) {
      fprintf(stderr, "No Retina mode among %lu\n", (unsigned long)modes.count);
      return 1;
    }
    printf("display %u\n", display.displayID);
    fflush(stdout);
    [[NSRunLoop mainRunLoop] run];
  }
}
