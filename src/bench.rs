use super::*;
use std::io::{Write, stdout};
fn settle(seconds: u64) {
    let until = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < until {
        pump();
    }
}
pub fn seed(port: u16) -> rusqlite::Result<Connection> {
    let path = std::path::PathBuf::from(NSTemporaryDirectory().to_string()).join(format!(
        "fis-{}.sqlite",
        NSUUID::UUID().UUIDString()
    ));
    let db = Connection::open(&path)?;
    store::initialize(&db)?;
    let profile = NSUUID::UUID().UUIDString().to_string();
    for _ in 1..100 {
        store::add(&db, &profile)?;
    }
    db.execute(
        "UPDATE tabs SET profile=?,url=? || id",
        params![profile, format!("http://127.0.0.1:{port}/bench?tab=")],
    )?;
    drop(db);
    Connection::open(path)
}
pub fn measure(controller: &Controller, start: Instant, soak_seconds: u64) -> Result<(), String> {
    let ui = controller.ui();
    if ui.views.borrow().len() != 1 || ui.ids.borrow().len() != 100 || !ui.window.isVisible() {
        return Err("Lazy window restore invariant failed".into());
    }
    println!("app_pid,{}", std::process::id());
    println!("window_ready_ms,{}", start.elapsed().as_millis());
    println!("restored_rows,100\nlive_after_restore,1");
    let content = ui.views.borrow()[&ui.active.get()].clone();
    if !ui.window.makeFirstResponder(Some(&ui.entry))
        || !ui.window.makeFirstResponder(Some(&content))
    {
        return Err("Could not transfer keyboard focus from address field to page".into());
    }
    let overlay = unsafe {
        NSButton::buttonWithTitle_target_action(&ns("Overlay probe"), None, None, controller.mtm())
    };
    overlay.setFrame(rect(240., 60., 180., 30.));
    ui.root.addSubview(&overlay);
    let hit = ui.root.hitTest(
        ui.root
            .convertPoint_toView(NSPoint::new(290., 75.), unsafe { ui.root.superview() }.as_deref()),
    );
    if !hit.is_some_and(|v| v.isDescendantOf(&overlay) || std::ptr::eq(&*v, &*overlay as &NSView)) {
        return Err("Native overlay did not receive hit test above WebKit".into());
    }
    overlay.removeFromSuperview();
    println!("native_overlay_and_focus,pass");
    objc2::rc::autoreleasepool(|_| -> Result<(), String> {
        for id in 1..=10 {
            controller.show(id);
            let v = ui.views.borrow()[&id].clone();
            let until = Instant::now() + Duration::from_secs(20);
            while !unsafe {
                v.title().is_some_and(|s| s.to_string() == "fixture-ready") && !v.isLoading()
            } {
                if Instant::now() > until {
                    return Err(format!("Fixture failed to load in tab {id}"));
                }
                pump();
            }
        }
        for id in (1..=10).cycle().take(40) {
            let t = Instant::now();
            controller.show(id);
            println!("warm_selection_us,{}", t.elapsed().as_micros());
        }
        Ok(())
    })?;
    settle(3);
    println!("sample,ten_live");
    stdout().flush().unwrap();
    settle(15);
    objc2::rc::autoreleasepool(|_| controller.unload_background());
    if ui.views.borrow().len() != 1 {
        return Err("Expected one live view".into());
    }
    settle(5);
    println!("sample,one_live");
    stdout().flush().unwrap();
    settle(15);
    let soak = Instant::now();
    while soak.elapsed().as_secs() < soak_seconds {
        objc2::rc::autoreleasepool(|_| {
            for id in 1..=10 {
                controller.show(id);
                settle(1);
            }
            controller.unload_background();
        });
        settle(5);
        println!("sample,cycle_{}", soak.elapsed().as_secs());
        stdout().flush().unwrap();
        settle(10);
    }
    println!("complete,1");
    Ok(())
}
