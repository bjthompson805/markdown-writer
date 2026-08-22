mod rst;

use std::path::Path;

/// Normalize a source file's contents to CommonMark markdown text,
/// based on its extension. Unrecognized extensions are treated as
/// already being markdown (or plain text, which renders fine as-is).
pub fn to_markdown(path: &Path, source: &str) -> String {
    match extension(path).as_deref() {
        Some("rst") | Some("rest") => rst::to_markdown(source),
        _ => source.to_string(),
    }
}

fn extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
}
