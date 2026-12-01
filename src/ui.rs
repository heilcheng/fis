//! Small AppKit building blocks for the native shell: colours, labels, icons and a hoverable row.
use super::*;
use objc2::runtime::Sel;

pub const MIST: u32 = 0x6aa3ae;
pub const AMBER: u32 = 0xd5b978;
pub const FROST: u32 = 0xdce7e8;
pub const WHITE: u32 = 0xffffff;
/// The accent for whatever is chosen or on, as in Apple's own controls.
pub const BLUE: u32 = 0x0a84ff;

pub const REGULAR: f64 = 0.0;
pub const MEDIUM: f64 = 0.23;
pub const SEMIBOLD: f64 = 0.3;

thread_local! {
    static LIGHT: Cell<bool> = const { Cell::new(false) };
}
/// Choose the light or dark look. Colours are fixed when the window is built, so this
/// is called once at launch.
pub fn set_light(on: bool) {
    LIGHT.set(on);
}
pub fn light() -> bool {
    LIGHT.get()
}
/// The system appearance that matches, for menus, sheets and the blur behind the window.
pub fn appearance() -> Option<Retained<NSAppearance>> {
    NSAppearance::appearanceNamed(unsafe { if light() { NSAppearanceNameAqua } else { NSAppearanceNameDarkAqua } })
}
/// The dark palette is the one written throughout the code. The light look swaps each
/// colour for its counterpart here: pale text becomes ink, white veils become dark ones,
/// and the deep panel colours become near white.
fn counterpart(hex: u32, alpha: f64) -> (u32, f64) {
    match hex {
        FROST => (0x1b2a32, alpha),
        WHITE => (0x0b2530, alpha * 0.85),
        MIST => (0x2c7482, alpha),
        AMBER => (0x8f6a14, alpha),
        BLUE => (0x007aff, alpha),
        0x13262e | 0x101820 => (0xf4f7f8, alpha),
        0x0e2430 => (0xe6ecee, alpha * 0.8),
        0x0f1216 => (0xf2f4f6, alpha * 0.7),
        0x0a141b | 0x1e343b => (0xffffff, alpha),
        other => (other, alpha),
    }
}
pub fn rgb(hex: u32, alpha: f64) -> Retained<NSColor> {
    let (hex, alpha) = if light() { counterpart(hex, alpha) } else { (hex, alpha) };
    let part = |shift: u32| ((hex >> shift) & 255) as f64 / 255.;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(16), part(8), part(0), alpha)
}
/// Puts a sheet of the system's Liquid Glass behind everything else in `host`, so what
/// lies under the panel shows through bent and blurred. Before macOS 26 the class does
/// not exist and the panel keeps a plain fill.
pub fn glass(m: MainThreadMarker, host: &NSView, radius: f64, plain: &NSColor) {
    if objc2::runtime::AnyClass::get(c"NSGlassEffectView").is_none() {
        return paint(host, plain, radius);
    }
    let sheet = unsafe { NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(m), host.bounds()) };
    sheet.setCornerRadius(radius);
    // A faint neutral wash keeps text readable over a busy page without colouring the glass.
    let tint = if light() { rgb_raw(0xffffff, 0.32) } else { rgb_raw(0x0b0d11, 0.38) };
    sheet.setTintColor(Some(&tint));
    sheet.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
    host.addSubview_positioned_relativeTo(&sheet, NSWindowOrderingMode::Below, None);
    host.setWantsLayer(true);
    if let Some(l) = host.layer() {
        l.setCornerRadius(radius);
        // A thin bright rim, which is what makes glass read as glass on a dark page.
        l.setBorderWidth(0.75);
        l.setBorderColor(Some(&rgb_raw(0xffffff, if light() { 0.55 } else { 0.16 }).CGColor()));
    }
}
/// A colour exactly as written, whatever the appearance.
fn rgb_raw(hex: u32, alpha: f64) -> Retained<NSColor> {
    let part = |shift: u32| ((hex >> shift) & 255) as f64 / 255.;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(16), part(8), part(0), alpha)
}
/// A row of choices in a capsule, the chosen one raised, like a segmented control.
/// Each segment sends `action` with its index as the tag.
pub fn segments(m: MainThreadMarker, frame: NSRect, names: &[&str], chosen: usize, target: &AnyObject, action: Sel) -> Retained<NSView> {
    let track = flip(m, frame);
    paint(&track, &rgb(WHITE, 0.07), frame.size.height / 2.);
    stroke(&track, &rgb(WHITE, 0.07), 0.75);
    let inner = frame.size.height - 6.;
    let width = (frame.size.width - 6.) / names.len() as f64;
    for (index, name) in names.iter().enumerate() {
        let on = index == chosen;
        let piece = Row::new(m, rect(3. + index as f64 * width, 3., width, inner), index as isize, inner / 2., if on { 0.1 } else { 0. }, target, action);
        if on {
            stroke(&piece, &rgb(WHITE, 0.16), 0.75);
        }
        let text = label(m, name, 12., if on { SEMIBOLD } else { REGULAR }, &rgb(FROST, if on { 1.0 } else { 0.62 }));
        text.setAlignment(NSTextAlignment::Center);
        text.setFrame(rect(0., (inner - 16.) / 2., width, 16.));
        piece.addSubview(&text);
        track.addSubview(&piece);
    }
    track
}
/// Removes a panel's rows and keeps its glass.
pub fn empty(host: &NSView) {
    for v in host.subviews().iter() {
        if v.downcast_ref::<NSGlassEffectView>().is_none() {
            v.removeFromSuperview();
        }
    }
}
pub fn paint(v: &NSView, c: &NSColor, radius: f64) {
    v.setWantsLayer(true);
    if let Some(l) = v.layer() {
        l.setBackgroundColor(Some(&c.CGColor()));
        l.setCornerRadius(radius);
    }
}
pub fn stroke(v: &NSView, c: &NSColor, width: f64) {
    v.setWantsLayer(true);
    if let Some(l) = v.layer() {
        l.setBorderColor(Some(&c.CGColor()));
        l.setBorderWidth(width);
    }
}

define_class!(
    #[unsafe(super=NSView)]
    #[thread_kind=MainThreadOnly]
    #[name="FisFlip"]
    pub struct Flip;
    impl Flip {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }
    }
);
/// A plain container with a top-left origin, so layouts read top to bottom.
pub fn flip(m: MainThreadMarker, frame: NSRect) -> Retained<NSView> {
    let v: Retained<Flip> = unsafe { msg_send![Flip::alloc(m), initWithFrame: frame] };
    Retained::into_super(v)
}

pub fn label(m: MainThreadMarker, text: &str, size: f64, weight: f64, c: &NSColor) -> Retained<NSTextField> {
    let l = NSTextField::labelWithString(&ns(text), m);
    l.setFont(Some(&NSFont::systemFontOfSize_weight(size, weight)));
    l.setTextColor(Some(c));
    l.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    l
}
pub fn input(m: MainThreadMarker, placeholder: &str, size: f64) -> Retained<NSTextField> {
    let f = NSTextField::initWithFrame(NSTextField::alloc(m), rect(0., 0., 10., 10.));
    f.setBordered(false);
    f.setBezeled(false);
    f.setDrawsBackground(false);
    f.setFocusRingType(NSFocusRingType::None);
    f.setFont(Some(&NSFont::systemFontOfSize_weight(size, REGULAR)));
    f.setTextColor(Some(&rgb(FROST, 0.95)));
    f.setPlaceholderString(Some(&ns(placeholder)));
    if let Some(c) = f.cell() {
        c.setScrollable(true);
        c.setUsesSingleLineMode(true);
    }
    f
}
pub fn symbol(name: &str, points: f64, weight: f64) -> Option<Retained<NSImage>> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns(name), None)?;
    let config = NSImageSymbolConfiguration::configurationWithPointSize_weight(points, weight);
    image.imageWithSymbolConfiguration(&config)
}
pub fn icon(m: MainThreadMarker, name: &str, points: f64, c: &NSColor) -> Retained<NSImageView> {
    let image = symbol(name, points, MEDIUM).unwrap_or_default();
    let v = NSImageView::imageViewWithImage(&image, m);
    v.setContentTintColor(Some(c));
    v
}
pub fn icon_button(
    m: MainThreadMarker,
    name: &str,
    points: f64,
    hint: &str,
    target: &AnyObject,
    action: Sel,
) -> Retained<NSButton> {
    let image = symbol(name, points, MEDIUM).unwrap_or_default();
    let b = unsafe { NSButton::buttonWithImage_target_action(&image, Some(target), Some(action), m) };
    b.setBordered(false);
    b.setImagePosition(NSCellImagePosition::ImageOnly);
    b.setContentTintColor(Some(&rgb(FROST, 0.72)));
    b.setToolTip(Some(&ns(hint)));
    b.setAccessibilityLabel(Some(&ns(hint)));
    b
}
/// The mark for a site that has no logo of its own: a symbol, never letters.
pub fn plain_mark(m: MainThreadMarker, symbol: &str, side: f64) -> Retained<NSImageView> {
    let v = icon(m, symbol, (side * 0.72).round(), &rgb(MIST, 0.95));
    v.setFrame(rect(0., 0., side, side));
    v
}
pub struct RowState {
    id: Cell<isize>,
    radius: f64,
    base: f64,
    selected: Cell<bool>,
    hover: Cell<bool>,
    action: Sel,
    target: Retained<AnyObject>,
    accessory: RefCell<Option<Retained<NSView>>>,
    /// Sent when the row is dropped after being dragged up or down.
    drop: Cell<Option<Sel>>,
    /// Where the pointer and the row were when the button went down.
    grab: Cell<(f64, f64)>,
    /// Where the pointer was across, so a sideways drag counts as a drag too.
    grab_x: Cell<f64>,
    /// A profile heading, which has its own right-click menu.
    group: Cell<bool>,
    dragged: Cell<bool>,
    /// Sent on every step of a drag, so the target can follow the pointer.
    moving: Cell<Option<Sel>>,
}
define_class!(
    #[unsafe(super=NSView)]
    #[thread_kind=MainThreadOnly]
    #[name="FisRow"]
    #[ivars=RowState]
    pub struct Row;
    impl Row {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }
        #[unsafe(method(tag))]
        fn row_tag(&self) -> isize {
            self.ivars().id.get()
        }
        #[unsafe(method(mouseDownCanMoveWindow))]
        fn movable(&self) -> bool {
            false
        }
        #[unsafe(method(acceptsFirstMouse:))]
        fn first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }
        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _: &NSEvent) {
            self.ivars().hover.set(true);
            self.restyle();
        }
        #[unsafe(method(mouseExited:))]
        fn exited(&self, _: &NSEvent) {
            self.ivars().hover.set(false);
            self.restyle();
        }
        #[unsafe(method(mouseDragged:))]
        fn drag(&self, event: &NSEvent) {
            let state = self.ivars();
            let Some(parent) = (unsafe { self.superview() }) else { return };
            if state.drop.get().is_none() {
                return;
            }
            let at = parent.convertPoint_fromView(event.locationInWindow(), None);
            let y = at.y;
            let (start, origin) = state.grab.get();
            if !state.dragged.get() && (y - start).abs() < 5. && (at.x - state.grab_x.get()).abs() < 8. {
                return;
            }
            if !state.dragged.replace(true) {
                // Lift the row above its neighbours while it moves.
                self.removeFromSuperview();
                parent.addSubview(self);
                self.setAlphaValue(0.88);
            }
            let mut frame = self.frame();
            frame.origin.y = (origin + y - start).clamp(30., parent.frame().size.height - frame.size.height);
            self.setFrame(frame);
            if let Some(action) = state.moving.get() {
                unsafe { NSApplication::sharedApplication(self.mtm()).sendAction_to_from(action, Some(&state.target), Some(self)) };
            }
        }
        // Tab rows ask their target for a right-click menu.
        #[unsafe(method_id(menuForEvent:))]
        fn menu_for(&self, _: &NSEvent) -> Option<Retained<NSMenu>> {
            let state = self.ivars();
            if state.drop.get().is_some() {
                unsafe { msg_send![&*state.target, menuForTab: state.id.get()] }
            } else if state.group.get() {
                unsafe { msg_send![&*state.target, menuForGroup: state.id.get()] }
            } else {
                None
            }
        }
        #[unsafe(method(mouseUp:))]
        fn up(&self, _: &NSEvent) {
            let state = self.ivars();
            if state.dragged.replace(false) {
                self.setAlphaValue(1.0);
                if let Some(action) = state.drop.get() {
                    unsafe {
                        NSApplication::sharedApplication(self.mtm()).sendAction_to_from(action, Some(&state.target), Some(self));
                    }
                }
            }
        }
        #[unsafe(method(mouseDown:))]
        fn down(&self, event: &NSEvent) {
            let state = self.ivars();
            if let Some(parent) = unsafe { self.superview() } {
                let at = parent.convertPoint_fromView(event.locationInWindow(), None);
                state.grab.set((at.y, self.frame().origin.y));
                state.grab_x.set(at.x);
            }
            state.dragged.set(false);
            unsafe {
                NSApplication::sharedApplication(self.mtm()).sendAction_to_from(
                    state.action,
                    Some(&state.target),
                    Some(self),
                );
            }
        }
    }
);
impl Row {
    pub fn new(
        m: MainThreadMarker,
        frame: NSRect,
        id: isize,
        radius: f64,
        base: f64,
        target: &AnyObject,
        action: Sel,
    ) -> Retained<Row> {
        let this = Row::alloc(m).set_ivars(RowState {
            id: Cell::new(id),
            radius,
            base,
            selected: Cell::new(false),
            hover: Cell::new(false),
            action,
            target: unsafe { Retained::retain(target as *const AnyObject as *mut AnyObject) }.unwrap(),
            accessory: RefCell::new(None),
            drop: Cell::new(None),
            grab: Cell::new((0., 0.)),
            grab_x: Cell::new(0.),
            group: Cell::new(false),
            dragged: Cell::new(false),
            moving: Cell::new(None),
        });
        let row: Retained<Row> = unsafe { msg_send![super(this), initWithFrame: frame] };
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                rect(0., 0., 0., 0.),
                NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::ActiveAlways
                    | NSTrackingAreaOptions::InVisibleRect,
                Some(&row),
                None,
            )
        };
        row.addTrackingArea(&area);
        row.restyle();
        row
    }
    /// A view shown only while the pointer is over the row, such as a close button.
    pub fn set_accessory(&self, v: &NSView) {
        v.setHidden(!self.ivars().hover.get());
        *self.ivars().accessory.borrow_mut() = Some(unsafe {
            Retained::retain(v as *const NSView as *mut NSView).unwrap()
        });
    }
    /// Let the row be dragged up and down. `action` is sent when it is let go.
    pub fn set_drop(&self, action: Sel) {
        self.ivars().drop.set(Some(action));
    }
    /// Give the row the profile heading's right-click menu.
    pub fn set_group_menu(&self) {
        self.ivars().group.set(true);
    }
    /// Also tell the target, with `action`, each time the dragged row moves.
    pub fn set_moving(&self, action: Sel) {
        self.ivars().moving.set(Some(action));
    }
    pub fn set_selected(&self, on: bool) {
        if self.ivars().selected.replace(on) != on {
            self.restyle();
        }
    }
    fn restyle(&self) {
        let state = self.ivars();
        let alpha = match (state.selected.get(), state.hover.get()) {
            (true, _) => 0.13,
            (false, true) => 0.07,
            _ => 0.0,
        };
        paint(self, &rgb(WHITE, state.base + alpha), state.radius);
        if let Some(v) = &*state.accessory.borrow() {
            v.setHidden(!state.hover.get());
        }
    }
}
