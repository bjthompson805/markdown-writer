//! egui's `TextEdit` has no concept of a CRLF pair as a single unit - `\r`
//! and `\n` are just two ordinary characters to it, so a document loaded
//! with literal `\r\n` line endings needs Backspace pressed twice to remove
//! one line break (first press deletes `\n`, second deletes the now-bare
//! `\r`). Loaded text is normalized to `\n` before editing so this only
//! needs handling in one place; the original convention is remembered so
//! saving doesn't rewrite every line of a file that came in as CRLF.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineEnding {
    Lf,
    CrLf,
}

impl LineEnding {
    /// A file counts as CRLF if it contains at least one `\r\n` pair, even
    /// if mixed with bare `\n` elsewhere - matches how most editors decide.
    pub fn detect(text: &str) -> Self {
        if text.contains("\r\n") {
            Self::CrLf
        } else {
            Self::Lf
        }
    }

    /// Collapses `\r\n` and any stray `\r` (old Mac-style) down to `\n`.
    pub fn normalize(text: &str) -> String {
        if text.contains('\r') {
            text.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            text.to_string()
        }
    }

    /// Reintroduces this document's original line-ending style before
    /// writing to disk.
    pub fn render(self, text: &str) -> String {
        match self {
            Self::Lf => text.to_string(),
            Self::CrLf => text.replace('\n', "\r\n"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_crlf() {
        assert_eq!(LineEnding::detect("a\r\nb\r\nc"), LineEnding::CrLf);
    }

    #[test]
    fn detects_lf() {
        assert_eq!(LineEnding::detect("a\nb\nc"), LineEnding::Lf);
        assert_eq!(LineEnding::detect("no newlines here"), LineEnding::Lf);
    }

    #[test]
    fn normalize_collapses_crlf_and_bare_cr() {
        assert_eq!(LineEnding::normalize("a\r\nb\rc\nd"), "a\nb\nc\nd");
        assert_eq!(LineEnding::normalize("no newlines"), "no newlines");
    }

    #[test]
    fn render_roundtrips() {
        assert_eq!(LineEnding::Lf.render("a\nb"), "a\nb");
        assert_eq!(LineEnding::CrLf.render("a\nb"), "a\r\nb");
    }
}
