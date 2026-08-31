//! Read-only CommonMark rendering, extracted unchanged from markdown-viewer's
//! `ui()` central-panel block.
use crate::app::MarkdownWriterApp;
use eframe::egui;
use egui_commonmark::CommonMarkViewer;

pub fn show(ui: &mut egui::Ui, app: &mut MarkdownWriterApp) {
    if let Some(err) = &app.error {
        ui.add_space(8.0);
        ui.colored_label(egui::Color32::from_rgb(200, 60, 60), err);
        return;
    }
    let base_dir = app.image_base_dir.clone();
    let html_renderer = move |ui: &mut egui::Ui, html: &str| {
        crate::html_shim::render(ui, &base_dir, html);
    };
    let mut viewer = CommonMarkViewer::new().render_html_fn(Some(&html_renderer));
    if let Some(dir) = &app.image_base_dir {
        viewer = viewer.default_implicit_uri_scheme(dir.clone());
    }
    ui.spacing_mut().scroll = egui::style::ScrollStyle {
        bar_outer_margin: 10.0,
        bar_inner_margin: 10.0,
        ..egui::style::ScrollStyle::solid()
    };
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(24.0);
            viewer.show(ui, &mut app.cache, &app.content);
        });
}
