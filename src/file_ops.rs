//! Save / Save-As via native (portal-backed, on Linux) file dialogs, and the
//! unsaved-changes prompt shown when the window is closed with pending edits.
use crate::app::MarkdownWriterApp;
use eframe::egui;

/// Derives a suggested Save-As filename from the document's first line, e.g.
/// "# My Title\n..." -> "# My Title.md". Ports omawrite's
/// `Backend::suggestedFileName` (src/backend.cpp) verbatim: take the first
/// line, replace `/` and control characters with `-`, truncate to 120 chars,
/// fall back to "Untitled" if that leaves nothing usable, then ensure a
/// `.md` suffix.
pub fn suggested_file_name(content: &str) -> String {
    let first_line = content.split('\n').next().unwrap_or("").trim();
    let sanitized: String = first_line
        .chars()
        .map(|c| {
            if c == '/' || (c as u32) <= 0x1f || (c as u32) == 0x7f {
                '-'
            } else {
                c
            }
        })
        .collect();
    let mut name: String = sanitized.chars().take(120).collect();
    name = name.trim().to_string();
    if name.is_empty() || name == "." || name == ".." {
        name = "Untitled".to_string();
    }
    if !name.to_ascii_lowercase().ends_with(".md") {
        name.push_str(".md");
    }
    name
}

/// `Ctrl+S`: save to the current path if there is one, otherwise fall
/// through to Save As.
pub fn save(ctx: &egui::Context, app: &mut MarkdownWriterApp, frame: &eframe::Frame) -> bool {
    match app.path.clone() {
        Some(path) => write_to(ctx, app, frame, path),
        None => save_as(ctx, app, frame),
    }
}

/// `Ctrl+Shift+S`: always prompts, regardless of whether the document
/// already has a path.
pub fn save_as(ctx: &egui::Context, app: &mut MarkdownWriterApp, frame: &eframe::Frame) -> bool {
    let mut dialog = rfd::FileDialog::new()
        .add_filter("Markdown", &["md"])
        .set_file_name(suggested_file_name(&app.content))
        .set_parent(frame);
    if let Some(dir) = app.path.as_ref().and_then(|p| p.parent()) {
        dialog = dialog.set_directory(dir);
    }
    let Some(mut chosen) = dialog.save_file() else {
        return false;
    };
    // rfd doesn't reliably append the filter's extension on every backend,
    // so do it ourselves whenever the user's chosen name has none at all.
    if chosen.extension().is_none() {
        chosen.set_extension("md");
    }
    write_to(ctx, app, frame, chosen)
}

fn write_to(
    ctx: &egui::Context,
    app: &mut MarkdownWriterApp,
    frame: &eframe::Frame,
    path: std::path::PathBuf,
) -> bool {
    let output = app.line_ending.render(&app.content);
    match std::fs::write(&path, &output) {
        Ok(()) => {
            let title = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Markdown Writer".to_string());
            app.path = Some(path);
            app.dirty = false;
            app.can_edit = true; // saving always produces a .md file
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
            true
        }
        Err(e) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Save failed")
                .set_description(format!("Could not save {}:\n{e}", path.display()))
                .set_parent(frame)
                .show();
            false
        }
    }
}

/// Polls for an OS close request every frame; if the document has unsaved
/// changes, cancels the close and shows a Save / Don't Save / Cancel prompt
/// instead of letting data disappear silently.
pub fn handle_close_request(ctx: &egui::Context, app: &mut MarkdownWriterApp, frame: &eframe::Frame) {
    let close_requested = ctx.input(|i| i.viewport().close_requested());
    if !close_requested || !app.dirty || app.close_confirmed {
        return;
    }

    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);

    let name = app
        .path
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "this document".to_string());

    match rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("Unsaved changes")
        .set_description(format!("Save changes to {name}?"))
        .set_buttons(rfd::MessageButtons::YesNoCancelCustom(
            "Save".into(),
            "Don't Save".into(),
            "Cancel".into(),
        ))
        .set_parent(frame)
        .show()
    {
        rfd::MessageDialogResult::Custom(label) if label == "Save" => {
            if save(ctx, app, frame) {
                app.close_confirmed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        rfd::MessageDialogResult::Custom(label) if label == "Don't Save" => {
            app.close_confirmed = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_from_first_line() {
        assert_eq!(suggested_file_name("# My Title\nbody"), "# My Title.md");
    }

    #[test]
    fn strips_slashes_and_control_chars() {
        assert_eq!(suggested_file_name("a/b\tc"), "a-b-c.md");
    }

    #[test]
    fn truncates_to_120_chars() {
        let long = "x".repeat(200);
        let name = suggested_file_name(&long);
        assert_eq!(name, format!("{}.md", "x".repeat(120)));
    }

    #[test]
    fn falls_back_to_untitled() {
        assert_eq!(suggested_file_name(""), "Untitled.md");
        assert_eq!(suggested_file_name("   \n"), "Untitled.md");
        assert_eq!(suggested_file_name("."), "Untitled.md");
        assert_eq!(suggested_file_name(".."), "Untitled.md");
    }

    #[test]
    fn does_not_double_up_extension() {
        assert_eq!(suggested_file_name("notes.md"), "notes.md");
        assert_eq!(suggested_file_name("notes.MD"), "notes.MD");
    }
}
