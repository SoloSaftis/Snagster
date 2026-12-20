//! Linux stills during a recording or broadcast. Do not switch tabs, show
//! the selection overlay to viewers, or disturb the recording controls.
use super::*;
use crate::video::still::Still;

#[derive(Default)]
pub(super) struct Stills {
    pub video: Still,
    pub studio: Still,
    pending: bool,
}

impl SnagApp {
    pub(super) fn capture_during_video(&mut self, action: Action) -> bool {
        if !matches!(action, Action::AllInOne | Action::Screen | Action::AllScreens) {
            return false;
        }
        let studio = studio_ui::recording(self);
        let stream = self.x.stream.snap.on_air();
        if !self.is_recording() && !studio && !stream {
            return false;
        }
        if self.stills.pending {
            return true;
        }
        // Print captures only what goes to viewers, even when the source is a
        // small crop. Never fall back to capturing a larger area on timeout.
        let next = if action != Action::AllInOne {
            None
        } else if stream {
            let Some(rx) = crate::stream::live::request_still() else {
                self.status = crate::i18n::t("Connecting…").to_string();
                return true;
            };
            Some(rx)
        } else if self.mini == Some(Mini::Video) {
            Some(self.stills.video.request())
        } else if studio {
            Some(self.stills.studio.request())
        } else {
            None // GIF has no video feed
        };
        self.stills.pending = true;
        self.jobs.spawn(move || {
            let result = match next {
                Some(rx) => rx.recv_timeout(Duration::from_secs(3)).map_err(|e| e.to_string()),
                None => {
                    let kind = if action == Action::AllScreens { CaptureKind::AllScreens } else { CaptureKind::Screen };
                    capture::grab(&kind, (0, 0)).map(|s| s.image)
                }
            };
            Box::new(move |app: &mut SnagApp, _: &egui::Context| {
                app.stills.pending = false;
                match result {
                    Ok(image) => app.keep_still(image),
                    Err(e) => app.status = crate::i18n::tf("Capture failed: {error}", &[("error", &e)]),
                }
            })
        });
        true
    }

    fn keep_still(&mut self, image: RgbaImage) {
        let (w, h) = image.dimensions();
        let name = self.next_name(crate::i18n::t("Screenshot"));
        let doc = Doc::new(image);
        let entry = Entry::new(name.clone(), doc.clone());
        let id = entry.id;
        let index = self.entries.len();
        self.entries.push(entry);
        if self.settings.after_library {
            let pixels = doc.image.clone();
            let meta = library::Meta { title: name.clone(), kind: "Screen".into(), ..Default::default() };
            self.add_to_library_for(Some(id), move || (*pixels).clone(), meta);
        }
        if self.settings.after_copy {
            self.copy_doc(doc, true);
        }
        if self.settings.after_save {
            let path = work::free_path(self.settings.next_save_path(&name), &self.saving);
            self.save_in_background(index, path);
        }
        self.status = crate::i18n::tf("Captured {width} × {height}.", &[("width", &w.to_string()), ("height", &h.to_string())]);
    }
}
