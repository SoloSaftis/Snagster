//! Native Linux and Flatpak use local Tesseract. Keep the pixels off disk.
mod worker;
pub(crate) use worker::serve;
use super::{Line, Word};
use eframe::egui::{Rect, pos2};
use image::RgbaImage;
use std::io::Write;
use std::process::{Command, Stdio};

// Keep small fonts legible without multiplying the memory cost of a full screen.
fn selection_scale(w: u32, h: u32) -> u32 {
    match u64::from(w) * u64::from(h) {
        0..=500_000 if w <= 2048 && h <= 2048 => 3,
        _ if w <= 2048 && h <= 1024 => 2,
        _ => 1,
    }
}

fn engine() -> Result<(Command, &'static str), String> {
    let mut cmd = Command::new("tesseract");
    // The native packages ship the same compact LSTM models as the Flatpak.
    // Portable installations may supply a different language directory.
    if std::env::var_os("TESSDATA_PREFIX").is_none()
        && let Ok(exe) = std::env::current_exe()
        && let Some(prefix) = exe.parent().and_then(std::path::Path::parent)
    {
        let dir = prefix.join("share/snagster/tessdata");
        if dir.join("eng.traineddata").is_file() && dir.join("nor.traineddata").is_file() {
            cmd.env("TESSDATA_PREFIX", dir);
            return Ok((cmd, "nor+eng"));
        }
    }
    let languages = Command::new("tesseract").arg("--list-langs").output()
        .map_err(|_| "Install Tesseract and English language data to use Grab Text.")?;
    let available = String::from_utf8_lossy(&languages.stdout);
    let has = |name: &str| available.lines().any(|l| l.trim() == name);
    let lang = match (has("eng"), has("nor")) {
        (true, true) => "nor+eng",
        (true, false) => "eng",
        (false, true) => "nor",
        _ => return Err("Install Tesseract English or Norwegian language data to use Grab Text.".into()),
    };
    Ok((cmd, lang))
}

pub(super) fn available() -> bool {
    engine().is_ok_and(|(mut command, _)| {
        command.arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    })
}

#[test]
fn scaling_is_bounded_for_large_selections() {
    assert_eq!(selection_scale(640, 80), 3);
    assert_eq!(selection_scale(900, 400), 3);
    assert_eq!(selection_scale(1280, 720), 2);
    assert_eq!(selection_scale(3840, 2160), 1);
    assert_eq!(selection_scale(u32::MAX, 1), 1);
}

// Low-contrast labels can disappear next to the white OCR margin. Normalize
// before resampling, leaving near-flat noise and ordinary screenshots alone.
fn stretch_label(gray: &mut image::GrayImage) {
    let (lo, hi) = gray.as_raw().iter().fold((255u8, 0u8), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let range = u16::from(hi.saturating_sub(lo));
    if (12..=128).contains(&range) {
        for pixel in gray.pixels_mut() {
            pixel[0] = ((u16::from(pixel[0] - lo) * 255 + range / 2) / range) as u8;
        }
    }
}

#[test]
fn dim_labels_recover_contrast_without_amplifying_blank_areas() {
    for (input, expected) in [
        ([20, 40, 60], [0, 128, 255]),
        ([200, 220, 240], [0, 128, 255]),
        ([18, 19, 21], [18, 19, 21]),
        ([33, 33, 33], [33, 33, 33]),
        ([5, 20, 238], [5, 20, 238]),
    ] {
        let mut gray = image::GrayImage::from_raw(3, 1, input.to_vec()).unwrap();
        stretch_label(&mut gray);
        assert_eq!(gray.into_raw(), expected);
    }
}

pub(super) fn recognize(img: &RgbaImage) -> Result<Vec<Line>, String> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err("Select a non-empty area to read.".into());
    }
    let (mut engine, lang) = engine()?;
    let scale = selection_scale(w, h);
    let mut gray = image::imageops::grayscale(img);
    stretch_label(&mut gray);
    if scale > 1 {
        gray = image::imageops::resize(&gray, w * scale, h * scale, image::imageops::FilterType::CatmullRom);
    }
    // A cropped label may have no margin. Give the recognizer a light border.
    let dark = gray.as_raw().iter().filter(|&&v| v < 128).count() > gray.as_raw().len() / 2;
    if dark {
        image::imageops::invert(&mut gray);
    }
    if let Some((_, Some(path))) = engine.get_envs().find(|(key, _)| *key == "TESSDATA_PREFIX")
        && let Some(tsv) = worker::read(&gray, std::path::Path::new(path))
    {
        return Ok(lines(&tsv, w, h, scale));
    }
    let mut child = engine
        .args(["stdin", "stdout", "-l", lang, "--oem", "1", "--psm", "6", "-c", "tessedit_create_tsv=1"])
        .env("OMP_THREAD_LIMIT", "2")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|e| format!("Could not start Tesseract: {e}"))?;
    let result = (|| -> std::io::Result<()> {
        let mut input = std::io::BufWriter::new(child.stdin.take().unwrap());
        let width = gray.width() as usize + 16;
        write!(input, "P5\n{width} {}\n255\n", gray.height() + 16)?;
        let border = vec![255; width * 8];
        input.write_all(&border)?;
        for row in gray.as_raw().chunks_exact(width - 16) {
            input.write_all(&[255; 8])?;
            input.write_all(row)?;
            input.write_all(&[255; 8])?;
        }
        input.write_all(&border)?;
        input.flush()
    })();
    let output = child.wait_with_output().map_err(|e| format!("Reading text failed: {e}"))?;
    if !output.status.success() || result.is_err() {
        return Err("Tesseract could not read the selection. Check its language data.".into());
    }
    Ok(lines(&String::from_utf8_lossy(&output.stdout), w, h, scale))
}

fn lines(tsv: &str, w: u32, h: u32, scale: u32) -> Vec<Line> {
    let mut out = Vec::<Line>::new();
    let mut group = None;
    for row in tsv.lines() {
        let fields: Vec<_> = row.splitn(12, '\t').collect();
        if fields.len() != 12 || fields[0] != "5" || fields[11].trim().is_empty() {
            continue;
        }
        let [Ok(x), Ok(y), Ok(width), Ok(height)] = [6usize, 7, 8, 9].map(|i| fields[i].parse::<u32>()) else { continue };
        let point = |a: u32, b: u32| pos2(
            (a.saturating_sub(8) as f32 / scale as f32).min(w as f32),
            (b.saturating_sub(8) as f32 / scale as f32).min(h as f32),
        );
        let rect = Rect::from_min_max(point(x, y), point(x.saturating_add(width), y.saturating_add(height)));
        if !rect.is_positive() { continue; }
        let key = [fields[1], fields[2], fields[3], fields[4]];
        if group != Some(key) {
            group = Some(key);
            out.push(Line { text: String::new(), words: vec![] });
        }
        let line = out.last_mut().unwrap();
        let text = fields[11].trim();
        if !line.words.is_empty() { line.text.push(' '); }
        line.text.push_str(text);
        line.words.push(Word { text: text.into(), rect });
    }
    out
}

#[test]
fn boxes_map_back_to_the_original_selection() {
    let data = "5\t1\t1\t1\t1\t1\t12\t14\t20\t10\t99\tHello\n5\t1\t1\t1\t1\t2\t36\t14\t24\t10\t88\tÅse\n5\t1\t1\t2\t1\t1\t0\t30\t250\t55\t95\tNext";
    let result = lines(data, 50, 30, 2);
    assert_eq!(super::plain_text(&result), "Hello Åse\nNext");
    assert_eq!(result[0].words[0].rect, Rect::from_min_max(pos2(2., 3.), pos2(12., 8.)));
    assert_eq!(result[1].rect().max, pos2(50., 30.));
    assert!(lines("bad input", 5, 5, 1).is_empty());
}
