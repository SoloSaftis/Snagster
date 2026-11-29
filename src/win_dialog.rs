//! Snagster's dialogs and secondary windows (Settings, About, Library, a dialog) belong to its
//! main window on Windows: each one gets the main window as its owner, so it always stays above
//! Snagster's window, goes away and comes back with it when it is minimised and restored, and
//! has no taskbar button of its own (Microsoft's guidance for an app's dialogs and secondary
//! windows).
//!
//! eframe hands out only the main window's handle, so a box's window is found among the windows
//! of the thread that made them (this one) by its title. A box opened while Snagster's window is
//! hidden in the tray or minimised keeps its own taskbar button until the window is back:
//! owned by a minimised window it would be hidden with it, and owned by a hidden one it would have
//! nothing in the taskbar to bring it back.

use crate::dialog_tracker::Tracker;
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

/// Whether Snagster's window can take a box now: it is shown and not minimised (see the
/// module's notes).
pub(crate) fn can_own(visible: bool, minimized: bool) -> bool {
    visible && !minimized
}

/// WS_EX_APPWINDOW: the window has a taskbar button whatever its owner.
const WS_EX_APPWINDOW: isize = 0x0004_0000;

/// A box's extended window style without WS_EX_APPWINDOW, everything else kept.
pub(crate) fn without_app_window(ex: isize) -> isize {
    ex & !WS_EX_APPWINDOW
}

fn tracker() -> &'static std::sync::Mutex<Tracker> {
    static T: std::sync::OnceLock<std::sync::Mutex<Tracker>> = std::sync::OnceLock::new();
    T.get_or_init(Default::default)
}

/// Called every frame (`pass`, egui's `cumulative_pass_nr`) an `own_window` box (`key`, titled
/// `title`) is open in a window of its own. Frames while Snagster's window is hidden or
/// minimised don't count as tries: the box is given its owner once the window is back.
pub(crate) fn shown(key: &str, title: &str, pass: u64) {
    let main = MAIN.load(Ordering::Relaxed);
    if main == 0 || !main_can_own(main) {
        return;
    }
    let Ok(mut t) = tracker().lock() else { return };
    if !t.want(key, pass) {
        return;
    }
    if attach(title, main) {
        t.done(key);
    }
}

/// Called when an `own_window` box closes.
pub(crate) fn closed(key: &str) {
    if let Ok(mut t) = tracker().lock() {
        t.closed(key);
    }
}

#[cfg(windows)]
fn main_can_own(main: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
    let h = main as windows_sys::Win32::Foundation::HWND;
    // SAFETY: plain questions about a window handle; a stale handle answers false.
    can_own(unsafe { IsWindowVisible(h) } != 0, unsafe { IsIconic(h) } != 0)
}

#[cfg(not(windows))]
fn main_can_own(_main: isize) -> bool {
    false
}

/// Find the window titled `title` and make it belong to `main`. True when that is done.
#[cfg(windows)]
fn attach(title: &str, main: isize) -> bool {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, GW_OWNER, GWL_EXSTYLE, GWLP_HWNDPARENT, GetWindow, GetWindowLongPtrW, GetWindowTextW, SetWindowLongPtrW};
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
    // SAFETY: the callback only writes to `found`, which outlives the call. The boxes' windows
    // are made on this thread (eframe's window thread, where `own_window` runs).
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(collect), &mut found as *mut Vec<Candidate> as LPARAM) };
    let Some(h) = pick(&found, title, main) else { return false };
    // GWLP_HWNDPARENT on a top-level window sets its owner (not its parent).
    // SAFETY: both are live windows of this thread.
    unsafe { SetWindowLongPtrW(h as HWND, GWLP_HWNDPARENT, main) };
    let owned = unsafe { GetWindow(h as HWND, GW_OWNER) } as isize == main;
    if owned {
        // winit marks every window WS_EX_APPWINDOW, which gives even an owned window a taskbar
        // button each time it is shown (when Snagster's window is restored, say).
        // SAFETY: as above.
        unsafe {
            let ex = GetWindowLongPtrW(h as HWND, GWL_EXSTYLE);
            SetWindowLongPtrW(h as HWND, GWL_EXSTYLE, without_app_window(ex));
        }
        drop_taskbar_button(h);
    }
    owned
}

#[cfg(not(windows))]
fn attach(_title: &str, _main: isize) -> bool {
    false
}

/// Take the box's own button off the taskbar: an owned window gets none when it is shown, but
/// the box may have been shown (with its button) a frame before it was found.
#[cfg(windows)]
fn drop_taskbar_button(h: isize) {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
    use windows::Win32::UI::Shell::{ITaskbarList, TaskbarList};
    // SAFETY: COM on the window thread (already set up by winit for drag and drop; this only
    // makes sure), and a taskbar call on a live window of this thread.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Ok(list) = CoCreateInstance::<_, ITaskbarList>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
            && list.HrInit().is_ok()
        {
            let _ = list.DeleteTab(windows::Win32::Foundation::HWND(h as *mut std::ffi::c_void));
        }
    }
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
    fn only_a_shown_window_that_is_not_minimised_takes_boxes() {
        assert!(can_own(true, false));
        assert!(!can_own(false, false), "hidden in the tray: the box keeps its taskbar button");
        assert!(!can_own(true, true), "minimised: an owned box would be hidden with it");
        assert!(!can_own(false, true));
    }

    #[test]
    fn an_owned_box_loses_only_its_taskbar_style() {
        // What winit gave Settings: WS_EX_APPWINDOW | WS_EX_WINDOWEDGE | WS_EX_ACCEPTFILES.
        assert_eq!(without_app_window(0x0004_0110), 0x0000_0110);
        assert_eq!(without_app_window(0x0000_0110), 0x0000_0110, "nothing else changes");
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
        shown("no-main", "Anything", 1);
        assert!(!tracker().lock().unwrap().knows("no-main"), "not even counted");
        closed("never-shown");
    }
}
