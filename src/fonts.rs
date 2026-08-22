//! Registers the bundled iA Writer Mono font as a distinct egui font family
//! used only by the write-mode editor (`write_ui.rs`). View-mode's CommonMark
//! rendering keeps using egui's own default fonts, untouched.
//!
//! Only the Regular weight is embedded: the write-mode editor is a plain,
//! unstyled `TextEdit` with no live markdown syntax highlighting (deferred
//! feature), so there is nothing that would ever render in Italic/Bold. Those
//! weights still ship on disk under `assets/fonts/` (with their OFL license)
//! ready for that later feature, without bloating this binary today.
use eframe::egui;

pub const WRITE_FONT: &str = "iawriter-mono";

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        WRITE_FONT.to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/iAWriterMonoS-Regular.ttf"
        ))),
    );
    fonts.families.insert(
        egui::FontFamily::Name(WRITE_FONT.into()),
        vec![WRITE_FONT.to_owned()],
    );
    ctx.set_fonts(fonts);
}
