use super::*;
use dispatch2::{
    _dispatch_source_type_memorypressure, DispatchObject, DispatchQueue, DispatchRetained,
    DispatchSource,
};
/// Receive warning and critical events on AppKit's main queue and sleep quiet background
/// tabs. Their history, scroll position and form text are kept for when they wake.
pub fn observe(label: Retained<NSTextField>) -> DispatchRetained<DispatchSource> {
    let handler = RcBlock::new(move || {
        label.setStringValue(&ns("Memory is tight. Quiet background tabs were put to sleep."));
        // Tabs idle for five minutes go first. Busy ones are left alone.
        with_app(|app| app.sleep_older_than(300));
    });
    unsafe {
        let source = DispatchSource::new(
            std::ptr::addr_of!(_dispatch_source_type_memorypressure).cast_mut(),
            0,
            2 | 4,
            Some(DispatchQueue::main()),
        );
        source.set_event_handler_with_block(RcBlock::as_ptr(&handler));
        source.activate();
        source
    }
}
