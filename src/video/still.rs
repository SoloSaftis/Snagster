//! A one-shot request for the next outgoing Linux video frame. Idle encoders
//! never duplicate a frame. A slow screenshot consumer cannot block video.
use image::RgbaImage;
use std::sync::{Arc, Mutex, mpsc};

#[derive(Clone, Default)]
pub struct Still(Arc<Mutex<Option<mpsc::SyncSender<RgbaImage>>>>);

impl Still {
    pub fn request(&self) -> mpsc::Receiver<RgbaImage> {
        let (tx, rx) = mpsc::sync_channel(1);
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
        rx
    }

    pub fn offer(&self, w: u32, h: u32, rgba: &[u8]) {
        let Some(tx) = self.0.try_lock().ok().and_then(|mut slot| slot.take()) else { return };
        if let Some(image) = RgbaImage::from_raw(w, h, rgba.to_vec()) {
            let _ = tx.try_send(image);
        }
    }
}

#[test]
fn still_is_session_local_and_consumed_once() {
    let a = Still::default();
    let b = Still::default();
    let rx = a.request();
    b.offer(1, 1, &[1; 4]);
    assert!(rx.try_recv().is_err());
    a.offer(1, 1, &[2; 4]);
    a.offer(1, 1, &[3; 4]);
    assert_eq!(rx.try_recv().unwrap().as_raw(), &[2; 4]);
    assert!(rx.try_recv().is_err());
    drop(a.request());
    a.offer(1, 1, &[4; 4]);
}
