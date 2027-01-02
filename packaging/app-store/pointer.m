#import <Cocoa/Cocoa.h>

static void post(CGEventType type, CGPoint point) {
    CGEventRef event = CGEventCreateMouseEvent(NULL, type, point, kCGMouseButtonLeft);
    CGEventPost(kCGHIDEventTap, event);
    CFRelease(event);
    usleep(80000);
}

int main(int count, char **arguments) {
    if (count < 3) return 2;
    CGPoint point = CGPointMake(atof(arguments[1]), atof(arguments[2]));
    post(kCGEventMouseMoved, point);
    if (count > 3) {
        post(kCGEventLeftMouseDown, point);
        post(kCGEventLeftMouseUp, point);
    }
    return 0;
}
