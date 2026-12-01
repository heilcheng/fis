#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>
int main(int argc, const char **argv) {
    @autoreleasepool {
        if (argc != 3) return 2;
        [NSApplication sharedApplication];
        NSURL *folder = [NSURL fileURLWithPath:@(argv[1]) isDirectory:YES];
        NSURL *page = [NSURL URLWithString:@(argv[2])];
        if (![page.host isEqual:@"127.0.0.1"]) return 2;
        __block WKWebView *view;
        __block NSError *failure;
        [WKWebExtension extensionWithResourceBaseURL:folder completionHandler:^(WKWebExtension *ext, NSError *error) {
            if (!ext) { failure = error; return; }
            WKWebExtensionContext *context = [WKWebExtensionContext contextForExtension:ext];
            for (WKWebExtensionMatchPattern *pattern in ext.allRequestedMatchPatterns)
                [context setPermissionStatus:WKWebExtensionContextPermissionStatusGrantedExplicitly forMatchPattern:pattern];
            WKWebsiteDataStore *profile = [WKWebsiteDataStore dataStoreForIdentifier:NSUUID.UUID];
            WKWebExtensionControllerConfiguration *settings = WKWebExtensionControllerConfiguration.nonPersistentConfiguration;
            settings.defaultWebsiteDataStore = profile;
            WKWebExtensionController *controller = [[WKWebExtensionController alloc] initWithConfiguration:settings];
            if (![controller loadExtensionContext:context error:&failure]) return;
            WKWebViewConfiguration *config = [WKWebViewConfiguration new];
            config.websiteDataStore = profile;
            config.webExtensionController = controller;
            view = [[WKWebView alloc] initWithFrame:NSMakeRect(0,0,800,600) configuration:config];
            [view loadRequest:[NSURLRequest requestWithURL:page]];
        }];
        NSDate *until = [NSDate dateWithTimeIntervalSinceNow:20];
        while (!failure && until.timeIntervalSinceNow > 0 && ![view.title isEqual:@"extension-executed"]) {
            [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.02]];
        }
        if (failure || ![view.title isEqual:@"extension-executed"]) {
            NSLog(@"Extension probe failed: %@, title %@", failure, view.title); return 1;
        }
        puts("MV3 content script executed on permitted loopback origin");
        return 0;
    }
}
