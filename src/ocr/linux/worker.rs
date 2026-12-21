//! Keep neural weights warm in a subprocess. Only one request is in flight.
//! A missing library or a failed worker falls back to the normal CLI.
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::ffi::{CStr, c_char, c_int, c_void};

static WORKER: Mutex<Option<Child>> = Mutex::new(None);
const MAX_PIXELS: usize = 32 * 1024 * 1024;
const MAX_RESULT: usize = 16 * 1024 * 1024;

pub(super) fn read(gray: &image::GrayImage, dir: &std::path::Path) -> Option<String> {
    let w = gray.width().checked_add(16)?;
    let h = gray.height().checked_add(16)?;
    if w as usize * h as usize > MAX_PIXELS { return None; }
    let mut slot = WORKER.lock().ok()?;
    if slot.is_none() {
        *slot = Some(Command::new(std::env::current_exe().ok()?)
            .arg("--ocr-worker").env("TESSDATA_PREFIX", dir).env("OMP_THREAD_LIMIT", "2")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?);
    }
    let child = slot.as_mut()?;
    let result = (|| {
        let mut input = std::io::BufWriter::new(child.stdin.as_mut()?);
        input.write_all(&w.to_le_bytes()).ok()?;
        input.write_all(&h.to_le_bytes()).ok()?;
        let border = vec![255; w as usize * 8];
        input.write_all(&border).ok()?;
        for row in gray.as_raw().chunks_exact(gray.width() as usize) {
            input.write_all(&[255; 8]).ok()?;
            input.write_all(row).ok()?;
            input.write_all(&[255; 8]).ok()?;
        }
        input.write_all(&border).ok()?;
        input.flush().ok()?;
        let out = child.stdout.as_mut()?;
        let mut len = [0; 4];
        out.read_exact(&mut len).ok()?;
        let len = u32::from_le_bytes(len) as usize;
        if len > MAX_RESULT { return None; }
        let mut bytes = vec![0; len];
        out.read_exact(&mut bytes).ok()?;
        String::from_utf8(bytes).ok()
    })();
    if result.is_none() {
        let _ = child.kill();
        let _ = child.wait();
        *slot = None;
    }
    result
}

pub(crate) fn serve() -> Option<()> {
    type Api = *mut c_void;
    // SAFETY: signatures follow Tesseract 5 capi.h. The handle is confined to
    // this process and thread. Keep the library loaded until the handle is gone.
    unsafe {
        // OpenMP can still have worker threads parked in libgomp after
        // TessBaseAPIDelete. Keep the library mapped until process exit.
        static LIB: std::sync::OnceLock<Option<libloading::Library>> = std::sync::OnceLock::new();
        let lib = LIB.get_or_init(|| libloading::Library::new("libtesseract.so.5").ok()).as_ref()?;
        let create = lib.get::<unsafe extern "C" fn() -> Api>(b"TessBaseAPICreate").ok()?;
        let init = lib.get::<unsafe extern "C" fn(Api, *const c_char, *const c_char) -> c_int>(b"TessBaseAPIInit3").ok()?;
        let mode = lib.get::<unsafe extern "C" fn(Api, c_int)>(b"TessBaseAPISetPageSegMode").ok()?;
        let image = lib.get::<unsafe extern "C" fn(Api, *const u8, c_int, c_int, c_int, c_int)>(b"TessBaseAPISetImage").ok()?;
        let tsv = lib.get::<unsafe extern "C" fn(Api, c_int) -> *mut c_char>(b"TessBaseAPIGetTsvText").ok()?;
        let free = lib.get::<unsafe extern "C" fn(*mut c_char)>(b"TessDeleteText").ok()?;
        let clear = lib.get::<unsafe extern "C" fn(Api)>(b"TessBaseAPIClear").ok()?;
        let delete = lib.get::<unsafe extern "C" fn(Api)>(b"TessBaseAPIDelete").ok()?;
        let api = create();
        if api.is_null() { return None; }
        let run = (|| {
            if init(api, std::ptr::null(), c"nor+eng".as_ptr()) != 0 { return None; }
            mode(api, 6);
            let mut input = std::io::stdin().lock();
            let mut out = std::io::stdout().lock();
            let mut size = [0; 4];
            while input.read_exact(&mut size).is_ok() {
                let w = u32::from_le_bytes(size) as usize;
                input.read_exact(&mut size).ok()?;
                let h = u32::from_le_bytes(size) as usize;
                let n = w.checked_mul(h)?;
                if w < 17 || h < 17 || n > MAX_PIXELS { return None; }
                let mut pixels = vec![0; n];
                input.read_exact(&mut pixels).ok()?;
                image(api, pixels.as_ptr(), w as c_int, h as c_int, 1, w as c_int);
                let text = tsv(api, 0);
                if text.is_null() { return None; }
                let bytes = CStr::from_ptr(text).to_bytes();
                let sent = bytes.len() <= MAX_RESULT
                    && out.write_all(&(bytes.len() as u32).to_le_bytes()).is_ok()
                    && out.write_all(bytes).is_ok();
                free(text);
                clear(api);
                if !sent { return None; }
                out.flush().ok()?;
            }
            Some(())
        })();
        delete(api);
        run
    }
}
