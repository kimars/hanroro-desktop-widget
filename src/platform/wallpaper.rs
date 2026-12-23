use anyhow::Result;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
pub fn worker(raw: &str) -> Result<()> {
    let v: Value = serde_json::from_str(raw)?;
    let source = PathBuf::from(v["source"].as_str().unwrap_or(""));
    let dir = PathBuf::from(v["directory"].as_str().unwrap_or(""));
    let fit = v["fit"].as_bool().unwrap_or(false);
    let w = v["width"].as_f64().unwrap_or(1920.).clamp(1., 7680.) as u32;
    let h = v["height"].as_f64().unwrap_or(1080.).clamp(1., 7680.) as u32;
    let signature = format!("{raw}-{:?}", std::fs::metadata(&source)?.modified()?);
    let name = format!("wallpaper-rust-{:x}.png", Sha256::digest(signature));
    let out = dir.join("wallpapers").join(name);
    if !out.exists() {
        std::fs::create_dir_all(out.parent().unwrap())?;
        let photo = image::ImageReader::open(&source)?
            .with_guessed_format()?
            .decode()?;
        let photo = if fit {
            photo.resize(w, h, image::imageops::FilterType::Lanczos3)
        } else {
            photo.resize_to_fill(w, h, image::imageops::FilterType::Lanczos3)
        };
        let mut canvas = image::RgbaImage::from_pixel(w, h, image::Rgba([22, 24, 27, 255]));
        image::imageops::overlay(
            &mut canvas,
            &photo,
            ((w - photo.width()) / 2) as i64,
            ((h - photo.height()) / 2) as i64,
        );
        let factor = 1. - v["dim"].as_f64().unwrap_or(0.).clamp(0., 0.85);
        for p in canvas.pixels_mut() {
            for c in &mut p.0[..3] {
                *c = (*c as f64 * factor).round() as u8;
            }
        }
        let temp = out.with_extension("part");
        canvas.save_with_format(&temp, image::ImageFormat::Png)?;
        std::fs::rename(temp, &out)?;
    }
    super::desktop::wallpaper(
        &out,
        &dir,
        fit,
        v["screenIndex"].as_u64().unwrap_or(0) as u32,
    )?;
    let result = dir.join("wallpaper-result.json");
    let tmp = result.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec(&serde_json::json!({"path":out}))?)?;
    std::fs::rename(tmp, result)?;
    let mut cache: Vec<_> = std::fs::read_dir(dir.join("wallpapers"))?
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("wallpaper-rust-")
        })
        .collect();
    cache.sort_by_key(|e| std::cmp::Reverse(e.metadata().and_then(|m| m.modified()).ok()));
    for entry in cache.into_iter().skip(8) {
        if entry.path() != out {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(())
}
