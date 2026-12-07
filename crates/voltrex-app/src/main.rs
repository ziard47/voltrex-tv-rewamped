mod app;
mod design;
mod icon;
mod icons;
mod theme;

use app::VoltrexApp;
use tracing_subscriber::EnvFilter;

fn main() -> eframe::Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,voltrex=debug"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let window_icon = icon::generate_window_icon();

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_title("Voltrex TV — Desktop Edition")
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([860.0, 540.0])
            .with_decorations(true)
            .with_icon(window_icon),
        ..Default::default()
    };

    eframe::run_native(
        "Voltrex TV",
        native_options,
        Box::new(|cc| Ok(Box::new(VoltrexApp::new(cc)))),
    )
}
