//! Checking GitHub for a new Snagster (by hand from Help, or once a day when it starts) and
//! installing it: download, swap in place, start the new version.

use super::*;
use crate::i18n::{t, tf};
use crate::update::{NATIVE_LINUX, Release};
use std::sync::atomic::AtomicU32;

#[derive(Default)]
pub(crate) struct UpdateUi {
    check_rx: Option<Receiver<Result<Release, String>>>,
    /// The person asked (so "you're up to date" is worth saying).
    asked: bool,
    found: Option<Release>,
    pub check_result: Option<String>,
    pub dialog: bool,
    install_rx: Option<Receiver<Result<PathBuf, String>>>,
    progress: Option<Arc<AtomicU32>>,
    pub message: Option<String>,
    /// A check was asked for while a package system installs the updates (see `managed`).
    managed_asked: bool,
    /// Tests: act as if this package system installed Snagster.
    #[cfg(test)]
    pub test_managed: Option<&'static str>,
}

impl UpdateUi {
    pub fn checking(&self) -> bool {
        self.check_rx.is_some()
    }

    pub fn available(&self) -> Option<&Release> {
        self.found.as_ref().filter(|r| crate::update::is_newer(&r.version, env!("CARGO_PKG_VERSION")))
    }

    /// The package system that installs new versions (Flatpak, Snap), or `None` when Snagster
    /// updates itself.
    pub fn managed(&self) -> Option<&'static str> {
        #[cfg(test)]
        if self.test_managed.is_some() {
            return self.test_managed;
        }
        crate::update::managed_by()
    }

    pub fn native(&self) -> bool {
        self.managed() == Some(NATIVE_LINUX)
    }

    /// Store and sandbox installs defer to their software center.
    pub fn check(&mut self, ctx: &egui::Context, asked: bool) {
        self.check_with(ctx, asked, crate::update::latest);
    }

    fn check_with(&mut self, ctx: &egui::Context, asked: bool, latest: fn() -> Result<Release, String>) {
        if self.managed().is_some() && !(asked && self.native()) {
            self.managed_asked |= asked;
            ctx.request_repaint();
            return;
        }
        if self.check_rx.is_some() {
            return;
        }
        self.check_result = None;
        self.asked = asked;
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let worker = std::thread::Builder::new().name("snagster-update-check".into()).spawn(move || {
            let _ = tx.send(latest());
            ctx.request_repaint();
        });
        if let Err(e) = worker {
            self.check_result = asked.then(|| tf("Couldn't check for updates: {e}", &[("e", &e.to_string())]));
        } else {
            self.check_rx = Some(rx);
        }
    }
}

/// Where new versions come from when a package system installed Snagster.
pub(crate) fn managed_note(who: &str) -> String {
    tf("New versions of Snagster come through {who}. Update it there, for example in your software center.", &[("who", who)])
}

impl SnagApp {
    /// Once a day at start (unless turned off), and the answers to checks.
    pub(crate) fn poll_updates(&mut self, ctx: &egui::Context) {
        if let Some(who) = self.x.update.managed().filter(|_| !self.x.update.native()) {
            if std::mem::take(&mut self.x.update.managed_asked) {
                self.status = managed_note(who);
            }
            return;
        }
        let now = chrono::Utc::now().timestamp();
        if self.persist && !self.x.update.native() && self.settings.update_check && now - self.settings.update_checked_at > 24 * 3600 && !UI_TEST.load(Ordering::Relaxed) {
            self.settings.update_checked_at = now;
            self.x.update.check(ctx, false);
        }
        if let Some(rx) = &self.x.update.check_rx
            && let Ok(r) = rx.try_recv()
        {
            self.x.update.check_rx = None;
            let asked = self.x.update.asked;
            match r {
                Ok(rel) => {
                    let newer = crate::update::is_newer(&rel.version, env!("CARGO_PKG_VERSION"));
                    let skipped = !asked && self.settings.update_skip == rel.version;
                    if newer && !skipped {
                        self.status = tf("Snagster {v} is out.", &[("v", &rel.version)]);
                        self.x.update.dialog = true;
                    } else if asked {
                        self.status = tf("You have the newest Snagster ({v}).", &[("v", env!("CARGO_PKG_VERSION"))]);
                    }
                    self.x.update.found = Some(rel);
                }
                Err(e) => {
                    if asked {
                        self.status = tf("Couldn't check for updates: {e}", &[("e", &e)]);
                    }
                }
            }
            if asked {
                self.x.update.check_result = Some(self.status.clone());
            }
        }
        if let Some(rx) = &self.x.update.install_rx
            && let Ok(r) = rx.try_recv()
        {
            self.x.update.install_rx = None;
            self.x.update.progress = None;
            match r {
                Ok(program) => match crate::update::restart(&program) {
                    Ok(()) => {
                        self.settings.save();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(e) => self.x.update.message = Some(tf("Installed. Start Snagster again to use it ({e}).", &[("e", &e)])),
                },
                Err(e) => self.x.update.message = Some(e),
            }
        }
        if self.x.update.install_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    pub(crate) fn update_window(&mut self, ctx: &egui::Context) {
        if !self.x.update.dialog {
            return;
        }
        let Some(rel) = self.x.update.available().cloned() else {
            self.x.update.dialog = false;
            return;
        };
        let native = self.x.update.native();
        let mut open = true;
        crate::windows::own_window(ctx, crate::windows::Win { key: "update", title: t("A new Snagster"), size: vec2(480.0, 320.0), resizable: false }, &mut open, |ui| {
                ui.label(RichText::new(tf("Snagster {new} is out. You have {old}.", &[("new", &rel.version), ("old", env!("CARGO_PKG_VERSION"))])).size(15.0).strong());
                ui.add_space(6.0);
                if !rel.notes.trim().is_empty() {
                    egui::ScrollArea::vertical().max_height(if native { 140.0 } else { 200.0 }).show(ui, |ui| {
                        // The first part of the release notes, without links and markup clutter.
                        let notes: String = rel.notes.lines().filter(|l| !l.contains("](http") && !l.starts_with('|')).take(30).collect::<Vec<_>>().join("\n");
                        ui.label(RichText::new(notes).color(pal().dim));
                    });
                }
                ui.add_space(8.0);
                if let Some(p) = &self.x.update.progress {
                    let f = f32::from_bits(p.load(Ordering::Relaxed));
                    ui.add(egui::ProgressBar::new(f).show_percentage().text(t("Downloading…")));
                } else if let Some(m) = &self.x.update.message {
                    ui.label(RichText::new(m).color(pal().err));
                }
                if native {
                    ui.label(t("Download the package for your distribution, verify it against SHA256SUMS on the release page, then install it with your package manager and restart Snagster."));
                }
                ui.horizontal_wrapped(|ui| {
                    let busy = self.x.update.install_rx.is_some();
                    let can = rel.asset.is_some();
                    if native {
                        if let Some((name, url, _)) = &rel.asset {
                            ui.hyperlink_to(name, url);
                        }
                    } else if ui
                        .add_enabled(!busy && can, egui::Button::new(RichText::new(t("Update now")).strong().color(pal().on_accent)).fill(pal().accent))
                        .on_hover_text(t("Download it, put it in place of this version and start it"))
                        .clicked()
                    {
                        let progress = Arc::new(AtomicU32::new(0));
                        let (tx, rx) = channel();
                        let p2 = progress.clone();
                        let c2 = ctx.clone();
                        let rel2 = rel.clone();
                        let _ = std::thread::Builder::new().name("snagster-update".into()).spawn(move || {
                            let r = crate::update::install(&rel2, &|f| {
                                p2.store(f.to_bits(), Ordering::Relaxed);
                                c2.request_repaint();
                            });
                            let _ = tx.send(r);
                            c2.request_repaint();
                        });
                        self.x.update.progress = Some(progress);
                        self.x.update.install_rx = Some(rx);
                        self.x.update.message = None;
                    }
                    if ui.add_enabled(!busy, egui::Button::new(t("Release page"))).on_hover_text(t("See what changed on GitHub")).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&rel.page));
                    }
                    if ui.add_enabled(!busy, egui::Button::new(t("Skip this version"))).clicked() {
                        self.settings.update_skip = rel.version.clone();
                        self.x.update.dialog = false;
                    }
                    if ui.add_enabled(!busy, egui::Button::new(t("Later"))).clicked() {
                        self.x.update.dialog = false;
                    }
                });
                if rel.asset.is_none() {
                    ui.label(RichText::new(t("This release has no download for this kind of computer; get it from the release page.")).color(pal().dim));
                }
            });
        if !open {
            self.x.update.dialog = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str) -> Release {
        Release { version: version.into(), notes: String::new(), page: String::new(), asset: None, sums: None }
    }

    /// A window state whose update check has answered `r` (no network: the answer is handed in).
    fn answered(r: Result<Release, String>, asked: bool) -> SnagApp {
        let mut a = SnagApp::blank(Settings::default(), false, None);
        let (tx, rx) = channel();
        tx.send(r).unwrap();
        a.x.update.check_rx = Some(rx);
        a.x.update.asked = asked;
        assert!(a.x.update.checking());
        a.poll_updates(&egui::Context::default());
        assert!(!a.x.update.checking(), "the answer is taken");
        a
    }

    #[test]
    fn a_newer_version_opens_the_dialog() {
        let a = answered(Ok(release("999.0.0")), false);
        assert!(a.x.update.dialog);
        assert_eq!(a.x.update.available().map(|r| r.version.as_str()), Some("999.0.0"));
    }

    #[test]
    fn the_same_version_is_not_offered() {
        let a = answered(Ok(release(env!("CARGO_PKG_VERSION"))), true);
        assert!(!a.x.update.dialog);
        assert!(a.x.update.available().is_none());
        assert!(a.status.contains(env!("CARGO_PKG_VERSION")), "asked: says it's up to date");
        let quiet = answered(Ok(release("0.0.1")), false);
        assert!(!quiet.x.update.dialog);
        assert!(!quiet.status.contains("0.0.1"));
    }

    #[test]
    fn a_skipped_version_stays_quiet_unless_asked() {
        let mut a = SnagApp::blank(Settings::default(), false, None);
        a.settings.update_skip = "999.0.0".into();
        let (tx, rx) = channel();
        tx.send(Ok(release("999.0.0"))).unwrap();
        a.x.update.check_rx = Some(rx);
        a.poll_updates(&egui::Context::default());
        assert!(!a.x.update.dialog);
        // Asking by hand shows it anyway.
        let (tx, rx) = channel();
        tx.send(Ok(release("999.0.0"))).unwrap();
        a.x.update.check_rx = Some(rx);
        a.x.update.asked = true;
        a.poll_updates(&egui::Context::default());
        assert!(a.x.update.dialog);
    }

    #[test]
    fn a_failed_check_is_reported_only_when_asked() {
        let before = SnagApp::blank(Settings::default(), false, None).status;
        let quiet = answered(Err("offline".into()), false);
        assert_eq!(quiet.status, before);
        let asked = answered(Err("offline".into()), true);
        assert!(asked.status.contains("offline"));
    }

    #[test]
    fn native_linux_only_checks_on_request_and_reports_the_answer() {
        let mut a = SnagApp::blank(Settings::default(), false, None);
        a.x.update.test_managed = Some(NATIVE_LINUX);
        let ctx = egui::Context::default();
        a.x.update.check_with(&ctx, false, || panic!("unexpected daily check"));
        assert!(!a.x.update.checking());
        a.x.update.check_with(&ctx, true, || Ok(release("999.0.0")));
        assert!(a.x.update.checking());
        let start = std::time::Instant::now();
        while a.x.update.checking() {
            a.poll_updates(&ctx);
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::yield_now();
        }
        assert!(a.x.update.dialog);
        assert!(a.x.update.check_result.unwrap().contains("999.0.0"));
    }

    #[test]
    fn inside_flatpak_snagster_never_asks_github_and_says_where_updates_come_from() {
        let mut a = SnagApp::blank(Settings::default(), false, None);
        a.x.update.test_managed = Some("Flatpak");
        a.persist = true;
        a.settings.update_check = true;
        a.settings.update_checked_at = 0;
        let ctx = egui::Context::default();
        a.poll_updates(&ctx);
        assert!(!a.x.update.checking());
        assert_eq!(a.settings.update_checked_at, 0, "no daily check inside a Flatpak");
        a.x.update.check(&ctx, true);
        assert!(!a.x.update.checking(), "the button doesn't reach for GitHub either");
        a.poll_updates(&ctx);
        assert_eq!(a.status, managed_note("Flatpak"));
    }

    #[test]
    fn no_automatic_check_when_settings_are_not_kept() {
        // persist is false in tests and the button test: never reach for the network.
        let mut a = SnagApp::blank(Settings::default(), false, None);
        a.settings.update_check = true;
        a.settings.update_checked_at = 0;
        a.poll_updates(&egui::Context::default());
        assert!(!a.x.update.checking());
        assert_eq!(a.settings.update_checked_at, 0);
    }
}
