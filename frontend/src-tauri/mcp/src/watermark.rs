use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use image::{ImageBuffer, ImageFormat, Rgba};
use std::io::Cursor;
use std::path::PathBuf;

fn find_unicode_font() -> Option<Vec<u8>> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(custom) = std::env::var("PUFFERFISH_PDF_FONT") {
        candidates.push(PathBuf::from(custom));
    }

    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
        let fonts = PathBuf::from(windir).join("Fonts");
        candidates.push(fonts.join("segoeui.ttf"));
        candidates.push(fonts.join("segoeuib.ttf"));
        candidates.push(fonts.join("arial.ttf"));
        candidates.push(fonts.join("arialbd.ttf"));
        candidates.push(fonts.join("tahoma.ttf"));
        candidates.push(fonts.join("calibri.ttf"));
    }

    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from(
            "/System/Library/Fonts/Supplemental/Arial.ttf",
        ));
        candidates.push(PathBuf::from("/Library/Fonts/Arial.ttf"));
    }

    #[cfg(target_os = "linux")]
    {
        candidates.push(PathBuf::from(
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ));
        candidates.push(PathBuf::from(
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ));
        candidates.push(PathBuf::from(
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        ));
        candidates.push(PathBuf::from(
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        ));
        candidates.push(PathBuf::from("/mnt/c/Windows/Fonts/segoeui.ttf"));
        candidates.push(PathBuf::from("/mnt/c/Windows/Fonts/arial.ttf"));
        candidates.push(PathBuf::from("/mnt/c/Windows/Fonts/tahoma.ttf"));
    }

    for path in candidates {
        if !path.is_file() {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&path) {
            return Some(bytes);
        }
    }
    None
}

fn parse_hex_color(hex: &str) -> (u8, u8, u8) {
    let cleaned = hex.trim().trim_start_matches('#');
    if cleaned.len() == 6 {
        let r = u8::from_str_radix(&cleaned[0..2], 16).unwrap_or(100);
        let g = u8::from_str_radix(&cleaned[2..4], 16).unwrap_or(116);
        let b = u8::from_str_radix(&cleaned[4..6], 16).unwrap_or(139);
        return (r, g, b);
    }
    if cleaned.len() == 3 {
        let expand =
            |slice: &str| -> u8 { u8::from_str_radix(slice, 16).map(|v| v * 17).unwrap_or(100) };
        return (
            expand(&cleaned[0..1]),
            expand(&cleaned[1..2]),
            expand(&cleaned[2..3]),
        );
    }
    (100, 116, 139)
}

/// Renders UTF-8 text (including Vietnamese diacritics) onto a transparent 2x-DPI PNG
/// so the PDF engine embeds it via `watermarkType=image` with zero font/encoding corruption.
pub fn render_vietnamese_watermark_png(
    text: &str,
    color_hex: &str,
    font_size: f32,
) -> Option<Vec<u8>> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }

    let font_bytes = find_unicode_font()?;
    let font = FontArc::try_from_vec(font_bytes).ok()?;
    let (r, g, b) = parse_hex_color(color_hex);

    // 2x supersampling scale for crisp vector-like watermark edges in PDF.
    let px_size = (font_size.clamp(12.0, 140.0)) * 2.0;
    let scale = PxScale::from(px_size);
    let scaled_font = font.as_scaled(scale);

    let lines: Vec<&str> = trimmed.lines().collect();
    let ascent = scaled_font.ascent();
    let descent = scaled_font.descent();
    let line_height = (ascent - descent + scaled_font.line_gap()).max(px_size * 1.15);

    let mut line_glyphs = Vec::with_capacity(lines.len());
    let mut max_width: f32 = 0.0;

    for (line_idx, line) in lines.iter().enumerate() {
        let mut cursor_x = 0.0f32;
        let baseline_y = ascent + (line_idx as f32) * line_height;
        let mut prev_id = None;
        let mut glyphs = Vec::new();

        for ch in line.chars() {
            let gid = scaled_font.glyph_id(ch);
            if let Some(prev) = prev_id {
                cursor_x += scaled_font.kern(prev, gid);
            }
            let glyph = gid.with_scale_and_position(scale, ab_glyph::point(cursor_x, baseline_y));
            cursor_x += scaled_font.h_advance(gid);
            prev_id = Some(gid);
            glyphs.push(glyph);
        }

        if cursor_x > max_width {
            max_width = cursor_x;
        }
        line_glyphs.push(glyphs);
    }

    let pad_x = (px_size * 0.45).ceil() as u32;
    let pad_y = (px_size * 0.35).ceil() as u32;
    let width = (max_width.ceil() as u32).saturating_add(pad_x * 2).max(32);
    let height = ((lines.len() as f32 * line_height).ceil() as u32)
        .saturating_add(pad_y * 2)
        .max(32);

    let mut canvas: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_pixel(width, height, Rgba([0, 0, 0, 0]));

    for glyphs in line_glyphs {
        for glyph in glyphs {
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, coverage| {
                    let px = bounds.min.x as i32 + gx as i32 + pad_x as i32;
                    let py = bounds.min.y as i32 + gy as i32 + pad_y as i32;
                    if px >= 0 && py >= 0 && (px as u32) < width && (py as u32) < height {
                        let alpha = (coverage.clamp(0.0, 1.0) * 255.0).round() as u8;
                        if alpha > 0 {
                            let existing = canvas.get_pixel_mut(px as u32, py as u32);
                            let blended_a = existing[3].max(alpha);
                            *existing = Rgba([r, g, b, blended_a]);
                        }
                    }
                });
            }
        }
    }

    let mut out = Cursor::new(Vec::new());
    canvas.write_to(&mut out, ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::parse_hex_color;

    #[test]
    fn parses_hex_colors_safely() {
        assert_eq!(parse_hex_color("#10b981"), (16, 185, 129));
        assert_eq!(parse_hex_color("f24c52"), (242, 76, 82));
        assert_eq!(parse_hex_color("#fff"), (255, 255, 255));
        assert_eq!(parse_hex_color("invalid"), (100, 116, 139));
    }
}
