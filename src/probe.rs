// The experiment only navigates to fixed paths on a loopback HTTP fixture.
use super::*;
pub fn run(
    m: MainThreadMarker,
    rule: &WKContentRuleList,
    args: &[String],
) -> Result<(), Box<dyn std::error::Error>> {
    let [stage, port, first, second] = args else {
        return Err("expected stage, port and two test UUIDs".into());
    };
    let port: u16 = port.parse()?;
    if first == second
        || [first, second]
            .iter()
            .any(|s| NSUUID::initWithUUIDString(NSUUID::alloc(), &ns(s)).is_none())
    {
        return Err("expected distinct fixture profiles".into());
    }
    let cases = match stage.as_str() {
        "write" | "immediate" | "quick-quit" => vec![
            (first, "/login", "signed-in"),
            (first, "/account", "signed-in"),
            (second, "/account", "guest"),
        ],
        "oauth" => vec![(first, "/oauth", "oauth-returned")],
        "capabilities" => vec![(first, "/rtc", "rtc-echo")],
        "read" => vec![
            (first, "/account", "signed-in"),
            (second, "/account", "guest"),
        ],
        _ => return Err("unknown stage".into()),
    };
    for (profile, path, expected) in cases {
        let started = Instant::now();
        let result = objc2::rc::autoreleasepool(|_| -> Result<(), String> {
            let v = webview(m, profile, rule, rect(0., 0., 800., 600.));
            let _visible_window = if stage == "capabilities" {
                let window = unsafe {
                    NSWindow::initWithContentRect_styleMask_backing_defer(
                        NSWindow::alloc(m),
                        rect(0., 0., 800., 600.),
                        NSWindowStyleMask::Titled,
                        NSBackingStoreType::Buffered,
                        false,
                    )
                };
                unsafe {
                    window.setReleasedWhenClosed(false);
                }
                window.setContentView(Some(&v));
                window.makeKeyAndOrderFront(None);
                Some(window)
            } else {
                None
            };
            let u = address(&format!("http://127.0.0.1:{port}{path}")).unwrap();
            unsafe {
                v.loadRequest(&NSURLRequest::requestWithURL(&u));
            }
            let until = Instant::now() + Duration::from_secs(25);
            while Instant::now() < until {
                pump();
                if unsafe { !v.isLoading() && v.title().is_some_and(|t| t.to_string() == expected) }
                {
                    return Ok(());
                }
            }
            Err(format!("Expected {expected}, observed {:?}", unsafe {
                v.title()
            }))
        });
        result?;
        println!(
            "{stage},{path},{expected},{}",
            started.elapsed().as_millis()
        );
    }
    if stage == "write" {
        // Exercise a settled session separately from the immediate-exit case.
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            pump();
        }
    }
    Ok(())
}
