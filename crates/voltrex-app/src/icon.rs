use egui::{ColorImage, CornerRadius, IconData, TextureHandle, TextureOptions, Vec2};

const LOGO_PNG: &[u8] = include_bytes!("../assets/voltrex_logo.png");

/// Decodes the embedded Voltrex TV logo PNG into an `IconData` for window & taskbar icons.
pub fn generate_window_icon() -> IconData {
    let img = image::load_from_memory(LOGO_PNG)
        .expect("embedded voltrex_logo.png is valid")
        .resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    IconData {
        rgba: img.into_raw(),
        width: 64,
        height: 64,
    }
}

/// Returns (and caches) the GPU texture handle for the embedded Voltrex TV logo.
pub fn logo_texture(ctx: &egui::Context) -> TextureHandle {
    let id = egui::Id::new("voltrex_brand_logo_tex");
    if let Some(tex) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return tex;
    }
    let rgba = image::load_from_memory(LOGO_PNG)
        .expect("embedded voltrex_logo.png is valid")
        .to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color_img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    let tex = ctx.load_texture("voltrex_brand_logo", color_img, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}

/// Renders the Voltrex TV brand logo in the header/toolbar or About section.
pub fn paint_logo_badge(ui: &mut egui::Ui, size: f32) {
    let tex = logo_texture(ui.ctx());
    ui.add(
        egui::Image::new((tex.id(), Vec2::splat(size)))
            .corner_radius(CornerRadius::same((size * 0.22).round() as u8)),
    );
}
