//! Save / Save-As via native (portal-backed, on Linux) file dialogs, and the
//! unsaved-changes prompt shown when the window is closed with pending edits.
use crate::app::MarkdownWriterApp;
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

pub struct PendingSaveAs {
    pub receiver: Receiver<Option<PathBuf>>,
    pub pending_close: bool,
}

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
pub fn save(ctx: &egui::Context, app: &mut MarkdownWriterApp, frame: &eframe::Frame) {
    if let Some(path) = app.path.clone() {
        write_to(ctx, app, path);
    } else {
        save_as(ctx, app, frame);
    }
}

/// `Ctrl+O`: prompts the user to pick a Markdown or reStructuredText file to open.
pub fn open(ctx: &egui::Context, app: &mut MarkdownWriterApp, frame: &eframe::Frame) {
    if app.pending_open.is_some() {
        return;
    }
    let mut dialog = rfd::FileDialog::new()
        .add_filter("Documents", &["md", "markdown", "mkd", "rst", "rest"])
        .add_filter("All Files", &["*"])
        .set_parent(frame);
    if let Some(dir) = app.path.as_ref().and_then(|p| p.parent()) {
        dialog = dialog.set_directory(dir);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx_clone = ctx.clone();
    std::thread::spawn(move || {
        let chosen = dialog.pick_file();
        let _ = tx.send(chosen);
        ctx_clone.request_repaint();
    });
    app.pending_open = Some(rx);
}

/// `Ctrl+Shift+S`: always prompts, regardless of whether the document
/// already has a path.
pub fn save_as(ctx: &egui::Context, app: &mut MarkdownWriterApp, frame: &eframe::Frame) {
    start_save_as(ctx, app, frame, false);
}

pub fn start_save_as(
    ctx: &egui::Context,
    app: &mut MarkdownWriterApp,
    frame: &eframe::Frame,
    pending_close: bool,
) {
    if app.pending_save_as.is_some() {
        return;
    }
    let mut dialog = rfd::FileDialog::new()
        .add_filter("Markdown", &["md"])
        .set_file_name(suggested_file_name(&app.content))
        .set_parent(frame);
    if let Some(dir) = app.path.as_ref().and_then(|p| p.parent()) {
        dialog = dialog.set_directory(dir);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx_clone = ctx.clone();
    std::thread::spawn(move || {
        let chosen = dialog.save_file().map(|mut chosen| {
            // rfd doesn't reliably append the filter's extension on every backend,
            // so do it ourselves whenever the user's chosen name has none at all.
            if chosen.extension().is_none() {
                chosen.set_extension("md");
            }
            chosen
        });
        let _ = tx.send(chosen);
        ctx_clone.request_repaint();
    });
    app.pending_save_as = Some(PendingSaveAs {
        receiver: rx,
        pending_close,
    });
}

pub fn update_pending_dialogs(ctx: &egui::Context, app: &mut MarkdownWriterApp) {
    if let Some(rx) = app.pending_open.take() {
        match rx.try_recv() {
            Ok(Some(chosen)) => {
                app.open_path(ctx, &chosen);
            }
            Ok(None) => {
                // User cancelled the file picker dialog
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                // Still waiting for user interaction in file dialog
                app.pending_open = Some(rx);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                // Dialog thread completed without sending a message
            }
        }
    }

    if let Some(pending) = app.pending_save_as.take() {
        match pending.receiver.try_recv() {
            Ok(Some(chosen)) => {
                let saved = write_to(ctx, app, chosen);
                if saved && pending.pending_close {
                    app.close_confirmed = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Ok(None) => {
                // User cancelled the file picker dialog
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                // Still waiting for user interaction in file dialog
                app.pending_save_as = Some(pending);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                // Dialog thread completed without sending a message
            }
        }
    }
}

pub fn write_to(
    ctx: &egui::Context,
    app: &mut MarkdownWriterApp,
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
            app.save_error = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
            true
        }
        Err(e) => {
            app.save_error = Some(format!("Could not save {}:\n{e}", path.display()));
            false
        }
    }
}

/// Polls for an OS close request every frame; if the document has unsaved
/// changes, cancels the close and shows an in-app Save / Don't Save / Cancel
/// modal dialog without blocking the winit event loop.
pub fn handle_close_request(
    ctx: &egui::Context,
    app: &mut MarkdownWriterApp,
    frame: &eframe::Frame,
) {
    let close_requested = ctx.input(|i| i.viewport().close_requested());
    if close_requested && app.dirty && !app.close_confirmed {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        app.show_unsaved_changes_modal = true;
    }

    if app.show_unsaved_changes_modal {
        let name = app
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "this document".to_string());

        let mut close_modal = false;

        let res = egui::Modal::new(egui::Id::new("unsaved_changes_modal")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.heading("Unsaved changes");
            ui.add_space(8.0);
            ui.label(format!("Save changes to {name}?"));
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    close_modal = true;
                    if let Some(path) = app.path.clone() {
                        if write_to(ctx, app, path) {
                            app.close_confirmed = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    } else {
                        start_save_as(ctx, app, frame, true);
                    }
                }
                if ui.button("Don't Save").clicked() {
                    close_modal = true;
                    app.close_confirmed = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if ui.button("Cancel").clicked() {
                    close_modal = true;
                }
            });
        });

        if close_modal || res.should_close() {
            app.show_unsaved_changes_modal = false;
        }
    }

    if let Some(err) = &app.save_error.clone() {
        let mut dismiss = false;
        let res = egui::Modal::new(egui::Id::new("save_error_modal")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.colored_label(egui::Color32::from_rgb(200, 60, 60), "Save failed");
            ui.add_space(8.0);
            ui.label(err);
            ui.add_space(16.0);
            if ui.button("OK").clicked() {
                dismiss = true;
            }
        });
        if dismiss || res.should_close() {
            app.save_error = None;
        }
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
