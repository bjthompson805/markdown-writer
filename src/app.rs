use crate::file_ops;
use crate::line_ending::LineEnding;
use crate::mode::{self, Mode};
use crate::settings::Settings;
use crate::{view_ui, write_ui};
use eframe::egui;
use egui_commonmark::CommonMarkCache;
use std::path::{Path, PathBuf};

pub struct MarkdownWriterApp {
    pub content: String,
    pub error: Option<String>,
    pub cache: CommonMarkCache,
    /// Absolute directory the source file lives in, with a trailing slash,
    /// used to resolve relative image paths in View mode.
    pub image_base_dir: Option<String>,
    /// Path of the file currently displayed, if any.
    pub path: Option<PathBuf>,
    /// The line-ending convention `content` was loaded with (or `Lf` for a
    /// blank document) - `content` itself is always `\n`-normalized for
    /// editing; this is only consulted again when writing back to disk.
    pub line_ending: LineEnding,
    pub mode: Mode,
    /// False for `.rst`/`.rest` sources - the importer is one-way, so there
    /// is no way to write those back out.
    pub can_edit: bool,
    /// True since the last successful load/save if the write-mode editor has
    /// changed `content`.
    pub dirty: bool,
    /// Set once the user has chosen to discard changes or has saved, so the
    /// real close can proceed without re-showing the unsaved-changes prompt.
    pub close_confirmed: bool,
    /// Active async save-as dialog receiver and state, if any.
    pub pending_save_as: Option<file_ops::PendingSaveAs>,
    /// Active async open-file dialog receiver, if any.
    pub pending_open: Option<std::sync::mpsc::Receiver<Option<PathBuf>>>,
    /// True when the unsaved-changes modal should be displayed.
    pub show_unsaved_changes_modal: bool,
    /// Pending error message if a file write failed.
    pub save_error: Option<String>,
    last_title_sent: String,
    /// Zoom factor the last time we wrote settings.json - used to detect
    /// changes so we only hit the file system when something actually changed.
    last_saved_zoom: f32,
    /// File path the last time we wrote settings.json.
    last_saved_path: Option<PathBuf>,
}

impl MarkdownWriterApp {
    pub fn new(
        content: String,
        error: Option<String>,
        image_base_dir: Option<String>,
        path: Option<PathBuf>,
        line_ending: LineEnding,
    ) -> Self {
        let can_edit = mode::can_edit(path.as_deref());
        // A file given on argv opens in View mode (today's viewer behavior);
        // a blank/untitled document has nothing to view, so it starts
        // directly in Write mode.
        let mode = if path.is_some() {
            Mode::View
        } else {
            Mode::Write
        };
        Self {
            content,
            error,
            cache: CommonMarkCache::default(),
            image_base_dir,
            path,
            line_ending,
            mode,
            can_edit,
            dirty: false,
            close_confirmed: false,
            pending_save_as: None,
            pending_open: None,
            show_unsaved_changes_modal: false,
            save_error: None,
            last_title_sent: String::new(),
            last_saved_zoom: 1.0,
            // Use a sentinel that won't match `path` so persist_settings
            // writes once on the very first frame and captures the initial state.
            last_saved_path: Some(PathBuf::from("\x00")),
        }
    }

    /// Loads a new file into the already-running window - used both when
    /// macOS hands us a file to open after startup (Finder double-click,
    /// "Open With…", drag onto the Dock icon) and when the user asks to
    /// reload the current file from disk.
    pub fn open_path(&mut self, ctx: &egui::Context, path: &Path) {
        let (content, error, _title, image_base_dir, line_ending) = crate::load_document(path);
        self.content = content;
        self.error = error;
        self.image_base_dir = image_base_dir;
        self.path = Some(path.to_path_buf());
        self.line_ending = line_ending;
        self.can_edit = mode::can_edit(Some(path));
        if !self.can_edit {
            self.mode = Mode::View;
        }
        self.dirty = false;
        self.close_confirmed = false;
        self.pending_save_as = None;
        self.pending_open = None;
        self.show_unsaved_changes_modal = false;
        self.save_error = None;
        clear_write_editor_undo_history(ctx);
        // Force `update_title` to re-send the title even if the filename is
        // unchanged (e.g. Ctrl+R reload after making unsaved edits).
        self.last_title_sent.clear();
    }

    /// Resets the window state to a new blank untitled document in Write mode.
    pub fn new_document(&mut self, ctx: &egui::Context) {
        self.content.clear();
        self.error = None;
        self.image_base_dir = None;
        self.path = None;
        self.line_ending = LineEnding::Lf;
        self.mode = Mode::Write;
        self.can_edit = true;
        self.dirty = false;
        self.close_confirmed = false;
        self.pending_save_as = None;
        self.pending_open = None;
        self.show_unsaved_changes_modal = false;
        self.save_error = None;
        clear_write_editor_undo_history(ctx);
        self.last_title_sent.clear();
    }

    fn display_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_string())
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = format!(
            "{}{} — Markdown Writer",
            if self.dirty { "* " } else { "" },
            self.display_name()
        );
        if title != self.last_title_sent {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title_sent = title;
        }
    }

    /// Saves zoom factor and current file path to settings.json whenever
    /// either value has changed since we last wrote the file.
    fn persist_settings(&mut self, ctx: &egui::Context) {
        let zoom = ctx.zoom_factor();
        let zoom_changed = (zoom - self.last_saved_zoom).abs() > f32::EPSILON;
        let path_changed = self.path != self.last_saved_path;
        if zoom_changed || path_changed {
            Settings {
                zoom_factor: zoom,
                last_file: self.path.clone(),
            }
            .save();
            self.last_saved_zoom = zoom;
            self.last_saved_path = self.path.clone();
        }
    }
}

/// Clears the write-mode `TextEdit`'s undo history so it doesn't bleed
/// across documents when a new file is loaded into the same window.
fn clear_write_editor_undo_history(ctx: &egui::Context) {
    let id = egui::Id::new(write_ui::EDITOR_ID);
    if let Some(mut state) = egui::widgets::text_edit::TextEditState::load(ctx, id) {
        state.clear_undoer();
        state.store(ctx, id);
    }
}

impl eframe::App for MarkdownWriterApp {
    // eframe's default background clear color is intentionally translucent
    // (alpha 180/255) so that apps opting into `with_transparent(true)` see
    // it immediately - but that means *not* painting an opaque panel here
    // leaves the window see-through against the desktop, regardless of any
    // compositor-side window opacity settings.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        #[cfg(target_os = "macos")]
        if let Some(path) = crate::macos_open::take_pending_path() {
            self.open_path(ui.ctx(), &path);
        }

        let ctx = ui.ctx().clone();

        file_ops::update_pending_dialogs(&ctx, self);

        if self.can_edit && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::E)) {
            self.mode = self.mode.toggle();
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::N)) {
            self.new_document(&ctx);
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O)) {
            file_ops::open(&ctx, self, frame);
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::R))
            && let Some(path) = self.path.clone()
        {
            self.open_path(&ctx, &path);
        }
        if self.can_edit
            && ctx
                .input(|i| i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::S))
        {
            file_ops::save(&ctx, self, frame);
        }
        if self.can_edit
            && ctx
                .input(|i| i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::S))
        {
            file_ops::save_as(&ctx, self, frame);
        }

        file_ops::handle_close_request(&ctx, self, frame);

        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.menu_button("File", |ui| {
                    let new_btn = ui.add(egui::Button::new("New").shortcut_text("Ctrl+N"));
                    if new_btn.clicked() {
                        self.new_document(&ctx);
                        ui.close();
                    }

                    let open_btn = ui.add(egui::Button::new("Open…").shortcut_text("Ctrl+O"));
                    if open_btn.clicked() {
                        file_ops::open(&ctx, self, frame);
                        ui.close();
                    }

                    let save_btn = ui.add_enabled(
                        self.can_edit,
                        egui::Button::new("Save").shortcut_text("Ctrl+S"),
                    );
                    if save_btn.clicked() {
                        file_ops::save(&ctx, self, frame);
                        ui.close();
                    }

                    let save_as_btn = ui.add_enabled(
                        self.can_edit,
                        egui::Button::new("Save As…").shortcut_text("Ctrl+Shift+S"),
                    );
                    if save_as_btn.clicked() {
                        file_ops::save_as(&ctx, self, frame);
                        ui.close();
                    }

                    let reload_btn = ui.add_enabled(
                        self.path.is_some(),
                        egui::Button::new("Reload").shortcut_text("Ctrl+R"),
                    );
                    if reload_btn.clicked() {
                        if let Some(path) = self.path.clone() {
                            self.open_path(&ctx, &path);
                        }
                        ui.close();
                    }
                });

                ui.menu_button("Edit", |ui| {
                    let mode_label = match self.mode {
                        Mode::View => "Edit Mode",
                        Mode::Write => "View Mode",
                    };
                    let toggle_btn = ui.add_enabled(
                        self.can_edit,
                        egui::Button::new(mode_label).shortcut_text("Ctrl+E"),
                    );
                    if toggle_btn.clicked() && self.can_edit {
                        self.mode = self.mode.toggle();
                        ui.close();
                    }

                    ui.separator();

                    let cut_btn = ui.add_enabled(
                        self.mode == Mode::Write,
                        egui::Button::new("Cut").shortcut_text("Ctrl+X"),
                    );
                    if cut_btn.clicked() {
                        ui.ctx().input_mut(|i| i.events.push(egui::Event::Cut));
                        ui.close();
                    }

                    let copy_btn = ui.add(egui::Button::new("Copy").shortcut_text("Ctrl+C"));
                    if copy_btn.clicked() {
                        ui.ctx().input_mut(|i| i.events.push(egui::Event::Copy));
                        ui.close();
                    }

                    let paste_btn = ui.add_enabled(
                        self.mode == Mode::Write,
                        egui::Button::new("Paste").shortcut_text("Ctrl+V"),
                    );
                    if paste_btn.clicked() {
                        if let Ok(text) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                            ui.ctx()
                                .input_mut(|i| i.events.push(egui::Event::Paste(text)));
                        }
                        ui.close();
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("X").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });
        });

        // Half the right-side margin stays as edge padding; the other half
        // moves to `bar_inner_margin` in view_ui so it separates the
        // scrollbar from the text instead of the scrollbar sitting flush
        // against it.
        let panel_frame = egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin {
            left: 20,
            right: 10,
            top: 20,
            bottom: 20,
        });
        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ui, |ui| match self.mode {
                Mode::View => view_ui::show(ui, self),
                Mode::Write => write_ui::show(ui, self),
            });

        if self.can_edit {
            egui::Area::new(egui::Id::new("mode_toggle"))
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 36.0))
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    let label = match self.mode {
                        Mode::View => "Edit",
                        Mode::Write => "Preview",
                    };
                    // Fixed size, not auto-sized-to-text: a right-anchored
                    // `Area` positions itself using the *previous* frame's
                    // measured width, so switching between "Edit" and
                    // "Preview" (different widths) can feed back into an
                    // ever-shrinking wrap loop if the button is left to size
                    // itself to its label.
                    if ui
                        .add_sized(egui::vec2(72.0, 24.0), egui::Button::new(label))
                        .clicked()
                    {
                        self.mode = self.mode.toggle();
                    }
                });
        }

        self.update_title(&ctx);
        self.persist_settings(&ctx);
    }
}
