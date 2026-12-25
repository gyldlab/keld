// AppKit test-only adapter in this disposable process. No production changes.
#import <AppKit/AppKit.h>
#import <objc/runtime.h>
#include <stdbool.h>
#include <stdio.h>

extern bool fixture_release(void);
static __weak NSWindow *window_ref;
static BOOL first_veto;
static unsigned count;
static BOOL pending;
static NSInteger original_window;
static id original_delegate;

static void note(const char *value) { puts(value); fflush(stdout); }

static NSApplicationTerminateReply should_terminate(id self, SEL _cmd, NSApplication *app) {
    if (self != original_delegate || pending || ![NSThread isMainThread]) return NSTerminateCancel;
    pending = YES;
    ++count;
    note("native_request");
    NSTimer *timer = [NSTimer timerWithTimeInterval:0.1 repeats:NO block:^(NSTimer *unused) {
        if (![[NSRunLoop currentRunLoop].currentMode isEqualToString:NSModalPanelRunLoopMode]) {
            note("wrong_mode");
            pending = NO;
            [app replyToApplicationShouldTerminate:NO];
            return;
        }
        note("modal_service");
        if (first_veto && count == 1) {
            NSWindow *w = window_ref;
            if (!w || w.windowNumber != original_window || !w.isVisible) {
                note("veto_window_missing");
            } else {
                printf("veto_window %ld\n", (long)w.windowNumber); fflush(stdout);
            }
            pending = NO;
            note("reply_no");
            [app replyToApplicationShouldTerminate:NO];
            note("veto_reply_returned");
            return;
        }
        if (!fixture_release()) {
            note("cleanup_failed");
            pending = NO;
            [app replyToApplicationShouldTerminate:NO];
            return;
        }
        pending = NO;
        note("reply_yes");
        [app replyToApplicationShouldTerminate:YES];
        note("affirmative_reply_returned");
    }];
    [[NSRunLoop mainRunLoop] addTimer:timer forMode:NSModalPanelRunLoopMode];
    return NSTerminateLater;
}

bool fixture_install(void *window, bool veto_first) {
    if (![NSThread isMainThread] || !window || !NSApp.delegate) return false;
    original_delegate = NSApp.delegate;
    SEL sel = @selector(applicationShouldTerminate:);
    if ([original_delegate respondsToSelector:sel]) return false;
    window_ref = (__bridge NSWindow *)window;
    first_veto = veto_first;
    // Add only the absent callback to this disposable test process's existing class.
    // Existing delegate, methods, and event loop remain unchanged.
    return class_addMethod(object_getClass(original_delegate), sel, (IMP)should_terminate, "Q@:@");
}

void fixture_ready(void) {
    NSWindow *w = window_ref;
    if (!w || NSApp.delegate != original_delegate) { note("bad_ready"); return; }
    original_window = w.windowNumber;
    printf("ready_window %ld\n", (long)original_window); fflush(stdout);
}
