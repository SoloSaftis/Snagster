//! KDE Plasma on Wayland: the recording bar's place and the editor's return, through KWin.
//!
//! A Wayland program can't place its windows or keep one above the others, and KWin opens the
//! recording bar in the middle of the screen, over what is being recorded. KWin offers its
//! scripting interface on the session bus (`org.kde.KWin`, `/Scripting`), and a small script
//! can do what the program can't: keep the bar above other windows, move it to a corner, and
//! un-minimize the editor after a recording that was stopped without a click on the bar (a
//! hotkey, the desktop's own "stop sharing"). Where the bus or KWin isn't there (another
//! desktop, a Flatpak without access to KWin), every call fails quietly and Snagster carries on
//! without it.

use std::path::PathBuf;
mod squash;
pub use squash::start as prepare_tray;

/// The space between the bar and the screen's edges (the panel's side excluded by KWin).
pub const MARGIN: i32 = 24;

/// Whether the desktop is KDE Plasma (where KWin's scripting is worth asking).
pub fn on_kde() -> bool {
    is_kde(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
}

fn is_kde(current_desktop: &str) -> bool {
    current_desktop.split(':').any(|d| d.eq_ignore_ascii_case("kde"))
}

/// A string as a JavaScript literal (JSON's rules are JavaScript's).
fn js_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// The script that keeps the bar (Snagster's window titled `title`) above the others and puts
/// it in the bottom-right corner of the screen it opened on, once: the person may drag it
/// after. It also watches for the bar while it opens (KWin may see the window before its title).
pub fn bar_script(pid: u32, title: &str, margin: i32) -> String {
    format!(
        r#"(function () {{
    const pid = {pid}, title = {title}, margin = {margin};
    const placed = new Set();
    function place(w) {{
        if (!w || w.pid !== pid || w.caption !== title) return;
        const id = String(w.internalId);
        if (placed.has(id)) return;
        placed.add(id);
        w.keepAbove = true;
        const a = workspace.clientArea(KWin.PlacementArea, w);
        const g = w.frameGeometry;
        w.frameGeometry = {{ x: a.x + a.width - g.width - margin, y: a.y + a.height - g.height - margin, width: g.width, height: g.height }};
    }}
    function watch(w) {{
        if (!w || w.pid !== pid) return;
        place(w);
        w.captionChanged.connect(function () {{ place(w); }});
    }}
    workspace.windowList().forEach(watch);
    workspace.windowAdded.connect(watch);
}})();
"#,
        title = js_string(title)
    )
}

/// The script that brings back Snagster's minimized windows other than the bar (the editor)
/// and gives the editor the focus.
pub fn bring_back_script(pid: u32, bar_title: &str) -> String {
    format!(
        r#"(function () {{
    const pid = {pid}, bar = {bar};
    for (const w of workspace.windowList()) {{
        if (w.pid === pid && w.caption !== bar && w.minimized && w.normalWindow) {{
            w.minimized = false;
            workspace.activeWindow = w;
        }}
    }}
}})();
"#,
        bar = js_string(bar_title)
    )
}

/// The name a script of this Snagster is loaded under (one per kind, per running Snagster).
pub fn script_name(kind: &str) -> String {
    format!("snagster-{kind}-{}", std::process::id())
}

/// Load `js` into KWin under `name` (replacing one loaded before under that name) and run it.
/// It stays loaded (its handlers keep working) until `unload`.
pub fn run(name: &str, js: &str) -> Result<(), String> {
    // Only the person's own runtime folder: a guessable name in a shared /tmp could be swapped
    // for someone else's script before KWin reads it.
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or("no XDG_RUNTIME_DIR")?;
    let path = dir.join(format!("{name}.js"));
    std::fs::write(&path, js).map_err(|e| e.to_string())?;
    let file = path.to_string_lossy().to_string();
    let result = pollster::block_on(async {
        use ashpd::zbus::Connection;
        let conn = Connection::session().await.map_err(|e| e.to_string())?;
        let scripting = |method: &'static str| (Some("org.kde.KWin"), "/Scripting", Some("org.kde.kwin.Scripting"), method);
        let (dest, path, iface, method) = scripting("unloadScript");
        let _ = conn.call_method(dest, path, iface, method, &(name,)).await;
        let (dest, path, iface, method) = scripting("loadScript");
        let reply = conn.call_method(dest, path, iface, method, &(file.as_str(), name)).await.map_err(|e| e.to_string())?;
        let id: i32 = reply.body().deserialize().map_err(|e| e.to_string())?;
        if id < 0 {
            return Err("KWin didn't load the script".to_string());
        }
        let script = format!("/Scripting/Script{id}");
        conn.call_method(Some("org.kde.KWin"), script.as_str(), Some("org.kde.kwin.Script"), "run", &())
            .await
            .map_err(|e| e.to_string())?;
        Ok(())
    });
    // KWin has read it by now (loading reads the file).
    let _ = std::fs::remove_file(&path);
    result
}

/// Run the bar's script, keep it while the bar is there, and take it out once `done` is
/// dropped or sent to: on one thread, so the unload never comes before the load.
pub fn keep_bar_placed(js: String, done: std::sync::mpsc::Receiver<()>) {
    // A name of its own per recording: a new bar's script is never taken out by the last one's
    // unload, however soon after Stop it opens.
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let name = script_name(&format!("bar{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::thread::spawn(move || {
        if let Err(e) = run(&name, &js) {
            eprintln!("KWin didn't place the recording bar: {e}");
            return;
        }
        let _ = done.recv();
        unload(&name);
    });
}

/// Take a script loaded with `run` out of KWin (its handlers stop).
pub fn unload(name: &str) {
    let _ = pollster::block_on(async {
        let conn = ashpd::zbus::Connection::session().await?;
        conn.call_method(Some("org.kde.KWin"), "/Scripting", Some("org.kde.kwin.Scripting"), "unloadScript", &(name,)).await
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plasma_counts_as_kde() {
        assert!(is_kde("KDE"));
        assert!(is_kde("kde"));
        assert!(is_kde("ubuntu:KDE"));
        assert!(!is_kde("ubuntu:GNOME"));
        assert!(!is_kde(""));
        assert!(!is_kde("KDEish"));
    }

    #[test]
    fn the_scripts_name_this_snagster_and_its_bar() {
        let s = bar_script(4242, "Recording", MARGIN);
        assert!(s.contains("const pid = 4242, title = \"Recording\", margin = 24;"), "{s}");
        assert!(s.contains("w.keepAbove = true"));
        assert!(s.contains("KWin.PlacementArea"), "the corner of the free area, panels left out");
        assert!(s.contains("workspace.windowAdded.connect"), "a bar that opens after the script runs");
        let b = bring_back_script(4242, "Recording");
        assert!(b.contains("w.minimized = false") && b.contains("workspace.activeWindow = w"));
        assert!(b.contains("w.caption !== bar"), "the bar itself stays as it is");
        assert!(script_name("bar").starts_with("snagster-bar-"));
    }

    #[test]
    fn a_title_can_never_break_out_of_the_script() {
        // Translated titles may hold quotes or backslashes.
        let s = bar_script(1, "Rec\"ord'\\ing\n});evil();", MARGIN);
        assert!(s.contains(r#"title = "Rec\"ord'\\ing\n});evil();""#), "{s}");
        assert!(!s.contains("\n});evil();"));
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Editor,
    Tray,
    Panel,
}

/// Hide before egui commits the editor decorations and size. Minimize only
/// after removing the taskbar target so KWin has no visible task to animate.
pub fn conceal(minimize: bool) {
    let name = script_name("conceal");
    let js = format!(r#"for (const w of workspace.windowList()) {{
        if (w.pid !== {} || !w.normalWindow || !(w.caption === "Snagster" || w.caption.endsWith(" – Snagster"))) continue;
        w.opacity = 0;
        w.skipTaskbar = true;
        w.skipSwitcher = true;
        if ({minimize}) w.minimized = true;
    }}"#, std::process::id());
    if run(&name, &js).is_ok() {
        unload(&name);
    }
}

/// A minimized Wayland surface receives no frame callbacks. Wake only a
/// window concealed by our tray code, keeping it transparent until sized.
/// Otherwise eframe can spend 250 ms waiting for a missed redraw.
pub fn wake_panel() {
    if !on_kde() || !crate::capture::desktop_screenshots_only() {
        return;
    }
    let name = script_name("wake-panel");
    let js = format!(r#"for (const w of workspace.windowList()) {{
        if (w.pid === {} && w.normalWindow && w.minimized && w.skipTaskbar &&
            w.skipSwitcher && w.opacity === 0 && (w.caption === "Snagster" || w.caption.endsWith(" – Snagster"))) {{
            w.minimized = false;
        }}
    }}"#, std::process::id());
    if run(&name, &js).is_ok() {
        unload(&name);
    }
}

/// Wayland cannot unminimize a window, place it, or remove it from the task switcher.
/// Only change our editor, never a dialog or a recording bar. Run transitions in order.
#[derive(Default)]
pub struct TrayWindow {
    mode: Mode,
    jobs: Option<crate::app::work::Jobs<()>>,
    restore: Option<eframe::egui::Vec2>,
    // Dropping the sender interrupts pending configure and fallback waits.
    transition: Option<std::sync::mpsc::Sender<()>>,
}

impl TrayWindow {
    pub fn update(&mut self, mode: Mode, native: f32, editor: eframe::egui::Vec2) {
        if mode == self.mode {
            return;
        }
        let old = std::mem::replace(&mut self.mode, mode);
        if mode == Mode::Panel {
            self.restore = Some(editor);
        }
        let editor = if old == Mode::Panel { self.restore.take().unwrap_or(editor) } else { editor };
        let (tx, rx) = std::sync::mpsc::channel();
        self.transition = Some(tx);
        let jobs = self.jobs.get_or_insert_with(crate::app::work::Jobs::new);
        jobs.finished(usize::MAX);
        jobs.queue(move || {
            use std::sync::mpsc::RecvTimeoutError;
            let superseded = |ms| rx.recv_timeout(std::time::Duration::from_millis(ms)) != Err(RecvTimeoutError::Timeout);
            if superseded(0) {
                return;
            }
            let name = script_name("tray");
            if old == Mode::Panel {
                // KWin reports the frame margins only after the decoration change commits.
                let reset = format!(r#"for (const w of workspace.windowList()) {{
                    if (w.pid === {} && w.normalWindow && (w.caption === "Snagster" || w.caption.endsWith(" – Snagster"))) {{
                        w.keepAbove = false;
                        w.noBorder = false;
                    }}
                }}"#, std::process::id());
                if run(&name, &reset).is_ok() {
                    unload(&name);
                }
            }
            // Let Wayland commit the changed minimum size and decorations first.
            // At startup the first hide can also precede KWin mapping the window.
            let settle = match (old, mode) {
                (_, Mode::Panel) => 16,
                (Mode::Panel, _) | (_, Mode::Tray) => 90,
                _ => 0,
            };
            if superseded(settle) {
                return;
            }
            let script = tray_script(std::process::id(), old, mode, native, editor);
            if run(&name, &script).is_ok() {
                if mode == Mode::Panel {
                    // Keep the geometry callback alive through the Wayland configure/ack.
                    if superseded(300) {
                        unload(&name);
                        return;
                    }
                    // A compositor may constrain the requested size. Never strand an invisible window.
                    let fallback = format!(r#"for (const w of workspace.windowList()) {{
                        if (w.pid === {} && w.normalWindow && w.keepAbove && !w.minimized && w.opacity === 0) w.opacity = 1;
                    }}"#, std::process::id());
                    unload(&name);
                    let _ = run(&name, &fallback);
                }
                unload(&name);
            }
        });
    }
}

fn tray_script(pid: u32, old: Mode, mode: Mode, native: f32, editor: eframe::egui::Vec2) -> String {
    let size = crate::panel::PANEL_SIZE * crate::panel::compact_scale(native);
    format!(r#"(function () {{
    for (const w of workspace.windowList()) {{
        if (w.pid !== {pid} || !w.normalWindow || !(w.caption === "Snagster" || w.caption.endsWith(" – Snagster"))) continue;
        const a = workspace.clientArea(KWin.PlacementArea, w);
        if ({was_panel}) {{
            w.keepAbove = false;
            w.noBorder = false;
            const width = Math.min(a.width, {editor_w} + w.frameGeometry.width - w.clientGeometry.width);
            const height = Math.min(a.height, {editor_h} + w.frameGeometry.height - w.clientGeometry.height);
            w.frameGeometry = {{x:a.x+(a.width-width)/2, y:a.y+(a.height-height)/2, width, height}};
        }}
        if ({hidden}) {{
            w.opacity = 0;
            w.skipTaskbar = true;
            w.skipSwitcher = true;
            w.minimized = true;
            return;
        }}
        w.skipTaskbar = {panel};
        w.skipSwitcher = {panel};
        if (!{panel}) w.opacity = 1;
        if ({panel}) {{
            w.keepAbove = true;
            w.noBorder = true;
            const width = {width}, height = {height};
            const x = a.x+a.width-width-16, y = a.y+a.height-height-16;
            w.opacity = 0;
            w.minimized = false;
            let done = false;
            function reveal() {{
                const g = w.frameGeometry;
                if (done || w.minimized || Math.abs(g.width-width)>1 || Math.abs(g.height-height)>1 ||
                    Math.abs(g.x-x)>1 || Math.abs(g.y-y)>1) return;
                done = true;
                w.frameGeometryChanged.disconnect(reveal);
                w.opacity = 1;
                workspace.activeWindow = w;
            }}
            w.frameGeometryChanged.connect(reveal);
            w.frameGeometry = {{x, y, width, height}};
            reveal();
            return;
        }}
        if ({was_hidden}) {{
            w.minimized = false;
            workspace.activeWindow = w;
        }}
        return;
    }}
}})();"#,
        width = size.x.ceil(), height = size.y.ceil(),
        editor_w = editor.x.round(), editor_h = editor.y.round(),
        was_panel = old == Mode::Panel, was_hidden = old == Mode::Tray,
        hidden = mode == Mode::Tray, panel = mode == Mode::Panel,
    )
}
