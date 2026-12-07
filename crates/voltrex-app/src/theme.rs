use egui::{Color32, CornerRadius, Margin, Stroke, Style, Visuals};

/// Centralized Voltrex TV color palette.
pub struct VoltrexTheme;

impl VoltrexTheme {
    pub const PRIMARY_ACCENT: Color32 = Color32::from_rgb(0x03, 0xC9, 0x88); // #03C988
    pub const MAIN_BG: Color32 = Color32::from_rgb(0x0D, 0x11, 0x17);        // #0D1117
    pub const SIDEBAR_BG: Color32 = Color32::from_rgb(0x13, 0x18, 0x20);     // #131820
    pub const CARD_BG: Color32 = Color32::from_rgb(0x1C, 0x23, 0x2D);        // #1C232D
    pub const HOVER_BG: Color32 = Color32::from_rgb(0x25, 0x2F, 0x3B);       // #252F3B
    pub const SELECTED_BG: Color32 = Color32::from_rgb(0x19, 0x38, 0x2F);    // #19382F
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);   // #FFFFFF
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x9C, 0xA3, 0xAF); // #9CA3AF
    pub const BORDER: Color32 = Color32::from_rgb(0x29, 0x32, 0x3D);         // #29323D
    pub const FAVOURITE: Color32 = Color32::from_rgb(0xFF, 0xD5, 0x4F);      // #FFD54F
    pub const ERROR: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);          // #EF4444

    pub fn apply(ctx: &egui::Context, user_scale: f32) {
        let effective_scale = user_scale.clamp(0.75, 2.0);
        ctx.set_pixels_per_point(ctx.native_pixels_per_point().unwrap_or(1.0) * effective_scale);

        let mut visuals = Visuals::dark();
        visuals.panel_fill = Self::MAIN_BG;
        visuals.window_fill = Self::SIDEBAR_BG;
        visuals.extreme_bg_color = Self::MAIN_BG;
        visuals.faint_bg_color = Self::CARD_BG;
        visuals.selection.bg_fill = Self::SELECTED_BG;
        visuals.selection.stroke = Stroke::new(1.5, Self::PRIMARY_ACCENT);

        visuals.widgets.noninteractive.bg_fill = Self::CARD_BG;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Self::BORDER);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Self::TEXT_PRIMARY);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

        visuals.widgets.inactive.bg_fill = Self::CARD_BG;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, Self::BORDER);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, Self::TEXT_PRIMARY);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

        visuals.widgets.hovered.bg_fill = Self::HOVER_BG;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Self::PRIMARY_ACCENT);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.2, Self::TEXT_PRIMARY);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

        visuals.widgets.active.bg_fill = Self::SELECTED_BG;
        visuals.widgets.active.bg_stroke = Stroke::new(1.5, Self::PRIMARY_ACCENT);
        visuals.widgets.active.fg_stroke = Stroke::new(1.5, Self::TEXT_PRIMARY);
        visuals.widgets.active.corner_radius = CornerRadius::same(8);

        visuals.window_corner_radius = CornerRadius::same(10);
        visuals.window_stroke = Stroke::new(1.0, Self::BORDER);
        visuals.override_text_color = Some(Self::TEXT_PRIMARY);

        let mut style = Style {
            visuals,
            ..Default::default()
        };
        style.interaction.selectable_labels = false;
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.spacing.window_margin = Margin::same(12);
        ctx.set_style_of(egui::Theme::Dark, style);
    }
}
