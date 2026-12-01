// Loads a list of real sites with the same page setup a tab gets and reports what
// each one did: whether it finished, how much it rendered, and which script errors
// it raised. Run it once with masking and once with FIS_NO_MASK=1 and compare.
// usage: fis --scan <file with one address per line> <mode 0|1|2>
use super::*;

const WATCH: &str = "window.__fisErrors=[];addEventListener('error',e=>{if(e.message)__fisErrors.push(String(e.message).slice(0,140)+' @'+String(e.filename||'').slice(0,60))},true);addEventListener('unhandledrejection',e=>{__fisErrors.push('rejection: '+String(e.reason&&e.reason.message||e.reason).slice(0,140))});";
const REPORT: &str = "JSON.stringify({text:document.body?document.body.innerText.length:0,nodes:document.querySelectorAll('*').length,images:[...document.images].filter(i=>i.complete&&i.naturalWidth>0).length,errors:(window.__fisErrors||[]).slice(0,12)})";

pub fn run(m: MainThreadMarker, rule: &WKContentRuleList, args: &[String]) -> Result<(), String> {
    let [file, mode] = args else {
        return Err("expected a file of addresses and a mode".into());
    };
    let mode: usize = mode.parse().map_err(|_| "mode is 0, 1 or 2")?;
    settings::force(mode);
    // Without this the system naps a background app and every wait runs many times slower.
    let _awake = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
        NSActivityOptions::UserInitiated | NSActivityOptions::LatencyCritical,
        &ns("Scanning sites"),
    );
    let sites = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(m),
            rect(0., 0., 1200., 800.),
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setFrameOrigin(NSPoint::new(40., 40.));
    window.orderFrontRegardless();
    println!("address\tlanded\tseconds\ttitle\ttext\tnodes\timages\terrors");
    for site in sites.lines().map(str::trim).filter(|s| !s.is_empty() && !s.starts_with('#')) {
        let started = Instant::now();
        // A fresh private page each time, so one site's state cannot affect the next.
        let v = webview(m, store::PRIVATE, rule, rect(0., 0., 1200., 800.));
        unsafe {
            let watch = WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                WKUserScript::alloc(m),
                &ns(WATCH),
                WKUserScriptInjectionTime::AtDocumentStart,
                true,
            );
            v.configuration().userContentController().addUserScript(&watch);
        }
        window.setContentView(Some(&v));
        let Some(url) = address(site) else { continue };
        unsafe { v.loadRequest(&NSURLRequest::requestWithURL(&url)) };
        let until = Instant::now() + Duration::from_secs(30);
        let mut finished = false;
        while Instant::now() < until {
            pump();
            if started.elapsed() > Duration::from_secs(2) && unsafe { !v.isLoading() } {
                finished = true;
                break;
            }
        }
        // Let late scripts run before reading the page.
        let settle = Instant::now() + Duration::from_secs(4);
        while Instant::now() < settle {
            pump();
        }
        let seconds = started.elapsed().as_secs_f64() - 4.0;
        let answer: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let slot = answer.clone();
        let read = RcBlock::new(move |value: *mut AnyObject, _: *mut NSError| {
            let text = unsafe { value.as_ref() }
                .and_then(|v| v.downcast_ref::<NSString>())
                .map(|s| s.to_string())
                .unwrap_or_else(|| "{}".into());
            *slot.borrow_mut() = Some(text);
        });
        unsafe { v.evaluateJavaScript_completionHandler(&ns(REPORT), Some(&read)) };
        let wait = Instant::now() + Duration::from_secs(5);
        while answer.borrow().is_none() && Instant::now() < wait {
            pump();
        }
        let report: serde_json::Value =
            serde_json::from_str(answer.borrow().as_deref().unwrap_or("{}")).unwrap_or_default();
        let landed = unsafe { v.URL() }.and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
        let title = unsafe { v.title() }.map(|t| t.to_string()).unwrap_or_default();
        println!(
            "{site}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            landed.chars().take(80).collect::<String>(),
            if finished { format!("{seconds:.1}") } else { "timeout".into() },
            title.replace(['\t', '\n'], " ").chars().take(400).collect::<String>(),
            report["text"].as_i64().unwrap_or(-1),
            report["nodes"].as_i64().unwrap_or(-1),
            report["images"].as_i64().unwrap_or(-1),
            report["errors"],
        );
        unsafe { v.stopLoading() };
    }
    Ok(())
}
