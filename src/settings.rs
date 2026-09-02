/// Persistent user preferences saved between runs.
///
/// The file lives at `$XDG_CONFIG_HOME/markdown-writer/settings.json` (Linux /
/// macOS) or `%APPDATA%\markdown-writer\settings.json` (Windows), falling
/// back to `$HOME/.config/markdown-writer/settings.json` when
/// `$XDG_CONFIG_HOME` is not set.
///
/// The format is intentionally hand-written (no serde dependency) because the
/// schema is tiny: just a zoom factor and an optional path string.  If the
/// file is missing or malformed it is silently ignored and defaults are used.
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Settings {
    /// The egui zoom factor last used by the user (default: 1.0).
    pub zoom_factor: f32,
    /// The path of the file that was open when the app last closed, if any.
    pub last_file: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            zoom_factor: 1.0,
            last_file: None,
        }
    }
}

impl Settings {
    /// Load settings from disk, returning defaults on any error.
    pub fn load() -> Self {
        let path = match config_file_path() {
            Some(p) => p,
            None => return Self::default(),
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(_) => return Self::default(),
        };
        Self::parse(&text).unwrap_or_default()
    }

    /// Persist current settings to disk.  Errors are silently ignored so
    /// that a read-only file system never crashes the app.
    pub fn save(&self) {
        let path = match config_file_path() {
            Some(p) => p,
            None => return,
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, self.serialize());
    }

    // ── Serialization ────────────────────────────────────────────────────────

    fn serialize(&self) -> String {
        let last_file_json = match &self.last_file {
            None => "null".to_string(),
            Some(p) => {
                // JSON-encode the path string: escape backslashes and quotes.
                let s = p.to_string_lossy();
                let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
                format!("\"{}\"", escaped)
            }
        };
        format!(
            "{{\n  \"zoom_factor\": {},\n  \"last_file\": {}\n}}\n",
            self.zoom_factor, last_file_json
        )
    }

    // ── Parsing ──────────────────────────────────────────────────────────────
    // Minimal hand-rolled JSON reader; only understands the exact schema we
    // write above.  Returns `None` on any parse failure so the caller falls
    // back to defaults.

    fn parse(text: &str) -> Option<Self> {
        let zoom_factor = parse_f32_field(text, "zoom_factor")?;
        // parse_string_or_null_field returns None on parse error; treat
        // that as "no saved file" rather than "whole config is bad".
        let last_file = parse_string_or_null_field(text, "last_file")
            .unwrap_or(None)
            .map(PathBuf::from);

        // Reject obviously bogus zoom values; clamp otherwise.
        if !zoom_factor.is_finite() || zoom_factor <= 0.0 {
            return None;
        }
        let zoom_factor = zoom_factor.clamp(0.25, 8.0);

        Some(Self {
            zoom_factor,
            last_file,
        })
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Returns the path to `settings.json` inside the platform config directory.
fn config_file_path() -> Option<PathBuf> {
    let base = config_dir()?;
    Some(base.join("markdown-writer").join("settings.json"))
}

/// Platform config directory:
/// - macOS:   `~/Library/Application Support`
/// - Linux:   `$XDG_CONFIG_HOME` or `~/.config`
/// - Windows: `%APPDATA%`
fn config_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")?;
        return Some(PathBuf::from(home).join("Library").join("Application Support"));
    }
    #[cfg(target_os = "windows")]
    {
        let appdata = std::env::var_os("APPDATA")?;
        return Some(PathBuf::from(appdata));
    }
    // Linux (and any other Unix-like platform).
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            let p = PathBuf::from(xdg);
            if p.is_absolute() {
                return Some(p);
            }
        }
        let home = std::env::var_os("HOME")?;
        return Some(PathBuf::from(home).join(".config"));
    }
}

/// Finds `"key": <number>` in `text` and returns the parsed f32.
fn parse_f32_field(text: &str, key: &str) -> Option<f32> {
    let needle = format!("\"{}\":", key);
    let start = text.find(&needle)? + needle.len();
    let rest = text[start..].trim_start();
    // Read until the first character that can't be part of a JSON number.
    let end = rest
        .find(|c: char| !matches!(c, '0'..='9' | '.' | '-' | '+' | 'e' | 'E'))
        .unwrap_or(rest.len());
    rest[..end].trim().parse().ok()
}

/// Finds `"key": "..."` or `"key": null` in `text`.
/// Returns `Some(Some(string))` for a string value, `Some(None)` for null,
/// and `None` if the field is missing or malformed.
fn parse_string_or_null_field(text: &str, key: &str) -> Option<Option<String>> {
    let needle = format!("\"{}\":", key);
    let start = text.find(&needle)? + needle.len();
    let rest = text[start..].trim_start();

    if rest.starts_with("null") {
        return Some(None);
    }
    if rest.starts_with('"') {
        let inner = &rest[1..];
        // Find the closing unescaped quote.
        let mut result = String::new();
        let mut chars = inner.chars().peekable();
        loop {
            match chars.next()? {
                '"' => break,
                '\\' => match chars.next()? {
                    '"' => result.push('"'),
                    '\\' => result.push('\\'),
                    'n' => result.push('\n'),
                    'r' => result.push('\r'),
                    't' => result.push('\t'),
                    other => {
                        result.push('\\');
                        result.push(other);
                    }
                },
                c => result.push(c),
            }
        }
        return Some(Some(result));
    }
    None
}
