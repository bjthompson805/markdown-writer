//! Best-effort handling for the small set of raw HTML tags that commonly
//! show up in GitHub-flavored README files (badges, centered headers).
//! This is not an HTML renderer: unrecognized tags are silently dropped
//! instead of being drawn, which is far less jarring than printing the
//! literal tag text. Only *block-level* raw HTML reaches this code -
//! egui_commonmark has no hook for inline HTML (e.g. a `<kbd>` in the
//! middle of a paragraph), so that still prints as literal text.
//!
//! `base_dir`, when present, is already a fully-formed `file://.../` URI
//! prefix (see `main::file_uri`) - not a bare filesystem path.
use eframe::egui;

pub fn render(ui: &mut egui::Ui, base_dir: &Option<String>, html: &str) {
    let trimmed = html.trim();
    let lower = trimmed.to_ascii_lowercase();

    if lower.starts_with("<img") {
        if let Some(src) = extract_attr(trimmed, "src") {
            if let Some(uri) = resolve_image_uri(src, base_dir) {
                ui.add(egui::Image::new(uri).max_width(700.0));
            }
        }
        return;
    }

    if lower.starts_with("<hr") {
        ui.separator();
        return;
    }

    if lower.starts_with("<br") {
        ui.label("");
        return;
    }

    // <div>, </div>, <p>, <kbd>, etc: no direct egui equivalent worth
    // faking, so just drop the tag rather than printing it literally.
}

fn extract_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn resolve_image_uri(src: &str, base_dir: &Option<String>) -> Option<String> {
    if src.starts_with("http://") || src.starts_with("https://") {
        // No network access by design; skip rather than show a broken-image icon.
        return None;
    }
    match base_dir {
        Some(dir) => Some(format!("{dir}{src}")),
        None => Some(format!("file://{src}")),
    }
}
