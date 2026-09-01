//! Plain-text write-mode editor: a centered column (mirroring omawrite's
//! `editorWidth` geometry) in the bundled iA Writer Mono font, with a live
//! word count in the corner. No live markdown syntax highlighting in v1.
use crate::app::MarkdownWriterApp;
use crate::fonts::WRITE_FONT;
use eframe::egui;

const FONT_SIZE: f32 = 20.0;

/// Explicit (not salted-from-position) id so `app::clear_write_editor_undo_history`
/// can look up and clear this exact widget's undo state when a new file loads.
pub const EDITOR_ID: &str = "markdown_writer_editor";

pub fn show(ui: &mut egui::Ui, app: &mut MarkdownWriterApp) {
    let font_id = egui::FontId::new(FONT_SIZE, egui::FontFamily::Name(WRITE_FONT.into()));
    let avg_char_width = avg_char_width(ui, &font_id);
    let available_width = ui.available_width();
    let base_column_width =
        (avg_char_width * 65.0).min((available_width - avg_char_width * 20.0).max(360.0));

    let centered_margin = ((available_width - base_column_width) / 2.0).max(0.0);
    let left_margin = centered_margin * 0.25;
    let right_margin = left_margin;
    let column_width = (available_width - left_margin - right_margin).max(base_column_width);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(left_margin);
                ui.vertical(|ui| {
                    ui.set_max_width(column_width);
                    ui.add_space(24.0);
                    let response = ui.add(
                        egui::TextEdit::multiline(&mut app.content)
                            .id(egui::Id::new(EDITOR_ID))
                            .font(font_id)
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY)
                            .lock_focus(true),
                    );
                    if response.changed() {
                        app.dirty = true;
                    }
                    // Mirrors omawrite's `forceActiveFocus()` on startup: land
                    // the caret in the editor immediately rather than making the
                    // user click in first, but only when nothing else already
                    // has keyboard focus (e.g. right after switching in from
                    // View mode, where nothing is focusable).
                    if ui.ctx().input(|i| i.focused) && ui.memory(|m| m.focused()).is_none() {
                        response.request_focus();
                    }
                });
            });
        });

    let words = app.content.split_whitespace().count();
    egui::Area::new(egui::Id::new("write_word_count"))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-12.0, -12.0))
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            // A floor on width, not just natural sizing: a right-anchored
            // `Area` positions itself using the *previous* frame's measured
            // width, so letting this shrink along with the digit count (e.g.
            // "9 words" -> "1 word") can feed back into an ever-shrinking
            // wrap loop (see the mode-toggle button's fixed size, same bug).
            ui.set_min_width(80.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(format!(
                    "{words} {}",
                    if words == 1 { "word" } else { "words" }
                ));
            });
        });
}

/// Measures iA Writer Mono's average glyph advance at the write-mode font
/// size, used to approximate omawrite's `averageCharacterWidth * 65`
/// centered-column geometry. egui memoizes text layout internally, so this
/// is cheap to call every frame.
fn avg_char_width(ui: &egui::Ui, font_id: &egui::FontId) -> f32 {
    let sample = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let galley = ui
        .fonts_mut(|f| f.layout_no_wrap(sample.to_owned(), font_id.clone(), egui::Color32::WHITE));
    galley.size().x / sample.len() as f32
}
