//! Live ink over the screen on macOS: a borderless, see-through panel on every screen
//! (`opaque = NO`, a clear background, no shadow) at the screen saver's level and on every
//! Space. It never makes Snagster the active app (a non-activating panel), and it is kept out
//! of screen copies (`sharingType = none`), so the stream gets the ink once, drawn into the
//! composed frame. While Draw is off it ignores the mouse; while it is on it takes it, except
//! over Snagster's own window when that is in front.
//!
//! AppKit wants its windows on the main thread (winit's), so the overlay's thread does the
//! pixel work and hands the main thread what to show twice a turn: a picture is a grid of image
//! tiles at the screen's own resolution, and only the tiles a stroke crosses are sent again.
//! The mouse on a panel comes in through a local event monitor on the main thread. While
//! drawing over another program a panel takes the keyboard without making Snagster the active
//! app, so Esc and ⌘Z go to the ink and never to that program (as the keyboard hook does on
//! Windows); other keys typed meanwhile go nowhere.

use super::Paint;
use crate::ink::{Area, Space};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSBitmapFormat, NSBitmapImageRep, NSColor, NSCursor, NSDeviceRGBColorSpace, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSImage, NSImageScaling, NSImageView,
    NSPanel, NSResponder, NSScreen, NSScreenSaverWindowLevel, NSWindow, NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowSharingType, NSWindowStyleMask,
};
use objc2_foundation::{NSObject, NSPoint, NSRect, NSSize};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static STARTED: AtomicBool = AtomicBool::new(false);

/// A picture's tiles are this many pixels square.
const TILE: u32 = 256;

/// One screen: where it is on the desktop (points) and its pixels to a point.
type Screen = ((i32, i32, u32, u32), f32);

/// Start the overlay's thread (once; it runs while Snagster runs and shows nothing while there
/// is no ink and Draw is off).
pub fn run() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    if std::thread::Builder::new().name("snagster-ink".into()).spawn(main_loop).is_err() {
        STARTED.store(false, Ordering::SeqCst);
    }
}

/// Run `f` on the main thread and wait for it (None if the main thread isn't AppKit's).
fn on_main<R: Send>(f: impl FnOnce(MainThreadMarker) -> R + Send) -> Option<R> {
    let mut out = None;
    DispatchQueue::main().exec_sync(|| {
        if let Some(mtm) = MainThreadMarker::new() {
            out = Some(f(mtm));
        }
    });
    out
}

/// What the main thread tells the overlay's thread each turn.
struct Seen {
    screens: Vec<Screen>,
    /// The mouse pointer on the desktop.
    pointer: [f32; 2],
    /// Snagster is the active app, its window is shown, and where it is.
    ours: bool,
    shown: bool,
    front: Option<(i32, i32, u32, u32)>,
    /// The desktop's accent colour (read here: AppKit colours belong on the main thread).
    accent: [u8; 4],
}

/// What a screen's panel should show: whether it is shown, whether it lets the mouse through,
/// and the tiles that changed (None: nothing in it any more).
struct Show {
    screen: Screen,
    show: bool,
    ignores: bool,
    tiles: Vec<(Area, Option<Vec<u8>>)>,
}

fn main_loop() {
    let mut paints: Vec<(Paint, Vec<u8>)> = Vec::new();
    let mut last_shown = Instant::now();
    loop {
        let (on, fading) = crate::ink::with(|i| (i.on, i.fading(Instant::now())));
        let wait = if on || fading { 16 } else if paints.iter().any(|p| p.0.shown) { 50 } else { 120 };
        std::thread::sleep(Duration::from_millis(wait));
        let now = Instant::now();
        let (on, snap) = crate::ink::with(|i| (i.on, i.snapshot(now)));
        let want = on || !snap.is_empty();
        if !want && !paints.iter().any(|p| p.0.shown) {
            // Nothing to show: the main thread isn't woken. After a while the pictures' memory
            // is given back.
            if !paints.is_empty() && last_shown.elapsed() > Duration::from_secs(30) {
                paints.clear();
                on_main(|mtm| show(mtm, Vec::new(), None, false));
            }
            continue;
        }
        last_shown = now;
        let Some(seen) = on_main(|mtm| {
            watch_events(mtm);
            seen(mtm)
        }) else {
            return;
        };
        if seen.screens != paints.iter().map(|p| (p.0.rect, p.0.scale)).collect::<Vec<_>>() {
            paints = seen
                .screens
                .iter()
                .map(|&(rect, scale)| {
                    let p = Paint::new(rect, scale);
                    let buf = vec![0; p.bytes()];
                    (p, buf)
                })
                .collect();
        }
        let text = super::hint_text();
        let front_is_ours = seen.ours && seen.shown;
        let app = if on { super::cut_out(seen.ours, seen.shown, seen.front) } else { None };
        let over_app = app.is_some_and(|r| super::inside(r, seen.pointer));
        let mut out = Vec::with_capacity(paints.len());
        for (p, buf) in &mut paints {
            let (dirty, has) = p.step(&snap, on, Some((seen.accent, &text)), (seen.pointer[0], seen.pointer[1]), app, buf);
            let tiles = dirty
                .map(|a| super::tiles_touching(a, p.size, TILE))
                .unwrap_or_default()
                .into_iter()
                .map(|t| {
                    let data = super::crop(buf, p.size.0, t);
                    let clear = data.chunks_exact(4).all(|q| q[3] == 0);
                    (t, (!clear).then_some(data))
                })
                .collect();
            out.push(Show { screen: (p.rect, p.scale), show: has, ignores: !on || over_app, tiles });
            p.shown = has;
        }
        // Esc and ⌘Z go to the ink while drawing over another program (Snagster's own window
        // handles them itself).
        on_main(|mtm| show(mtm, out, app, on && !front_is_ours));
    }
}

define_class!(
    /// A panel that can take the keyboard without making Snagster the active app (only while
    /// `KEYABLE`: drawing over another program).
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SnagsterInkPanel"]
    struct InkPanel;

    impl InkPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            KEYABLE.get()
        }
    }
);

/// One screen's panel (main thread only).
struct Win {
    panel: Retained<NSPanel>,
    screen: Screen,
    /// The picture's size in pixels.
    size: (u32, u32),
    tiles: HashMap<(i64, i64), Retained<NSImageView>>,
    ignores: bool,
    shown: bool,
}

thread_local! {
    static WINS: RefCell<Vec<Win>> = const { RefCell::new(Vec::new()) };
    /// The main screen's height in points: macOS counts y up from its bottom.
    static MAIN_H: Cell<f64> = const { Cell::new(0.0) };
    static MONITORS: RefCell<Vec<Retained<AnyObject>>> = const { RefCell::new(Vec::new()) };
    /// Snagster's window while it is left out of the overlay (desktop points).
    static APP: Cell<Option<(i32, i32, u32, u32)>> = const { Cell::new(None) };
    /// The panels take the keyboard (drawing over another program).
    static KEYABLE: Cell<bool> = const { Cell::new(false) };
    /// The pointer is the pen's crosshair.
    static CROSS: Cell<bool> = const { Cell::new(false) };
}

fn frame_of(r: NSRect) -> (f64, f64, f64, f64) {
    (r.origin.x, r.origin.y, r.size.width, r.size.height)
}

fn rect((x, y, w, h): (f64, f64, f64, f64)) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

/// The screens, the pointer, Snagster's window and the accent, as the main thread sees them.
fn seen(mtm: MainThreadMarker) -> Seen {
    let all = NSScreen::screens(mtm);
    let main_h = all.firstObject().map(|s| s.frame().size.height).unwrap_or(0.0);
    MAIN_H.set(main_h);
    let screens = all.iter().map(|s| (super::desk_from_cocoa(frame_of(s.frame()), main_h), s.backingScaleFactor() as f32)).filter(|(r, _)| r.2 > 0 && r.3 > 0).collect();
    let p = NSEvent::mouseLocation();
    let app = NSApplication::sharedApplication(mtm);
    // Snagster's own window, never one of the panels (they can be key while drawing).
    let ink = |w: &NSWindow| WINS.with(|v| v.try_borrow().is_ok_and(|v| v.iter().any(|x| x.panel.windowNumber() == w.windowNumber())));
    let (shown, front) = match app.keyWindow().filter(|w| !ink(w)).or_else(|| app.mainWindow()) {
        Some(w) => (w.isVisible() && !w.isMiniaturized(), Some(super::desk_from_cocoa(frame_of(w.frame()), main_h))),
        None => (false, None),
    };
    let accent = crate::theme::system_accent().unwrap_or(crate::theme::BRAND).to_array();
    Seen { screens, pointer: super::desk_point((p.x, p.y), main_h), ours: app.isActive(), shown, front, accent }
}

/// Bring the panels up to `list`: new panels when the screens changed, then the mouse, the
/// tiles, showing or hiding, and the keyboard (`keys`: Esc and ⌘Z go to the ink).
fn show(mtm: MainThreadMarker, list: Vec<Show>, app: Option<(i32, i32, u32, u32)>, keys: bool) {
    APP.set(app);
    let was_keyable = KEYABLE.replace(keys);
    WINS.with_borrow_mut(|wins| {
        if wins.iter().map(|w| w.screen).ne(list.iter().map(|s| s.screen)) {
            for w in wins.drain(..) {
                w.panel.orderOut(None);
                w.panel.close();
            }
            let main_h = MAIN_H.get();
            wins.extend(list.iter().map(|s| make(mtm, s.screen, main_h)));
        }
        let mut pen = false;
        for (w, s) in wins.iter_mut().zip(list) {
            if w.ignores != s.ignores {
                w.panel.setIgnoresMouseEvents(s.ignores);
                w.ignores = s.ignores;
            }
            pen |= s.show && !s.ignores;
            for (tile, data) in s.tiles {
                set_tile(mtm, w, tile, data);
            }
            if w.shown != s.show {
                if s.show {
                    w.panel.orderFrontRegardless();
                } else {
                    w.panel.orderOut(None);
                }
                w.shown = s.show;
            }
        }
        if keys && !wins.iter().any(|w| w.panel.isKeyWindow()) {
            // The keyboard to the ink, without making Snagster the active app.
            if let Some(w) = wins.iter().find(|w| w.shown) {
                w.panel.makeKeyWindow();
            }
        } else if !keys && was_keyable {
            // Give the keyboard back to the program in front: a panel that stops being key
            // when it is put away (and can't become key again when shown).
            for w in wins.iter().filter(|w| w.panel.isKeyWindow()) {
                w.panel.orderOut(None);
                if w.shown {
                    w.panel.orderFrontRegardless();
                }
            }
        }
        if pen {
            NSCursor::crosshairCursor().set();
            CROSS.set(true);
        } else if CROSS.replace(false) {
            NSCursor::arrowCursor().set();
        }
    });
}

fn make(mtm: MainThreadMarker, screen: Screen, main_h: f64) -> Win {
    let frame = rect(super::cocoa_from_desk(screen.0, main_h));
    let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    let this = InkPanel::alloc(mtm).set_ivars(());
    // SAFETY: NSPanel's designated initializer, with the arguments it takes.
    let panel: Retained<InkPanel> = unsafe { msg_send![super(this), initWithContentRect: frame, styleMask: style, backing: NSBackingStoreType::Buffered, defer: false] };
    let panel = panel.into_super();
    // SAFETY: `Win` holds the panel, so it must not free itself when closed.
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(false);
    panel.setIgnoresMouseEvents(true);
    panel.setLevel(NSScreenSaverWindowLevel);
    // Never in a screen copy: the stream gets the ink from the composed frame.
    panel.setSharingType(NSWindowSharingType::None);
    panel.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::IgnoresCycle);
    panel.setHidesOnDeactivate(false);
    panel.setBecomesKeyOnlyIfNeeded(false);
    panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
    panel.setFrame_display(frame, false);
    let p = Paint::new(screen.0, screen.1);
    Win { panel, screen, size: p.size, tiles: HashMap::new(), ignores: true, shown: false }
}

/// Show `data` (blue-green-red-alpha, premultiplied) in a panel's tile; None empties it.
fn set_tile(mtm: MainThreadMarker, w: &mut Win, tile: Area, data: Option<Vec<u8>>) {
    let key = (tile.0, tile.1);
    let Some(data) = data else {
        if let Some(v) = w.tiles.get(&key) {
            v.setImage(None);
        }
        return;
    };
    let (fx, fy, fw, fh) = super::tile_frame(tile, w.size, w.screen.1);
    let view = w.tiles.entry(key).or_insert_with(|| {
        let v = NSImageView::initWithFrame(NSImageView::alloc(mtm), rect((fx, fy, fw, fh)));
        v.setImageScaling(NSImageScaling::ScaleAxesIndependently);
        if let Some(content) = w.panel.contentView() {
            content.addSubview(&v);
        }
        v
    });
    let (tw, th) = ((tile.2 - tile.0) as isize, (tile.3 - tile.1) as isize);
    // SAFETY: the bitmap allocates its own pixels (no planes passed), `tw` x `th`, 4 bytes each
    // in rows of exactly `tw * 4`: blue, green, red, alpha in memory (32-bit little-endian
    // with alpha first), premultiplied.
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bitmapFormat_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            tw,
            th,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            NSBitmapFormat::ThirtyTwoBitLittleEndian | NSBitmapFormat::AlphaFirst,
            tw * 4,
            32,
        )
    };
    let Some(rep) = rep else { return };
    let bits = rep.bitmapData();
    if bits.is_null() {
        return;
    }
    // SAFETY: the bitmap holds `tw * th * 4` bytes and `data` is that tile's crop.
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), bits, data.len().min((tw * th * 4) as usize)) };
    let img = NSImage::initWithSize(NSImage::alloc(), NSSize::new(fw, fh));
    img.addRepresentation(&rep);
    view.setImage(Some(&img));
}

/// Whether an event is for one of the panels.
fn on_panel(e: &NSEvent) -> bool {
    let n = e.windowNumber();
    WINS.with(|w| w.try_borrow().is_ok_and(|w| w.iter().any(|x| x.panel.windowNumber() == n)))
}

/// Follow the mouse and the keyboard on the panels (once): presses, drags and releases there
/// are strokes; Esc and ⌘Z stop and undo.
fn watch_events(_mtm: MainThreadMarker) {
    MONITORS.with_borrow_mut(|m| {
        if !m.is_empty() {
            return;
        }
        let mouse_block = RcBlock::new(|ev: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit hands the handler a live event.
            mouse(unsafe { ev.as_ref() });
            ev.as_ptr()
        });
        let keys_block = RcBlock::new(|ev: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit hands the handler a live event.
            let e = unsafe { ev.as_ref() };
            if !on_panel(e) {
                return ev.as_ptr();
            }
            if e.r#type() == NSEventType::KeyDown {
                key(e);
            }
            // Every key on a panel is the ink's: nothing else would take it (and AppKit would
            // beep).
            std::ptr::null_mut()
        });
        let mouse_mask = NSEventMask::LeftMouseDown | NSEventMask::LeftMouseDragged | NSEventMask::LeftMouseUp;
        // SAFETY: the handlers only read the events; the mouse one passes them on unchanged,
        // the keyboard one keeps only the panels' own.
        unsafe {
            m.extend(NSEvent::addLocalMonitorForEventsMatchingMask_handler(mouse_mask, &mouse_block));
            m.extend(NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown | NSEventMask::KeyUp, &keys_block));
        }
    });
}

/// A key pressed while a panel has the keyboard: Esc stops drawing, ⌘Z undoes.
fn key(e: &NSEvent) {
    let flags = e.modifierFlags();
    let has = |f: NSEventModifierFlags| flags.contains(f);
    let chars = e.charactersIgnoringModifiers().map(|s| s.to_string()).unwrap_or_default();
    let (esc, z) = super::mac_keys(e.keyCode(), &chars);
    if super::hook_takes(false, esc, z, has(NSEventModifierFlags::Command), has(NSEventModifierFlags::Shift), has(NSEventModifierFlags::Option)) {
        let now = Instant::now();
        crate::ink::with(|i| {
            if i.on {
                if esc { i.set_on(false, now) } else { i.undo(now) }
            }
        });
    }
}

fn mouse(e: &NSEvent) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    if !on_panel(e) {
        return;
    }
    let Some(win) = e.window(mtm) else { return };
    let (f, l) = (win.frame(), e.locationInWindow());
    let p = super::desk_point((f.origin.x + l.x, f.origin.y + l.y), MAIN_H.get());
    let now = Instant::now();
    match e.r#type() {
        // Not on Snagster's window (the panel lets the mouse through there a moment later).
        NSEventType::LeftMouseDown if !APP.get().is_some_and(|r| super::inside(r, p)) => crate::ink::with(|i| {
            if i.on {
                i.begin(Space::Desktop, p, now);
            }
        }),
        NSEventType::LeftMouseDragged => crate::ink::with(|i| i.extend(p)),
        NSEventType::LeftMouseUp => crate::ink::with(|i| i.end(now)),
        _ => {}
    }
}
