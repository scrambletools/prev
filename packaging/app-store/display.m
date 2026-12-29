// A screen of 1440x900 points, two pixels each, as a MacBook's, that
// exists while this runs and becomes the main one, with the picture given
// as its background. For taking screenshots
// on a Mac without such a screen, as GitHub's are; no part of prev.
// CoreGraphics does not document the classes.
#import <Cocoa/Cocoa.h>

@interface CGVirtualDisplayDescriptor : NSObject
@property(strong) dispatch_queue_t queue;
@property(strong) NSString *name;
@property unsigned int maxPixelsWide, maxPixelsHigh, productID, vendorID, serialNum;
@property CGSize sizeInMillimeters;
@end
@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(unsigned int)width height:(unsigned int)height refreshRate:(double)rate;
@end
@interface CGVirtualDisplaySettings : NSObject
@property unsigned int hiDPI;
@property(strong) NSArray<CGVirtualDisplayMode *> *modes;
@end
@interface CGVirtualDisplay : NSObject
@property(readonly) CGDirectDisplayID displayID;
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)descriptor;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)settings;
@end

int main(int count, char **arguments) {
    @autoreleasepool {
        CGDirectDisplayID old = CGMainDisplayID();
        CGVirtualDisplayDescriptor *descriptor = [CGVirtualDisplayDescriptor new];
        descriptor.queue = dispatch_get_main_queue();
        descriptor.name = @"Screenshots";
        descriptor.maxPixelsWide = 2880;
        descriptor.maxPixelsHigh = 1800;
        descriptor.sizeInMillimeters = CGSizeMake(302, 189);
        descriptor.productID = 1;
        descriptor.vendorID = 1;
        descriptor.serialNum = 1;
        CGVirtualDisplay *display = [[CGVirtualDisplay alloc] initWithDescriptor:descriptor];
        CGVirtualDisplaySettings *settings = [CGVirtualDisplaySettings new];
        settings.hiDPI = 1;
        settings.modes = @[ [[CGVirtualDisplayMode alloc] initWithWidth:1440 height:900 refreshRate:60] ];
        if (![display applySettings:settings]) {
            fprintf(stderr, "no virtual display\n");
            return 1;
        }
        sleep(2);
        CGDisplayConfigRef change;
        CGBeginDisplayConfiguration(&change);
        CGConfigureDisplayOrigin(change, display.displayID, 0, 0);
        CGConfigureDisplayOrigin(change, old, 1440, 0);
        CGError error = CGCompleteDisplayConfiguration(change, kCGConfigureForSession);
        CGDisplayModeRef mode = CGDisplayCopyDisplayMode(display.displayID);
        printf("display %u: %zux%zu points, %zux%zu pixels, error %d\n", display.displayID,
               CGDisplayModeGetWidth(mode), CGDisplayModeGetHeight(mode),
               CGDisplayModeGetPixelWidth(mode), CGDisplayModeGetPixelHeight(mode), error);
        fflush(stdout);
        if (count > 1) {
            NSURL *picture = [NSURL fileURLWithFileSystemRepresentation:arguments[1] isDirectory:NO relativeToURL:nil];
            for (NSScreen *screen in NSScreen.screens) {
                NSError *problem = nil;
                if (![NSWorkspace.sharedWorkspace setDesktopImageURL:picture forScreen:screen options:@{} error:&problem])
                    fprintf(stderr, "no background: %s\n", problem.localizedDescription.UTF8String);
            }
        }
        dispatch_main();
    }
}
