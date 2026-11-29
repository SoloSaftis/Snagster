//! Snagster's dialogs and secondary windows (Settings, About, Library, a dialog) belong to its
//! main window on Windows: each one gets the main window as its owner, so it always stays above
//! Snagster's window and goes away and comes back with it when it is minimised and restored
//! (Microsoft's guidance for an app's dialogs and secondary windows).
//!
//! A box owned by the main window has no taskbar button of its own and no Minimise (it would
//! have nowhere to go), except the long-lived work windows (`keeps_taskbar_button`: Library,
//! GIF recordings, Grabbed text), which keep both and are owned all the same.
//!
//! While Snagster's window is hidden in the tray, every box is let go again with its own taskbar
//! button (a hidden owner doesn't hide its boxes, which would be left with nothing to find them
//! by), and owned again once the window is back. A box opened then is the same: it belongs to
//! the window once it is shown.
//!
//! eframe hands out only the main window's handle, so a box's window is found among the windows
//! of the thread that made them (this one) by its title. winit rewrites a window's extended style
//! (with its taskbar mark) when the window changes, so every frame puts the box's right again.

use crate::dialog_tracker::Tracker;
use std::collections::HashMap;
use std::sync::atomic::{AtomicIsize, Ordering};

/// The main window's handle (HWND); 0 until it is known.
static MAIN: AtomicIsize = AtomicIsize::new(0);

/// Note the main window (once, when it is made). Not a Win32 window: no main window.
pub(crate) fn set_main(handle: Option<raw_window_handle::RawWindowHandle>) {
    MAIN.store(handle.and_then(hwnd_of).unwrap_or(0), Ordering::Relaxed);
}

/// The HWND in a window handle; None for any other kind of window.
pub(crate) fn hwnd_of(handle: raw_window_handle::RawWindowHandle) -> Option<isize> {
    match handle {
        raw_window_handle::RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

/// The boxes people work in for a while and switch to (`own_window` keys): owned like the
/// others, but with a taskbar button and Minimise of their own.
pub(crate) fn keeps_taskbar_button(key: &str) -> bool {
    matches!(key, "library" | "gifs" | "grabbed-text")
}

/// One top-level window of Snagster's window thread as the search sees it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Candidate {
    pub hwnd: isize,
    pub title: String,
    /// Its owner (0: none).
    pub owner: isize,
}

/// The window among `candidates` titled `title`, other than the main window `main` and other
/// than one that already belongs to it. Two matching windows (two boxes with one title) pick the
/// first Windows lists, the one on top: the newest.
pub(crate) fn pick(candidates: &[Candidate], title: &str, main: isize) -> Option<isize> {
    candidates.iter().find(|c| c.hwnd != main && c.owner != main && c.title == title).map(|c| c.hwnd)
}

/// What to do with an open box this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Step {
    /// Find its window and give it the main window as owner.
    Find,
    /// It is owned: keep its style right.
    Keep,
    /// The main window is hidden in the tray: let the box go, with its own taskbar button.
    Release,
    /// Nothing now (the main window is minimised: owned boxes went with it, the others wait).
    Wait,
}

/// What to do with a box (`owned`: it belongs to the main window now), given the main window's
/// state.
pub(crate) fn step(main_visible: bool, main_minimized: bool, owned: bool) -> Step {
    match (main_visible, main_minimized, owned) {
        (false, _, true) => Step::Release,
        (false, _, false) | (true, true, _) => Step::Wait,
        (true, false, true) => Step::Keep,
        (true, false, false) => Step::Find,
    }
}

/// WS_EX_APPWINDOW: the window has a taskbar button whatever its owner.
const WS_EX_APPWINDOW: isize = 0x0004_0000;

/// The extended style a box should have: with WS_EX_APPWINDOW when it has a taskbar button of
/// its own (`button`), everything else kept.
pub(crate) fn with_button(ex: isize, button: bool) -> isize {
    if button { ex | WS_EX_APPWINDOW } else { ex & !WS_EX_APPWINDOW }
}

/// Which boxes belong to the main window (their window, and the frame they were last seen in).
#[derive(Debug, Default)]
struct State {
    search: Tracker,
    owned: HashMap<String, (isize, u64)>,
}

impl State {
    /// `key`'s owned window, if it was owned in the frame before `pass` (a box away for a frame
    /// is a new window).
    fn owned(&mut self, key: &str, pass: u64) -> Option<isize> {
        match self.owned.get(key) {
            Some(&(h, last)) if last.saturating_add(1) >= pass => Some(h),
            Some(_) => {
                self.owned.remove(key);
                None
            }
            None => None,
        }
    }
}

fn state() -> &'static std::sync::Mutex<State> {
    static S: std::sync::OnceLock<std::sync::Mutex<State>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

/// Called every frame (`pass`, egui's `cumulative_pass_nr`) an `own_window` box (`key`, titled
/// `title`, in viewport `id`) is open in a window of its own.
/// `resizable` boxes have Minimise and Maximise while they don't belong to the main window.
pub(crate) fn shown(ctx: &eframe::egui::Context, id: eframe::egui::ViewportId, key: &str, title: &str, resizable: bool, pass: u64) {
    let main = MAIN.load(Ordering::Relaxed);
    if main == 0 {
        return;
    }
    let Ok(mut s) = state().lock() else { return };
    let owned = s.owned(key, pass).filter(|&h| sys::still_owned(h, main));
    if owned.is_none() {
        s.owned.remove(key);
    }
    let (visible, minimized) = sys::main_state(main);
    let button = keeps_taskbar_button(key);
    match step(visible, minimized, owned.is_some()) {
        Step::Find => {
            if !s.search.want(key, pass) {
                return;
            }
            if let Some(h) = sys::attach(title, main, button) {
                s.search.done(key);
                s.owned.insert(key.to_string(), (h, pass));
                if !button {
                    minimise_button(ctx, id, resizable, false);
                }
            }
        }
        Step::Keep => {
            if let Some(h) = owned {
                sys::keep_style(h, button);
                s.owned.insert(key.to_string(), (h, pass));
            }
        }
        Step::Release => {
            if let Some(h) = owned {
                sys::release(h, button);
            }
            s.owned.remove(key);
            s.search.closed(key);
            if !button {
                minimise_button(ctx, id, resizable, true);
            }
        }
        Step::Wait => {
            if let Some(h) = owned {
                s.owned.insert(key.to_string(), (h, pass));
            }
        }
    }
}

/// Show or take away a resizable box's Minimise (a fixed-size box has neither Minimise nor
/// Maximise, and a box with its own taskbar button keeps Minimise).
fn minimise_button(ctx: &eframe::egui::Context, id: eframe::egui::ViewportId, resizable: bool, on: bool) {
    if resizable {
        ctx.send_viewport_cmd_to(id, eframe::egui::ViewportCommand::EnableButtons { close: true, minimized: on, maximize: true });
    }
}

/// Called when an `own_window` box closes.
pub(crate) fn closed(key: &str) {
    if let Ok(mut s) = state().lock() {
        s.search.closed(key);
        s.owned.remove(key);
    }
}

#[cfg(windows)]
mod sys {
    use super::{Candidate, pick, with_button};
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GW_OWNER, GWL_EXSTYLE, GWLP_HWNDPARENT, GetWindow, GetWindowLongPtrW, IsIconic, IsWindow, IsWindowVisible, SetWindowLongPtrW};

    fn hwnd(h: isize) -> HWND {
        h as HWND
    }

    /// Whether the main window is shown, and whether it is minimised.
    pub(super) fn main_state(main: isize) -> (bool, bool) {
        // SAFETY: plain questions about a window handle; a stale handle answers false.
        unsafe { (IsWindowVisible(hwnd(main)) != 0, IsIconic(hwnd(main)) != 0) }
    }

    /// Whether `h` is still a window owned by `main` (a box closed and opened again within a
    /// frame is a new window).
    pub(super) fn still_owned(h: isize, main: isize) -> bool {
        // SAFETY: as above.
        unsafe { IsWindow(hwnd(h)) != 0 && GetWindow(hwnd(h), GW_OWNER) as isize == main }
    }

    /// Find the window titled `title` and make it belong to `main`; its window when done.
    pub(super) fn attach(title: &str, main: isize, button: bool) -> Option<isize> {
        use windows_sys::Win32::System::Threading::GetCurrentThreadId;
        use windows_sys::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, GetWindowTextW};
        unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> windows_sys::core::BOOL {
            // SAFETY: `l` is the `Vec` below, alive for the whole (synchronous) enumeration.
            let found = unsafe { &mut *(l as *mut Vec<Candidate>) };
            let mut buf = [0u16; 256];
            // SAFETY: the buffer's length is what is passed; the window is this thread's own.
            let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) };
            let owner = unsafe { GetWindow(h, GW_OWNER) };
            found.push(Candidate { hwnd: h as isize, title: String::from_utf16_lossy(&buf[..n.max(0) as usize]), owner: owner as isize });
            1
        }
        let mut found: Vec<Candidate> = Vec::new();
        // SAFETY: the callback only writes to `found`, which outlives the call. The boxes'
        // windows are made on this thread (eframe's window thread, where `own_window` runs).
        unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(collect), &mut found as *mut Vec<Candidate> as LPARAM) };
        let h = pick(&found, title, main)?;
        // GWLP_HWNDPARENT on a top-level window sets its owner (not its parent).
        // SAFETY: both are live windows of this thread.
        unsafe { SetWindowLongPtrW(hwnd(h), GWLP_HWNDPARENT, main) };
        if !still_owned(h, main) {
            return None;
        }
        keep_style(h, button);
        Some(h)
    }

    /// Give an owned box the style it should have: winit marks every window WS_EX_APPWINDOW
    /// (a taskbar button whatever its owner) whenever it changes it.
    pub(super) fn keep_style(h: isize, button: bool) {
        // SAFETY: a live window of this thread.
        let ex = unsafe { GetWindowLongPtrW(hwnd(h), GWL_EXSTYLE) };
        let want = with_button(ex, button);
        if want != ex {
            unsafe { SetWindowLongPtrW(hwnd(h), GWL_EXSTYLE, want) };
            taskbar(h, false);
        }
    }

    /// Let an owned box go, with its taskbar button back.
    pub(super) fn release(h: isize, button: bool) {
        // SAFETY: a live window of this thread.
        unsafe {
            SetWindowLongPtrW(hwnd(h), GWLP_HWNDPARENT, 0);
            let ex = GetWindowLongPtrW(hwnd(h), GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd(h), GWL_EXSTYLE, with_button(ex, true));
        }
        if !button {
            taskbar(h, true);
        }
    }

    /// Add or take away the box's taskbar button now (the style alone counts the next time the
    /// window is shown).
    fn taskbar(h: isize, add: bool) {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
        use windows::Win32::UI::Shell::{ITaskbarList, TaskbarList};
        // SAFETY: COM on the window thread (already set up by winit; this only makes sure), and
        // a taskbar call on a live window of this thread.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            if let Ok(list) = CoCreateInstance::<_, ITaskbarList>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
                && list.HrInit().is_ok()
            {
                let w = windows::Win32::Foundation::HWND(h as *mut std::ffi::c_void);
                let _ = if add { list.AddTab(w) } else { list.DeleteTab(w) };
            }
        }
    }
}

/// Other systems (only the tests build this module there): no windows to own.
#[cfg(not(windows))]
mod sys {
    pub(super) fn main_state(_main: isize) -> (bool, bool) {
        (false, false)
    }
    pub(super) fn still_owned(_h: isize, _main: isize) -> bool {
        false
    }
    pub(super) fn attach(_title: &str, _main: isize, _button: bool) -> Option<isize> {
        None
    }
    pub(super) fn keep_style(_h: isize, _button: bool) {}
    pub(super) fn release(_h: isize, _button: bool) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(hwnd: isize, title: &str, owner: isize) -> Candidate {
        Candidate { hwnd, title: title.into(), owner }
    }

    #[test]
    fn the_box_is_found_by_its_title() {
        let main = 0x10;
        let list = [c(main, "Settings", 0), c(0x30, "Grabbed text", 0), c(0x20, "Settings", 0), c(0x40, "tray_icon_app", 0)];
        assert_eq!(pick(&list, "Settings", main), Some(0x20), "not the main window, even with the same title");
        assert_eq!(pick(&list, "About Snagster", main), None, "no window with that title yet");
    }

    #[test]
    fn a_window_that_already_belongs_is_not_picked_again_and_the_top_one_wins() {
        let main = 1;
        let list = [c(5, "New image", main), c(9, "New image", 0), c(3, "New image", 0)];
        assert_eq!(pick(&list, "New image", main), Some(9), "the first listed is on top: the newest");
        assert_eq!(pick(&list[..1], "New image", main), None, "already Snagster's");
        assert_eq!(pick(&[c(7, "Library", 99)], "Library", main), Some(7), "owned by something else: still taken");
    }

    #[test]
    fn a_box_belongs_while_the_window_is_shown_and_is_let_go_while_it_is_in_the_tray() {
        assert_eq!(step(true, false, false), Step::Find);
        assert_eq!(step(true, false, true), Step::Keep);
        assert_eq!(step(false, false, true), Step::Release, "hidden in the tray: the box would be left with nothing to find it by");
        assert_eq!(step(false, false, false), Step::Wait, "opened from the tray: its own taskbar button until the window is back");
        assert_eq!(step(true, true, true), Step::Wait, "minimised: Windows hid the owned box with it");
        assert_eq!(step(true, true, false), Step::Wait, "minimised: an owned box would be hidden with it");
    }

    #[test]
    fn only_the_work_windows_keep_a_taskbar_button() {
        for key in ["library", "gifs", "grabbed-text"] {
            assert!(keeps_taskbar_button(key), "{key}");
        }
        for key in ["settings", "dialog", "about", "shortcuts", "language", "timer", "update", "stream-confirm", "screen-access"] {
            assert!(!keeps_taskbar_button(key), "{key}");
        }
    }

    #[test]
    fn the_taskbar_style_is_the_only_bit_that_changes() {
        // What winit gave Settings: WS_EX_APPWINDOW | WS_EX_WINDOWEDGE | WS_EX_ACCEPTFILES.
        assert_eq!(with_button(0x0004_0110, false), 0x0000_0110);
        assert_eq!(with_button(0x0000_0110, false), 0x0000_0110);
        assert_eq!(with_button(0x0000_0110, true), 0x0004_0110);
        assert_eq!(with_button(0x0004_0110, true), 0x0004_0110);
    }

    #[test]
    fn a_box_away_for_a_frame_is_a_new_window() {
        let mut s = State::default();
        s.owned.insert("dialog".into(), (42, 10));
        assert_eq!(s.owned("dialog", 11), Some(42), "drawn in the frame before: the same window");
        assert_eq!(s.owned("dialog", 13), None, "away in frame 12: found afresh");
        assert!(!s.owned.contains_key("dialog"));
    }

    #[test]
    fn only_win32_handles_have_an_hwnd() {
        use raw_window_handle::{RawWindowHandle, Win32WindowHandle, XlibWindowHandle};
        let h = Win32WindowHandle::new(std::num::NonZeroIsize::new(0x0001_0234).unwrap());
        assert_eq!(hwnd_of(RawWindowHandle::Win32(h)), Some(0x0001_0234));
        assert_eq!(hwnd_of(RawWindowHandle::Xlib(XlibWindowHandle::new(7))), None);
    }

    #[test]
    fn without_a_main_window_nothing_is_searched() {
        set_main(None);
        let ctx = eframe::egui::Context::default();
        shown(&ctx, eframe::egui::ViewportId::from_hash_of("t"), "no-main", "Anything", true, 1);
        assert!(!state().lock().unwrap().search.knows("no-main"), "not even counted");
        closed("never-shown");
    }
}
