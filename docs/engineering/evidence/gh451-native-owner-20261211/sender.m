// External observer/sender for the private disposable fixture only.
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#include <stdio.h>
int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc != 4) return 2;
        NSString *mode = @(argv[1]);
        pid_t pid = (pid_t)strtol(argv[2], NULL, 10);
        NSRunningApplication *target = [NSRunningApplication runningApplicationWithProcessIdentifier:pid];
        NSURL *expected = [NSURL fileURLWithPath:@(argv[3])];
        if (!target || pid <= 1 || ![target.bundleIdentifier isEqualToString:@"com.gyldlab.keld.gh451-repro-hsthx9"] ||
            ![target.bundleURL.URLByResolvingSymlinksInPath.path isEqualToString:expected.URLByResolvingSymlinksInPath.path]) {
            fputs("fixture identity mismatch\n", stderr); return 3;
        }
        if ([mode isEqualToString:@"census"]) {
            CFArrayRef raw = CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly, kCGNullWindowID);
            NSArray *rows = CFBridgingRelease(raw);
            NSMutableArray *ids = [NSMutableArray array];
            for (NSDictionary *row in rows) {
                if ([row[(id)kCGWindowOwnerPID] intValue] == pid &&
                    [row[(id)kCGWindowLayer] intValue] == 0) [ids addObject:row[(id)kCGWindowNumber]];
            }
            NSData *json = [NSJSONSerialization dataWithJSONObject:ids options:0 error:NULL];
            puts([[[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding] UTF8String]);
            return 0;
        }
        if (![mode isEqualToString:@"quit"]) return 2;
        NSAppleEventDescriptor *address = [NSAppleEventDescriptor descriptorWithProcessIdentifier:pid];
        NSAppleEventDescriptor *event = [NSAppleEventDescriptor appleEventWithEventClass:kCoreEventClass eventID:kAEQuitApplication targetDescriptor:address returnID:kAutoGenerateReturnID transactionID:kAnyTransactionID];
        NSError *error = nil;
        NSAppleEventDescriptor *reply = [event sendEventWithOptions:NSAppleEventSendWaitForReply | NSAppleEventSendNeverInteract timeout:12 error:&error];
        if (!reply) {
            printf("transport_error %ld\n", (long)error.code);
            return 4;
        }
        NSAppleEventDescriptor *result = [reply paramDescriptorForKeyword:keyErrorNumber];
        printf("native_reply %d\n", result ? result.int32Value : 0);
        return 0;
    }
}
