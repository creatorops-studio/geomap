//! PNG encoding of a tiny-skia pixmap.

/// Encode a pixmap as PNG bytes (RGBA8).
pub fn pixmap_to_png(pixmap: &tiny_skia::Pixmap) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, pixmap.width(), pixmap.height());
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc
            .write_header()
            .map_err(|e| format!("PNG header failed: {e}"))?;
        writer
            .write_image_data(pixmap.data())
            .map_err(|e| format!("PNG write failed: {e}"))?;
    }
    Ok(out)
}
