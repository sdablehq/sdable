#import <AppKit/AppKit.h>

// Track native buttons and the brand as one region. The webview draws the
// highlight so AppKit's appearance never paints over the project header.
typedef void (*SdableControlsChanged)(int);
@interface SdableBrandControls : NSView
@property(nonatomic) SdableControlsChanged notify;
@property(nonatomic) BOOL revealed;
@property(nonatomic) BOOL suspended;
@end

@implementation SdableBrandControls

- (NSView *)hitTest:(NSPoint)point {
    return nil;
}

- (BOOL)acceptsFirstResponder {
    return NO;
}

- (void)showControls:(BOOL)show {
    NSWindow *window = self.window;
    for (NSNumber *kind in @[@(NSWindowCloseButton), @(NSWindowMiniaturizeButton), @(NSWindowZoomButton)]) {
        NSButton *button = [window standardWindowButton:kind.unsignedIntegerValue];
        if (button.hidden == show) button.hidden = !show;
    }
    BOOL revealed = show && !self.suspended;
    if (_revealed != revealed) {
        _revealed = revealed;
        self.notify(revealed);
    }
}

- (void)refresh {
    if (!self.window || self.suspended) return;
    NSPoint point = [self convertPoint:self.window.mouseLocationOutsideOfEventStream fromView:nil];
    [self showControls:NSMouseInRect(point, self.bounds, self.isFlipped)];
}

- (void)mouseEntered:(NSEvent *)event {
    if (!self.suspended) [self showControls:YES];
}

- (void)mouseExited:(NSEvent *)event {
    if (!self.suspended) [self showControls:NO];
}

- (void)suspend:(NSNotification *)note {
    self.suspended = YES;
    [self showControls:YES];
}

- (void)resume:(NSNotification *)note {
    self.suspended = NO;
    [self refresh];
}

- (void)windowChanged:(NSNotification *)note {
    [self refresh];
}

- (void)trackWindow {
    NSWindow *window = self.window;
    self.suspended = (window.styleMask & NSWindowStyleMaskFullScreen) != 0;
    NSTrackingAreaOptions options = NSTrackingActiveAlways | NSTrackingInVisibleRect | NSTrackingMouseEnteredAndExited;
    [self addTrackingArea:[[NSTrackingArea alloc] initWithRect:NSZeroRect options:options owner:self userInfo:nil]];
    NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
    [center addObserver:self selector:@selector(suspend:) name:NSWindowWillEnterFullScreenNotification object:window];
    [center addObserver:self selector:@selector(resume:) name:NSWindowDidExitFullScreenNotification object:window];
    for (NSNotificationName name in @[NSWindowDidResizeNotification, NSWindowDidDeminiaturizeNotification,
                                      NSWindowDidBecomeKeyNotification]) {
        [center addObserver:self selector:@selector(windowChanged:) name:name object:window];
    }
}

@end

void sdable_window_controls(void *native, double width, double height, SdableControlsChanged notify) {
    NSWindow *window = (__bridge NSWindow *)native;
    NSView *content = window.contentView;
    if (!content) return;
    SdableBrandControls *strip = nil;
    for (NSView *view in content.subviews) {
        if ([view isKindOfClass:SdableBrandControls.class]) {
            strip = (SdableBrandControls *)view;
            break;
        }
    }
    if (width == 0 || height == 0) {
        if (strip) {
            [NSNotificationCenter.defaultCenter removeObserver:strip];
            [strip suspend:nil];
            [strip removeFromSuperview];
        }
        return;
    }

    // Even with the narrow rail, the tracking area must cover the green button.
    NSRect frame = NSMakeRect(0, content.isFlipped ? 0 : NSHeight(content.bounds) - height,
                              MAX(width, 80), height);
    if (strip) {
        strip.frame = frame;
    } else {
        strip = [[SdableBrandControls alloc] initWithFrame:frame];
        strip.notify = notify;
        strip.autoresizingMask = NSViewMaxXMargin | (content.isFlipped ? NSViewMaxYMargin : NSViewMinYMargin);
        [content addSubview:strip positioned:NSWindowAbove relativeTo:nil];
        [strip trackWindow];
    }
    [strip refresh];
}
