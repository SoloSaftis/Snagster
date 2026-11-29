//! Which of Snagster's own windows (an `own_window` box: Settings, a dialog) still has to be
//! given the main window as its parent or owner: `x11_dialog` on X11 and `win_dialog` on Windows
//! look for a new box's window for a while, once it has its parent they stop, and a box that
//! closes and opens again is a new window to look for.

/// How many frames a new window is looked for before giving up (the window manager may take a
/// moment to map it; past this, something else is wrong and searching every frame is waste).
pub(crate) const TRIES: u32 = 120;

/// What is known about each open window: tries left (0 = done or given up) and the last frame
/// (egui's pass number) it was drawn in.
#[derive(Debug, Default)]
pub(crate) struct Tracker(std::collections::HashMap<String, (u32, u64)>);

impl Tracker {
    /// Whether to look for `key`'s window in frame `pass` (and count the try). A box that
    /// wasn't drawn in the frame before is a new window, however the old one closed (its X, a
    /// Cancel or Create button, the box being dropped), and is looked for afresh.
    pub(crate) fn want(&mut self, key: &str, pass: u64) -> bool {
        let (left, last) = self.0.entry(key.to_string()).or_insert((TRIES, pass));
        if last.saturating_add(1) < pass {
            *left = TRIES;
        }
        *last = pass;
        if *left == 0 {
            return false;
        }
        *left -= 1;
        true
    }
    /// `key`'s window has its parent: stop looking.
    pub(crate) fn done(&mut self, key: &str) {
        if let Some((left, _)) = self.0.get_mut(key) {
            *left = 0;
        }
    }
    /// `key`'s window closed: a new one with that key is looked for again.
    pub(crate) fn closed(&mut self, key: &str) {
        self.0.remove(key);
    }
    /// Whether `key` has been looked for since it last closed.
    #[cfg(test)]
    pub(crate) fn knows(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_looked_for_a_while_then_left() {
        let mut t = Tracker::default();
        let tries = (0..TRIES as u64 + 5).filter(|&pass| t.want("dialog", pass)).count();
        assert_eq!(tries as u32, TRIES, "gives up after {TRIES} frames in a row");
        assert!(t.want("settings", 200), "each window on its own");
        t.done("settings");
        assert!(!t.want("settings", 201), "found: no more searching");
    }

    /// The dialogs share one key; a dialog closed with its own Cancel or Create (no close
    /// request reaches `own_window`) and opened again is a new window that needs its parent.
    #[test]
    fn a_box_that_was_away_for_a_frame_is_looked_for_again() {
        let mut t = Tracker::default();
        assert!(t.want("dialog", 10));
        t.done("dialog");
        assert!(!t.want("dialog", 11), "still the same window");
        assert!(!t.want("dialog", 12));
        // Not drawn in frame 13 (Cancel pressed), back in 14 (New image again).
        assert!(t.want("dialog", 14), "a new window with the key is looked for");
        t.done("dialog");
        assert!(!t.want("dialog", 15));
    }

    #[test]
    fn a_closed_window_is_forgotten() {
        let mut t = Tracker::default();
        assert!(t.want("about", 1));
        assert!(t.knows("about"));
        t.done("about");
        t.closed("about");
        assert!(!t.knows("about"));
        assert!(t.want("about", 2), "closed by its X and opened at once: looked for again");
    }
}
