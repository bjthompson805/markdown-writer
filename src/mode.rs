use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    View,
    Write,
}

impl Mode {
    pub fn toggle(self) -> Self {
        match self {
            Mode::View => Mode::Write,
            Mode::Write => Mode::View,
        }
    }
}

/// Whether a document loaded from `path` can be edited. `.rst`/`.rest`
/// sources are converted to CommonMark on load by a one-way importer with no
/// exporter back to RST, so they stay view-only forever. A missing path
/// (blank/untitled document) or any other/missing extension is editable.
pub fn can_edit(path: Option<&Path>) -> bool {
    match path.and_then(|p| p.extension()).and_then(|e| e.to_str()) {
        Some(ext) => !matches!(ext.to_ascii_lowercase().as_str(), "rst" | "rest"),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn editable_extensions() {
        for ext in ["md", "markdown", "mkd", "MD", "Markdown", "txt"] {
            let path = PathBuf::from(format!("doc.{ext}"));
            assert!(can_edit(Some(&path)), "{ext} should be editable");
        }
    }

    #[test]
    fn view_only_extensions() {
        for ext in ["rst", "rest", "RST", "ReST"] {
            let path = PathBuf::from(format!("doc.{ext}"));
            assert!(!can_edit(Some(&path)), "{ext} should be view-only");
        }
    }

    #[test]
    fn no_path_or_no_extension_is_editable() {
        assert!(can_edit(None));
        assert!(can_edit(Some(&PathBuf::from("Makefile"))));
    }
}
