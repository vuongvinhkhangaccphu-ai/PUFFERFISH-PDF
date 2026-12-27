use crate::engine::{normalize_host_path, EngineClient};
use crate::watermark::render_vietnamese_watermark_png;
use reqwest::blocking::multipart::{Form, Part};
use serde_json::{json, Value};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "get_engine_status",
            "description": "Check PufferFish PDF engine and desktop app bridge status (whether desktop app is running, active port, resource directory, and executable path).",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "inspect_pdf",
            "description": "Inspect a local PDF file: page count, PDF version, file size, document metadata (title, author, subject, keywords, dates), security/encryption info, and optional page dimensions.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the local PDF file." },
                    "include_dimensions": { "type": "boolean", "description": "Include width/height of every page (default: false)." }
                },
                "required": ["input_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "extract_text",
            "description": "Extract UTF-8 text from a local PDF file (pure offline PDFBox extractor). Optionally save the extracted text to a .txt file.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the local PDF file." },
                    "output_path": { "type": "string", "description": "Optional path to write the extracted UTF-8 text file." },
                    "max_chars": { "type": "integer", "description": "Maximum characters to return inline in the response (default: 24000)." }
                },
                "required": ["input_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "merge_pdfs",
            "description": "Merge multiple local PDF files (or all .pdf files inside a directory, sorted alphabetically) into one output PDF.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_paths": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Ordered list of PDF file paths to merge."
                    },
                    "input_dir": {
                        "type": "string",
                        "description": "Alternative to input_paths: merge all .pdf files in this directory sorted by filename."
                    },
                    "output_path": { "type": "string", "description": "Destination path for the merged PDF." },
                    "generate_toc": { "type": "boolean", "description": "Generate table of contents bookmarks from filenames (default: false)." }
                },
                "required": ["output_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "extract_or_rearrange_pages",
            "description": "Extract specific pages/ranges (e.g. '1-3,7,10-12') or reorder pages into a new PDF, or apply a preset custom_mode (REVERSE_ORDER, REMOVE_FIRST, REMOVE_LAST, REMOVE_FIRST_AND_LAST, DUPLEX_SORT, BOOKLET_SORT).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "page_numbers": { "type": "string", "description": "Page numbers/ranges in desired order, e.g. '1-5,9' or '3,1,2'." },
                    "custom_mode": { "type": "string", "description": "Optional preset mode: CUSTOM, REVERSE_ORDER, REMOVE_FIRST, REMOVE_LAST, REMOVE_FIRST_AND_LAST, DUPLEX_SORT, BOOKLET_SORT." },
                    "output_path": { "type": "string", "description": "Destination PDF path (defaults to <name>_trich.pdf)." }
                },
                "required": ["input_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "split_pdf",
            "description": "Split a PDF into multiple separate PDF files at given page numbers (or 'all' for 1 file per page) and extract them into output_dir.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "page_numbers": { "type": "string", "description": "Split points (e.g. '3,6') or 'all' to split every page." },
                    "output_dir": { "type": "string", "description": "Directory to write the resulting split PDF files." }
                },
                "required": ["input_path", "page_numbers", "output_dir"],
                "additionalProperties": false
            }
        },
        {
            "name": "remove_pages",
            "description": "Delete specified pages or page ranges (e.g. '2,4-6') from a PDF.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "page_numbers": { "type": "string", "description": "Comma-separated page numbers or ranges to delete, e.g. '1,4-6'." },
                    "output_path": { "type": "string", "description": "Destination PDF path (defaults to <name>_xoa_trang.pdf)." }
                },
                "required": ["input_path", "page_numbers"],
                "additionalProperties": false
            }
        },
        {
            "name": "rotate_pdf",
            "description": "Rotate all pages of a PDF by 90, 180, 270, or -90 degrees.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "angle": { "type": "integer", "enum": [90, 180, 270, -90], "description": "Clockwise rotation angle in degrees." },
                    "output_path": { "type": "string", "description": "Destination PDF path (defaults to <name>_xoay.pdf)." }
                },
                "required": ["input_path", "angle"],
                "additionalProperties": false
            }
        },
        {
            "name": "compress_pdf",
            "description": "Compress/optimize a PDF file to reduce file size. Supports optimize_level (1-9) or expected_output_size (e.g. '5MB', '800KB'), grayscale, and linearization.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "output_path": { "type": "string", "description": "Destination PDF path (defaults to <name>_nen.pdf)." },
                    "optimize_level": { "type": "integer", "minimum": 1, "maximum": 9, "description": "Compression level 1 (light) to 9 (maximum), default 3." },
                    "expected_output_size": { "type": "string", "description": "Optional target size like '5MB' or '1200KB'." },
                    "grayscale": { "type": "boolean", "description": "Convert pages to grayscale for smaller size (default: false)." },
                    "linearize": { "type": "boolean", "description": "Fast web view linearization (default: true)." }
                },
                "required": ["input_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "remove_blank_pages",
            "description": "Automatically detect and remove blank/near-blank pages from a scanned or exported PDF.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "output_path": { "type": "string", "description": "Destination PDF path (defaults to <name>_bo_trang_trong.pdf)." },
                    "threshold": { "type": "integer", "description": "Blank detection pixel threshold 0-255 (default: 10)." },
                    "white_percent": { "type": "number", "description": "Minimum white percentage to treat a page as blank (default: 99.9)." }
                },
                "required": ["input_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "add_watermark",
            "description": "Stamp a Vietnamese-safe UTF-8 text watermark (rendered as high-DPI transparent PNG so Vietnamese diacritics never break) or an image watermark onto every page of a PDF.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "output_path": { "type": "string", "description": "Destination PDF path (defaults to <name>_watermark.pdf)." },
                    "text": { "type": "string", "description": "Watermark text (supports full Vietnamese Unicode)." },
                    "image_path": { "type": "string", "description": "Optional PNG/JPG image path instead of text watermark." },
                    "color": { "type": "string", "description": "Hex color for text watermark, e.g. '#64748b' or '#ef4444' (default: '#64748b')." },
                    "font_size": { "type": "number", "description": "Text font size in points (default: 42)." },
                    "opacity": { "type": "number", "description": "Watermark opacity from 0.05 to 1.0 (default: 0.28)." },
                    "rotation": { "type": "number", "description": "Rotation angle in degrees (default: 45)." },
                    "width_spacer": { "type": "integer", "description": "Horizontal spacing between tiled watermarks (default: 90)." },
                    "height_spacer": { "type": "integer", "description": "Vertical spacing between tiled watermarks (default: 90)." }
                },
                "required": ["input_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "add_page_numbers",
            "description": "Add page numbers to a PDF (supports custom template like 'Trang {n}/{total}').",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "output_path": { "type": "string", "description": "Destination PDF path (defaults to <name>_sotrang.pdf)." },
                    "custom_text": { "type": "string", "description": "Page number template, e.g. '{n} / {total}' or 'Trang {n}/{total}' (default: '{n} / {total}')." },
                    "position": { "type": "integer", "minimum": 1, "maximum": 9, "description": "Grid position 1-9 (1=top-left, 2=top-center, 3=top-right, 7=bottom-left, 8=bottom-center, 9=bottom-right; default: 8)." },
                    "font_size": { "type": "number", "description": "Font size (default: 12)." },
                    "starting_number": { "type": "integer", "description": "Starting page number (default: 1)." },
                    "pages_to_number": { "type": "string", "description": "Pages to number, e.g. 'all' or '2-10' (default: 'all')." },
                    "custom_margin": { "type": "string", "enum": ["small", "medium", "large", "x-large"], "description": "Margin size (default: 'medium')." }
                },
                "required": ["input_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "protect_pdf",
            "description": "Encrypt a PDF with a password and optional permission restrictions.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "output_path": { "type": "string", "description": "Destination PDF path (defaults to <name>_baomat.pdf)." },
                    "password": { "type": "string", "description": "User password required to open the PDF." },
                    "owner_password": { "type": "string", "description": "Optional owner password for permissions (defaults to user password)." },
                    "key_length": { "type": "integer", "enum": [40, 128, 256], "description": "Encryption key length in bits (default: 256)." },
                    "prevent_printing": { "type": "boolean", "description": "Disallow printing (default: false)." },
                    "prevent_modify": { "type": "boolean", "description": "Disallow modifying content (default: false)." },
                    "prevent_extract_content": { "type": "boolean", "description": "Disallow copying text/images (default: false)." }
                },
                "required": ["input_path", "password"],
                "additionalProperties": false
            }
        },
        {
            "name": "unlock_pdf",
            "description": "Remove password protection from an encrypted PDF when you know its password.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the encrypted PDF." },
                    "password": { "type": "string", "description": "Password to unlock the PDF." },
                    "output_path": { "type": "string", "description": "Destination PDF path (defaults to <name>_mokhoa.pdf)." }
                },
                "required": ["input_path", "password"],
                "additionalProperties": false
            }
        },
        {
            "name": "update_metadata",
            "description": "Update PDF document metadata fields (title, author, subject, keywords, creator).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "output_path": { "type": "string", "description": "Destination PDF path (defaults to <name>_metadata.pdf)." },
                    "title": { "type": "string" },
                    "author": { "type": "string" },
                    "subject": { "type": "string" },
                    "keywords": { "type": "string" },
                    "creator": { "type": "string" },
                    "delete_all": { "type": "boolean", "description": "Strip all existing metadata before writing new fields (default: false)." }
                },
                "required": ["input_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "convert_pdf_to_images",
            "description": "Render PDF pages to PNG, JPG, or WEBP images and save them into output_dir.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "output_dir": { "type": "string", "description": "Directory where rendered images will be written." },
                    "image_format": { "type": "string", "enum": ["png", "jpg", "jpeg", "webp"], "description": "Image format (default: 'png')." },
                    "dpi": { "type": "integer", "description": "Render DPI, e.g. 150 or 300 (default: 150)." },
                    "page_numbers": { "type": "string", "description": "Pages to render, e.g. 'all' or '1-3' (default: 'all')." },
                    "color_type": { "type": "string", "enum": ["color", "greyscale", "blackwhite"], "description": "Color mode (default: 'color')." }
                },
                "required": ["input_path", "output_dir"],
                "additionalProperties": false
            }
        },
        {
            "name": "convert_images_to_pdf",
            "description": "Combine one or more local image files (PNG, JPG, WEBP) into a single PDF.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_paths": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Ordered list of image file paths."
                    },
                    "output_path": { "type": "string", "description": "Destination PDF path." },
                    "fit_option": { "type": "string", "enum": ["fitDocumentToImage", "fillPage", "maintainAspectRatio"], "description": "Page fitting behavior (default: 'fitDocumentToImage')." },
                    "auto_rotate": { "type": "boolean", "description": "Auto-rotate pages to match image orientation (default: true)." }
                },
                "required": ["input_paths", "output_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "convert_pdf_to_word",
            "description": "Convert a local PDF file to Word (.docx or .odt) with anti-page-jump layout modes: 'exact' (default — exact 1:1 page frames + graphic/table/math background, zero page jumps), 'word_com' (uses local Microsoft Word on Windows for best reflowable layout), 'flow' (fast standard Java reflow), or 'exact_image' (220 DPI pixel-locked pages).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to the source PDF." },
                    "output_path": { "type": "string", "description": "Destination .docx or .odt path (defaults to <name>.docx)." },
                    "output_format": { "type": "string", "enum": ["docx", "odt"], "description": "Output Word format (default: 'docx')." },
                    "layout_mode": { "type": "string", "enum": ["exact", "word_com", "flow", "exact_image"], "description": "Layout preservation mode for DOCX (default: 'exact')." }
                },
                "required": ["input_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "convert_markdown_to_pdf",
            "description": "Convert a local Markdown (.md) file or ZIP bundle (Markdown + images) into a formatted PDF.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Absolute path to a .md or .zip file." },
                    "output_path": { "type": "string", "description": "Destination PDF path (defaults to <name>.pdf)." }
                },
                "required": ["input_path"],
                "additionalProperties": false
            }
        },
        {
            "name": "open_in_pufferfish_pdf",
            "description": "Open one or more local PDF files directly in the PufferFish PDF desktop window (brings the running app to front via live bridge, or launches PufferFish-PDF.exe if closed).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "paths": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "List of local PDF file paths to open in PufferFish PDF."
                    }
                },
                "required": ["paths"],
                "additionalProperties": false
            }
        }
    ])
}

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Missing required string argument '{}'", key))
}

fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn opt_bool(args: &Value, key: &str, default: bool) -> bool {
    args.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

fn opt_i64(args: &Value, key: &str, default: i64) -> i64 {
    args.get(key).and_then(|v| v.as_i64()).unwrap_or(default)
}

fn opt_f64(args: &Value, key: &str, default: f64) -> f64 {
    args.get(key).and_then(|v| v.as_f64()).unwrap_or(default)
}

fn file_part(path: &str, mime: &str) -> Result<Part, String> {
    let p = normalize_host_path(path);
    if !p.is_file() {
        return Err(format!("File not found: {}", path));
    }
    let bytes = std::fs::read(&p).map_err(|e| format!("Failed to read '{}': {}", path, e))?;
    let file_name = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("input.pdf")
        .to_string();
    Part::bytes(bytes)
        .file_name(file_name)
        .mime_str(mime)
        .map_err(|e| format!("Invalid mime type '{}': {}", mime, e))
}

fn mime_for_image(path: &str) -> &'static str {
    match Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "application/octet-stream",
    }
}

fn default_output_pdf(input_path: &str, suffix: &str) -> PathBuf {
    let p = normalize_host_path(input_path);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
    let parent = p.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!("{}{}.pdf", stem, suffix))
}

fn resolve_output_path(args: &Value, input_path: &str, suffix: &str) -> PathBuf {
    match opt_str(args, "output_path") {
        Some(custom) => normalize_host_path(custom),
        None => default_output_pdf(input_path, suffix),
    }
}

fn write_output_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory '{}': {}", parent.display(), e))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("Failed to write '{}': {}", path.display(), e))
}

fn unpack_zip_or_single_file(
    bytes: &[u8],
    content_type: Option<&str>,
    output_dir: &Path,
    fallback_name: &str,
) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(output_dir).map_err(|e| {
        format!(
            "Failed to create output directory '{}': {}",
            output_dir.display(),
            e
        )
    })?;

    let looks_zip = bytes.starts_with(b"PK\x03\x04")
        || content_type
            .map(|ct| ct.to_ascii_lowercase().contains("zip"))
            .unwrap_or(false);

    if looks_zip {
        let mut archive = ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| format!("Failed to read ZIP output from PDF engine: {}", e))?;
        let mut created = Vec::new();
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("Failed reading ZIP entry {}: {}", i, e))?;
            if entry.is_dir() {
                continue;
            }
            let Some(safe_rel) = entry.enclosed_name() else {
                continue;
            };
            let dest = output_dir.join(safe_rel);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating subdir '{}': {}", parent.display(), e))?;
            }
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("Failed extracting ZIP entry: {}", e))?;
            std::fs::write(&dest, &buf)
                .map_err(|e| format!("Failed writing '{}': {}", dest.display(), e))?;
            created.push(dest.to_string_lossy().to_string());
        }
        return Ok(created);
    }

    let dest = output_dir.join(fallback_name);
    write_output_file(&dest, bytes)?;
    Ok(vec![dest.to_string_lossy().to_string()])
}

pub fn dispatch_tool(engine: &mut EngineClient, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "get_engine_status" => {
            let status = engine.status();
            serde_json::to_value(status).map_err(|e| e.to_string())
        }

        "inspect_pdf" => {
            let input_path = req_str(args, "input_path")?;
            let include_dimensions = opt_bool(args, "include_dimensions", false);

            let basic = engine.post_multipart_json(
                "/api/v1/analysis/basic-info",
                Form::new().part("fileInput", file_part(input_path, "application/pdf")?),
            )?;
            let properties = engine.post_multipart_json(
                "/api/v1/analysis/document-properties",
                Form::new().part("fileInput", file_part(input_path, "application/pdf")?),
            )?;
            let security = engine.post_multipart_json(
                "/api/v1/analysis/security-info",
                Form::new().part("fileInput", file_part(input_path, "application/pdf")?),
            )?;

            let mut out = json!({
                "input_path": input_path,
                "basic_info": basic,
                "properties": properties,
                "security": security,
            });
            if include_dimensions {
                let dims = engine.post_multipart_json(
                    "/api/v1/analysis/page-dimensions",
                    Form::new().part("fileInput", file_part(input_path, "application/pdf")?),
                )?;
                out["page_dimensions"] = dims;
            }
            Ok(out)
        }

        "extract_text" => {
            let input_path = req_str(args, "input_path")?;
            let max_chars = opt_i64(args, "max_chars", 24_000).max(200) as usize;
            let form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("outputFormat", "txt");
            let (bytes, _) = engine.post_multipart_bytes("/api/v1/convert/pdf/text", form)?;
            let text = String::from_utf8_lossy(&bytes).to_string();

            if let Some(out_path) = opt_str(args, "output_path") {
                let normalized = normalize_host_path(out_path);
                write_output_file(&normalized, text.as_bytes())?;
            }

            let total_chars = text.chars().count();
            let truncated = total_chars > max_chars;
            let preview: String = text.chars().take(max_chars).collect();
            Ok(json!({
                "input_path": input_path,
                "output_path": opt_str(args, "output_path"),
                "total_chars": total_chars,
                "truncated": truncated,
                "text": preview
            }))
        }

        "merge_pdfs" => {
            let output_path = normalize_host_path(req_str(args, "output_path")?);
            let generate_toc = opt_bool(args, "generate_toc", false);

            let mut files: Vec<String> = Vec::new();
            if let Some(arr) = args.get("input_paths").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        files.push(s.to_string());
                    }
                }
            } else if let Some(dir) = opt_str(args, "input_dir") {
                let dir_path = normalize_host_path(dir);
                let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir_path)
                    .map_err(|e| format!("Failed reading directory '{}': {}", dir, e))?
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.is_file()
                            && p.extension()
                                .and_then(|ext| ext.to_str())
                                .map(|ext| ext.eq_ignore_ascii_case("pdf"))
                                .unwrap_or(false)
                    })
                    .collect();
                entries.sort();
                files = entries
                    .into_iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
            }

            if files.len() < 2 {
                return Err(
                    "merge_pdfs requires at least 2 PDF files (via input_paths or input_dir)"
                        .to_string(),
                );
            }

            let mut form = Form::new();
            let mut client_ids = Vec::with_capacity(files.len());
            for (idx, path) in files.iter().enumerate() {
                form = form.part("fileInput", file_part(path, "application/pdf")?);
                let fname = Path::new(path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("doc.pdf");
                client_ids.push(format!("{}-{}", idx, fname));
            }
            form = form
                .text("sortType", "orderProvided")
                .text("removeCertSign", "false")
                .text("generateToc", generate_toc.to_string())
                .text(
                    "clientFileIds",
                    serde_json::to_string(&client_ids).unwrap_or_else(|_| "[]".to_string()),
                );

            let (bytes, _) = engine.post_multipart_bytes("/api/v1/general/merge-pdfs", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "merged_count": files.len(),
                "inputs": files,
                "output_path": output_path.to_string_lossy(),
                "output_bytes": bytes.len()
            }))
        }

        "extract_or_rearrange_pages" => {
            let input_path = req_str(args, "input_path")?;
            let page_numbers = opt_str(args, "page_numbers").unwrap_or("all");
            let custom_mode = opt_str(args, "custom_mode").unwrap_or("CUSTOM");
            let output_path = resolve_output_path(args, input_path, "_trich");

            let form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("pageNumbers", page_numbers.to_string())
                .text("customMode", custom_mode.to_string());
            let (bytes, _) =
                engine.post_multipart_bytes("/api/v1/general/rearrange-pages", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "input_path": input_path,
                "page_numbers": page_numbers,
                "custom_mode": custom_mode,
                "output_path": output_path.to_string_lossy(),
                "output_bytes": bytes.len()
            }))
        }

        "split_pdf" => {
            let input_path = req_str(args, "input_path")?;
            let page_numbers = req_str(args, "page_numbers")?;
            let output_dir = normalize_host_path(req_str(args, "output_dir")?);

            let form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("pageNumbers", page_numbers.to_string());
            let (bytes, content_type) =
                engine.post_multipart_bytes("/api/v1/general/split-pages", form)?;
            let stem = Path::new(input_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("split");
            let created = unpack_zip_or_single_file(
                &bytes,
                content_type.as_deref(),
                &output_dir,
                &format!("{}_split.pdf", stem),
            )?;
            Ok(json!({
                "input_path": input_path,
                "output_dir": output_dir.to_string_lossy(),
                "created_count": created.len(),
                "files": created
            }))
        }

        "remove_pages" => {
            let input_path = req_str(args, "input_path")?;
            let page_numbers = req_str(args, "page_numbers")?;
            let output_path = resolve_output_path(args, input_path, "_xoa_trang");

            let form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("pageNumbers", page_numbers.to_string());
            let (bytes, _) = engine.post_multipart_bytes("/api/v1/general/remove-pages", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "input_path": input_path,
                "removed_pages": page_numbers,
                "output_path": output_path.to_string_lossy(),
                "output_bytes": bytes.len()
            }))
        }

        "rotate_pdf" => {
            let input_path = req_str(args, "input_path")?;
            let angle = opt_i64(args, "angle", 90);
            let output_path = resolve_output_path(args, input_path, "_xoay");

            let form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("angle", angle.to_string());
            let (bytes, _) = engine.post_multipart_bytes("/api/v1/general/rotate-pdf", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "input_path": input_path,
                "angle": angle,
                "output_path": output_path.to_string_lossy(),
                "output_bytes": bytes.len()
            }))
        }

        "compress_pdf" => {
            let input_path = req_str(args, "input_path")?;
            let input_bytes = std::fs::metadata(normalize_host_path(input_path))
                .map(|m| m.len())
                .map_err(|e| format!("Cannot read '{}': {}", input_path, e))?;
            let optimize_level = opt_i64(args, "optimize_level", 3).clamp(1, 9);
            let grayscale = opt_bool(args, "grayscale", false);
            let linearize = opt_bool(args, "linearize", true);
            let output_path = resolve_output_path(args, input_path, "_nen");

            let mut form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("optimizeLevel", optimize_level.to_string())
                .text("grayscale", grayscale.to_string())
                .text("lineArt", "false")
                .text("linearize", linearize.to_string());
            if let Some(expected) = opt_str(args, "expected_output_size") {
                form = form.text("expectedOutputSize", expected.to_string());
            }

            let (bytes, _) = engine.post_multipart_bytes("/api/v1/misc/compress-pdf", form)?;
            write_output_file(&output_path, &bytes)?;
            let out_bytes = bytes.len() as u64;
            let saved_bytes = input_bytes.saturating_sub(out_bytes);
            let saved_percent = if input_bytes > 0 {
                ((saved_bytes as f64) / (input_bytes as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };

            Ok(json!({
                "input_path": input_path,
                "output_path": output_path.to_string_lossy(),
                "input_bytes": input_bytes,
                "output_bytes": out_bytes,
                "saved_bytes": saved_bytes,
                "saved_percent": saved_percent
            }))
        }

        "remove_blank_pages" => {
            let input_path = req_str(args, "input_path")?;
            let threshold = opt_i64(args, "threshold", 10);
            let white_percent = opt_f64(args, "white_percent", 99.9);
            let output_path = resolve_output_path(args, input_path, "_bo_trang_trong");

            let form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("threshold", threshold.to_string())
                .text("whitePercent", white_percent.to_string());
            let (bytes, _) = engine.post_multipart_bytes("/api/v1/misc/remove-blanks", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "input_path": input_path,
                "output_path": output_path.to_string_lossy(),
                "output_bytes": bytes.len()
            }))
        }

        "add_watermark" => {
            let input_path = req_str(args, "input_path")?;
            let output_path = resolve_output_path(args, input_path, "_watermark");
            let opacity = opt_f64(args, "opacity", 0.28).clamp(0.05, 1.0);
            let rotation = opt_f64(args, "rotation", 45.0);
            let font_size = opt_f64(args, "font_size", 42.0) as f32;
            let width_spacer = opt_i64(args, "width_spacer", 90);
            let height_spacer = opt_i64(args, "height_spacer", 90);
            let color = opt_str(args, "color").unwrap_or("#64748b");

            let mut form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("rotation", rotation.to_string())
                .text("opacity", format!("{:.2}", opacity))
                .text("widthSpacer", width_spacer.to_string())
                .text("heightSpacer", height_spacer.to_string())
                .text("convertPDFToImage", "false");

            let render_mode: &str;
            if let Some(img_path) = opt_str(args, "image_path") {
                form = form
                    .text("watermarkType", "image")
                    .part(
                        "watermarkImage",
                        file_part(img_path, mime_for_image(img_path))?,
                    )
                    .text("fontSize", "30")
                    .text("alphabet", "")
                    .text("customColor", "");
                render_mode = "custom_image";
            } else if let Some(text) = opt_str(args, "text") {
                if let Some(png_bytes) = render_vietnamese_watermark_png(text, color, font_size) {
                    let png_part = Part::bytes(png_bytes)
                        .file_name("vietnamese-watermark.png")
                        .mime_str("image/png")
                        .map_err(|e| format!("Failed creating PNG watermark part: {}", e))?;
                    form = form
                        .text("watermarkType", "image")
                        .part("watermarkImage", png_part)
                        .text("fontSize", "30")
                        .text("alphabet", "")
                        .text("customColor", "");
                    render_mode = "vietnamese_png_unicode";
                } else {
                    form = form
                        .text("watermarkType", "text")
                        .text("watermarkText", text.to_string())
                        .text("alphabet", "roman")
                        .text("fontSize", format!("{:.0}", font_size))
                        .text("customColor", color.to_string());
                    render_mode = "engine_text_fallback";
                }
            } else {
                return Err("add_watermark requires either 'text' or 'image_path'".to_string());
            }

            let (bytes, _) = engine.post_multipart_bytes("/api/v1/security/add-watermark", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "input_path": input_path,
                "output_path": output_path.to_string_lossy(),
                "render_mode": render_mode,
                "output_bytes": bytes.len()
            }))
        }

        "add_page_numbers" => {
            let input_path = req_str(args, "input_path")?;
            let output_path = resolve_output_path(args, input_path, "_sotrang");
            let custom_text = opt_str(args, "custom_text").unwrap_or("{n} / {total}");
            let position = opt_i64(args, "position", 8).clamp(1, 9);
            let font_size = opt_f64(args, "font_size", 12.0);
            let starting_number = opt_i64(args, "starting_number", 1);
            let pages_to_number = opt_str(args, "pages_to_number").unwrap_or("all");
            let custom_margin = opt_str(args, "custom_margin").unwrap_or("medium");

            let form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("customMargin", custom_margin.to_string())
                .text("position", position.to_string())
                .text("fontSize", font_size.to_string())
                .text("fontType", "helvetica")
                .text("startingNumber", starting_number.to_string())
                .text("pagesToNumber", pages_to_number.to_string())
                .text("customText", custom_text.to_string())
                .text("zeroPad", "0");

            let (bytes, _) = engine.post_multipart_bytes("/api/v1/misc/add-page-numbers", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "input_path": input_path,
                "output_path": output_path.to_string_lossy(),
                "output_bytes": bytes.len()
            }))
        }

        "protect_pdf" => {
            let input_path = req_str(args, "input_path")?;
            let password = req_str(args, "password")?;
            let owner_password = opt_str(args, "owner_password").unwrap_or(password);
            let key_length = opt_i64(args, "key_length", 256);
            let prevent_printing = opt_bool(args, "prevent_printing", false);
            let prevent_modify = opt_bool(args, "prevent_modify", false);
            let prevent_extract = opt_bool(args, "prevent_extract_content", false);
            let output_path = resolve_output_path(args, input_path, "_baomat");

            let form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("password", password.to_string())
                .text("ownerPassword", owner_password.to_string())
                .text("keyLength", key_length.to_string())
                .text("preventPrinting", prevent_printing.to_string())
                .text("preventModify", prevent_modify.to_string())
                .text("preventExtractContent", prevent_extract.to_string());

            let (bytes, _) = engine.post_multipart_bytes("/api/v1/security/add-password", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "input_path": input_path,
                "output_path": output_path.to_string_lossy(),
                "key_length": key_length,
                "output_bytes": bytes.len()
            }))
        }

        "unlock_pdf" => {
            let input_path = req_str(args, "input_path")?;
            let password = req_str(args, "password")?;
            let output_path = resolve_output_path(args, input_path, "_mokhoa");

            let form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("password", password.to_string());

            let (bytes, _) =
                engine.post_multipart_bytes("/api/v1/security/remove-password", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "input_path": input_path,
                "output_path": output_path.to_string_lossy(),
                "output_bytes": bytes.len()
            }))
        }

        "update_metadata" => {
            let input_path = req_str(args, "input_path")?;
            let output_path = resolve_output_path(args, input_path, "_metadata");
            let delete_all = opt_bool(args, "delete_all", false);

            let mut form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("deleteAll", delete_all.to_string())
                .text("keepOmitted", (!delete_all).to_string());

            for key in ["title", "author", "subject", "keywords", "creator"] {
                if let Some(val) = opt_str(args, key) {
                    form = form.text(key.to_string(), val.to_string());
                }
            }

            let (bytes, _) = engine.post_multipart_bytes("/api/v1/misc/update-metadata", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "input_path": input_path,
                "output_path": output_path.to_string_lossy(),
                "output_bytes": bytes.len()
            }))
        }

        "convert_pdf_to_images" => {
            let input_path = req_str(args, "input_path")?;
            let output_dir = normalize_host_path(req_str(args, "output_dir")?);
            let image_format = opt_str(args, "image_format").unwrap_or("png");
            let dpi = opt_i64(args, "dpi", 150).clamp(72, 600);
            let page_numbers = opt_str(args, "page_numbers").unwrap_or("all");
            let color_type = opt_str(args, "color_type").unwrap_or("color");

            let form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("imageFormat", image_format.to_string())
                .text("singleOrMultiple", "multiple")
                .text("colorType", color_type.to_string())
                .text("dpi", dpi.to_string())
                .text("pageNumbers", page_numbers.to_string())
                .text("includeAnnotations", "true");

            let (bytes, content_type) =
                engine.post_multipart_bytes("/api/v1/convert/pdf/img", form)?;
            let stem = Path::new(input_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("page");
            let created = unpack_zip_or_single_file(
                &bytes,
                content_type.as_deref(),
                &output_dir,
                &format!("{}.{}", stem, image_format),
            )?;
            Ok(json!({
                "input_path": input_path,
                "output_dir": output_dir.to_string_lossy(),
                "image_count": created.len(),
                "files": created
            }))
        }

        "convert_images_to_pdf" => {
            let output_path = normalize_host_path(req_str(args, "output_path")?);
            let fit_option = opt_str(args, "fit_option").unwrap_or("fitDocumentToImage");
            let auto_rotate = opt_bool(args, "auto_rotate", true);

            let paths: Vec<String> = args
                .get("input_paths")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            if paths.is_empty() {
                return Err(
                    "convert_images_to_pdf requires at least 1 image in input_paths".to_string(),
                );
            }

            let mut form = Form::new();
            for path in &paths {
                form = form.part("fileInput", file_part(path, mime_for_image(path))?);
            }
            form = form
                .text("fitOption", fit_option.to_string())
                .text("colorType", "color")
                .text("autoRotate", auto_rotate.to_string());

            let (bytes, _) = engine.post_multipart_bytes("/api/v1/convert/img/pdf", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "image_count": paths.len(),
                "output_path": output_path.to_string_lossy(),
                "output_bytes": bytes.len()
            }))
        }

        "convert_pdf_to_word" => {
            let input_path = req_str(args, "input_path")?;
            let output_format = opt_str(args, "output_format").unwrap_or("docx");
            let layout_mode = opt_str(args, "layout_mode").unwrap_or("exact");
            let output_path = match opt_str(args, "output_path") {
                Some(custom) => normalize_host_path(custom),
                None => {
                    let p = normalize_host_path(input_path);
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
                    let parent = p.parent().unwrap_or_else(|| Path::new("."));
                    parent.join(format!("{}.{}", stem, output_format))
                }
            };

            let mut form = Form::new()
                .part("fileInput", file_part(input_path, "application/pdf")?)
                .text("outputFormat", output_format.to_string());
            if output_format.eq_ignore_ascii_case("docx") {
                form = form.text("layoutMode", layout_mode.to_string());
            }

            let (bytes, _) = engine.post_multipart_bytes("/api/v1/convert/pdf/word", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "input_path": input_path,
                "output_path": output_path.to_string_lossy(),
                "output_format": output_format,
                "layout_mode": if output_format.eq_ignore_ascii_case("docx") { layout_mode } else { "flow" },
                "output_bytes": bytes.len()
            }))
        }

        "convert_markdown_to_pdf" => {
            let input_path = req_str(args, "input_path")?;
            let output_path = match opt_str(args, "output_path") {
                Some(custom) => normalize_host_path(custom),
                None => default_output_pdf(input_path, ""),
            };
            let mime = if input_path.to_ascii_lowercase().ends_with(".zip") {
                "application/zip"
            } else {
                "text/markdown"
            };
            let form = Form::new().part("fileInput", file_part(input_path, mime)?);
            let (bytes, _) = engine.post_multipart_bytes("/api/v1/convert/markdown/pdf", form)?;
            write_output_file(&output_path, &bytes)?;
            Ok(json!({
                "input_path": input_path,
                "output_path": output_path.to_string_lossy(),
                "output_bytes": bytes.len()
            }))
        }

        "open_in_pufferfish_pdf" => {
            let paths: Vec<String> = args
                .get("paths")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            if paths.is_empty() {
                return Err(
                    "open_in_pufferfish_pdf requires at least 1 path in 'paths'".to_string()
                );
            }
            engine.open_in_desktop_app(&paths)
        }

        _ => Err(format!("Unknown tool: {}", name)),
    }
}

#[cfg(test)]
mod tests {
    use super::{default_output_pdf, tool_definitions};
    use std::path::PathBuf;

    #[test]
    fn default_output_pdf_appends_suffix_in_same_dir() {
        let out = default_output_pdf("/docs/report.pdf", "_nen");
        assert_eq!(out, PathBuf::from("/docs/report_nen.pdf"));
    }

    #[test]
    fn all_tools_have_valid_object_schemas() {
        let tools = tool_definitions();
        let list = tools.as_array().expect("tools must be an array");
        assert!(list.len() >= 18);
        for tool in list {
            assert!(tool["name"].as_str().is_some());
            assert!(tool["description"].as_str().is_some());
            assert_eq!(tool["inputSchema"]["type"], "object");
        }
    }
}
