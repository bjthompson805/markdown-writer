// Suppress the console window Windows otherwise opens behind the GUI.
// Kept in debug builds so `println!`/panic output stays visible there.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod file_ops;
mod fonts;
mod html_shim;
mod importers;
mod line_ending;
#[cfg(target_os = "macos")]
mod macos_open;
mod mode;
mod settings;
mod view_ui;
mod write_ui;

use eframe::egui;
use line_ending::LineEnding;
use std::path::{Path, PathBuf};

fn main() -> eframe::Result {
    let path_arg = std::env::args().nth(1).map(PathBuf::from);

    // Load persisted settings (zoom factor + last opened file).  Settings are
    // read before the window is created so we can apply the zoom on the very
    // first frame.
    let saved = settings::Settings::load();

    // Decide which file to open:
    //   1. A path supplied on the command line always wins.
    //   2. Otherwise, restore the last file from settings (if it still exists).
    //   3. Fall back to a blank untitled document.
    let effective_path: Option<PathBuf> = path_arg.clone().or_else(|| {
        saved
            .last_file
            .as_ref()
            .filter(|p| p.exists())
            .cloned()
    });

    let (content, error, title, image_base_dir, line_ending) = match &effective_path {
        None => (
            String::new(),
            None,
            "Untitled — Markdown Writer".to_string(),
            None,
            LineEnding::Lf,
        ),
        Some(path) => load_document(path),
    };

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("bundled icon is a valid PNG");

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(&title)
            .with_app_id("markdown-writer")
            .with_icon(icon)
            .with_inner_size([880.0, 720.0]),
        ..Default::default()
    };

    let app_creator: eframe::AppCreator<'_> = Box::new(move |cc| {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        fonts::install(&cc.egui_ctx);
        // Restore the saved zoom factor before the first frame is drawn.
        if saved.zoom_factor != 1.0 {
            cc.egui_ctx.set_zoom_factor(saved.zoom_factor);
        }
        Ok(Box::new(app::MarkdownWriterApp::new(
            content,
            error,
            image_base_dir,
            effective_path,
            line_ending,
        )))
    });

    // On macOS, `eframe::run_native` builds and runs the winit event loop in
    // one call, leaving no seam to patch the app delegate (see
    // `macos_open.rs`) before AppKit dispatches the launch-time "open
    // documents" Apple Event - by the time the app-creator closure above
    // runs, that dispatch has already happened. So on this platform only, we
    // build the event loop ourselves via eframe's "bring your own event
    // loop" entry point, patch the delegate in the gap between building and
    // running it, then run it exactly as `run_native` would have.
    #[cfg(target_os = "macos")]
    {
        let event_loop = winit::event_loop::EventLoop::<eframe::UserEvent>::with_user_event()
            .build()
            .map_err(eframe::Error::from)?;
        macos_open::install();
        event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);
        let mut app =
            eframe::create_native("markdown-writer", native_options, app_creator, &event_loop);
        event_loop.run_app(&mut app).map_err(eframe::Error::from)
    }
    #[cfg(not(target_os = "macos"))]
    {
        unsafe { std::env::set_var("WINIT_UNIX_BACKEND", "x11") };
        eframe::run_native("markdown-writer", native_options, app_creator)
    }
}

/// Reads and converts the file at `path`, returning (content, error, window
/// title, image base dir, line ending) - the same shape `main`'s startup
/// match produces, reused when macOS hands us a file to open after the
/// window already exists, and when the user reloads the current file from
/// disk (Ctrl+R).
fn load_document(path: &Path) -> (String, Option<String>, String, Option<String>, LineEnding) {
    let title = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Markdown Writer".to_string());
    match std::fs::read_to_string(path) {
        Ok(raw) => {
            // Normalize before anything else touches the text: egui's
            // `TextEdit` has no concept of a `\r\n` pair, so a CRLF file
            // loaded as-is would need Backspace pressed twice per line
            // break. The importers also assume `\n`-separated lines.
            let line_ending = LineEnding::detect(&raw);
            let text = LineEnding::normalize(&raw);
            // `dunce::canonicalize` behaves like `std::fs::canonicalize` but
            // avoids Windows' `\\?\` verbatim-path prefix, which would
            // otherwise end up mangled once turned into a `file://` URI below.
            let base_dir = dunce::canonicalize(path)
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .map(|d| file_uri(&d));
            (
                importers::to_markdown(path, &text),
                None,
                title,
                base_dir,
                line_ending,
            )
        }
        Err(e) => (
            String::new(),
            Some(format!("Failed to open {}:\n{}", path.display(), e)),
            title,
            None,
            LineEnding::Lf,
        ),
    }
}

/// Builds a `file://` URI prefix for a directory, e.g. `/home/x/docs/` ->
/// `file:///home/x/docs/` and (Windows) `C:\Users\x\docs` -> `file:///C:/Users/x/docs/`.
fn file_uri(dir: &std::path::Path) -> String {
    let mut s = dir.display().to_string().replace('\\', "/");
    if !s.starts_with('/') {
        s.insert(0, '/');
    }
    if !s.ends_with('/') {
        s.push('/');
    }
    format!("file://{s}")
}
