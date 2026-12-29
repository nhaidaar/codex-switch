#import <AppKit/AppKit.h>

// A button inside a menu item can send its action without ending AppKit menu tracking.
@interface TrayActionButton : NSButton
@end

@implementation TrayActionButton
- (instancetype)initWithItem:(NSMenuItem *)item {
    self = [super initWithFrame:NSMakeRect(0, 0, 185, 23)];
    if (self) {
        self.title = item.title;
        self.autoresizingMask = NSViewWidthSizable;
        self.target = self;
        self.action = @selector(activate:);
        [self addTrackingArea:[[NSTrackingArea alloc] initWithRect:NSZeroRect
            options:NSTrackingMouseEnteredAndExited | NSTrackingActiveAlways |
                    NSTrackingEnabledDuringMouseDrag | NSTrackingInVisibleRect
            owner:self userInfo:nil]];
    }
    return self;
}

- (void)activate:(id)sender {
    NSMenuItem *item = self.enclosingMenuItem;
    if (item.enabled && item.target && item.action)
        [NSApp sendAction:item.action to:item.target from:item];
}

- (void)mouseEntered:(NSEvent *)event { [self highlight:YES]; }
- (void)mouseExited:(NSEvent *)event { [self highlight:NO]; }

- (void)drawRect:(NSRect)rect {
    BOOL selected = self.enabled && (self.highlighted || self.enclosingMenuItem.highlighted);
    if (selected) {
        [NSColor.selectedContentBackgroundColor setFill];
        [[NSBezierPath bezierPathWithRoundedRect:NSInsetRect(self.bounds, 5, 0)
                                         xRadius:5 yRadius:5] fill];
    }
    NSDictionary *style = @{
        NSFontAttributeName: [NSFont menuFontOfSize:0],
        NSForegroundColorAttributeName: !self.enabled ? NSColor.disabledControlTextColor :
            (selected ? NSColor.selectedMenuItemTextColor : NSColor.labelColor)
    };
    CGFloat height = [self.title sizeWithAttributes:style].height;
    [self.title drawAtPoint:NSMakePoint(30, (self.bounds.size.height - height) / 2)
             withAttributes:style];
}
@end

void installMenuButtons(void) {
    // Rune both inserts new rows and retitles existing rows as results arrive.
    NSArray *titles = @[@"Refresh Usage", @"Refreshing usage…",
                        @"Check for Updates…", @"Checking for Updates…"];
    for (NSString *name in @[NSMenuDidAddItemNotification, NSMenuDidChangeItemNotification]) {
        [NSNotificationCenter.defaultCenter addObserverForName:name object:nil queue:nil
            usingBlock:^(NSNotification *notification) {
                NSMenu *menu = notification.object;
                NSInteger index = [notification.userInfo[@"NSMenuItemIndex"] integerValue];
                if (index < 0 || index >= menu.numberOfItems) return;
                NSMenuItem *item = [menu itemAtIndex:index];
                BOOL button = [item.view isKindOfClass:TrayActionButton.class];
                if (!button && ![titles containsObject:item.title]) return;
                NSInteger login = [menu indexOfItemWithTitle:@"Add Account…"];
                if (login >= 0 && index > login && [titles containsObject:item.title]) {
                    if (!button) item.view = [[TrayActionButton alloc] initWithItem:item];
                    TrayActionButton *control = (TrayActionButton *)item.view;
                    control.title = item.title;
                    control.enabled = item.enabled;
                } else if (button) {
                    item.view = nil;
                }
            }];
    }
}
