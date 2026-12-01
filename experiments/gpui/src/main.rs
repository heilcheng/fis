use gpui::{
    App, Application, Bounds, Context, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size,
};
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView};
use objc2_foundation::NSString;
use objc2_web_kit::{WKWebView, WKWebViewConfiguration};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

struct Shell {
    _web: Retained<WKWebView>,
}
impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(0x20343c))
            .text_color(rgb(0xdce7e8))
            .child("GPUI sidebar")
    }
}
fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(840.), px(540.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                let RawWindowHandle::AppKit(handle) =
                    HasWindowHandle::window_handle(window).unwrap().as_raw()
                else {
                    unreachable!()
                };
                let m = MainThreadMarker::new().unwrap();
                // The handle is borrowed for this callback. The parent retains its subview.
                let web = unsafe {
                    let parent = handle.ns_view.cast::<NSView>().as_ref();
                    let mut frame = parent.bounds();
                    frame.origin.x = 200.;
                    frame.size.width -= 200.;
                    let config = WKWebViewConfiguration::new(m);
                    let web =
                        WKWebView::initWithFrame_configuration(WKWebView::alloc(m), frame, &config);
                    web.setAutoresizingMask(
                        NSAutoresizingMaskOptions::ViewWidthSizable
                            | NSAutoresizingMaskOptions::ViewHeightSizable,
                    );
                    web.loadHTMLString_baseURL(
                        &NSString::from_str(
                            "<title>Composition fixture</title><label>Focus test <input></label>",
                        ),
                        None,
                    );
                    parent.addSubview(&web);
                    if std::env::args().any(|a| a == "--smoke") {
                        let probe = web.clone();
                        cx.foreground_executor()
                            .spawn(async move {
                                gpui::Timer::after(std::time::Duration::from_secs(3)).await;
                                let passed = probe.window().is_some()
                                    && probe
                                        .title()
                                        .is_some_and(|t| t.to_string() == "Composition fixture");
                                println!("composed_webview_loaded={passed}");
                                std::process::exit(if passed { 0 } else { 1 });
                            })
                            .detach();
                    }
                    web
                };
                cx.new(|_| Shell { _web: web })
            },
        )
        .unwrap();
        cx.activate(true);
    });
}
