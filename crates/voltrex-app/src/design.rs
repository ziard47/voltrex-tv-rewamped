use crate::icons::AppIcon;
use crate::theme::VoltrexTheme;
use egui::{Color32, CornerRadius, Response, RichText, Sense, Stroke, TextureHandle, Ui, Vec2};
use voltrex_core::{Channel, StreamAvailability};

/// Design System component library for Voltrex TV.
pub struct Design;

impl Design {
    /// Renders a compact icon-only button with tooltip and active highlight.
    pub fn icon_button(ui: &mut Ui, icon: AppIcon, tooltip: &str, active: bool) -> Response {
        let fg = if active {
            VoltrexTheme::PRIMARY_ACCENT
        } else {
            VoltrexTheme::TEXT_PRIMARY
        };
        let mut btn = egui::Button::new(RichText::new(icon.glyph()).size(16.0).color(fg))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(32.0, 30.0));
        if active {
            btn = btn
                .fill(VoltrexTheme::SELECTED_BG)
                .stroke(Stroke::new(1.0, VoltrexTheme::PRIMARY_ACCENT));
        }
        ui.add(btn).on_hover_text(tooltip)
    }

    /// Renders a labeled action button with a leading Phosphor vector icon.
    pub fn action_button(
        ui: &mut Ui,
        icon: AppIcon,
        label: &str,
        active: bool,
    ) -> Response {
        let fg = if active {
            VoltrexTheme::PRIMARY_ACCENT
        } else {
            VoltrexTheme::TEXT_PRIMARY
        };
        let mut btn = egui::Button::new(
            RichText::new(format!("{}  {label}", icon.glyph()))
                .size(13.0)
                .color(fg),
        )
        .corner_radius(CornerRadius::same(8));
        if active {
            btn = btn
                .fill(VoltrexTheme::SELECTED_BG)
                .stroke(Stroke::new(1.0, VoltrexTheme::PRIMARY_ACCENT));
        }
        ui.add(btn)
    }

    /// Renders a status pill with a colored indicator dot.
    pub fn status_pill(ui: &mut Ui, dot_color: Color32, text: &str) {
        egui::Frame::new()
            .fill(VoltrexTheme::CARD_BG)
            .stroke(Stroke::new(1.0, VoltrexTheme::BORDER))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(9, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, dot_color);
                    ui.label(
                        RichText::new(text)
                            .size(11.5)
                            .color(VoltrexTheme::TEXT_SECONDARY),
                    );
                });
            });
    }

    /// Renders a compact channel availability chip (`LIVE` with green dot or `DOWN` with red dot).
    pub fn channel_status_chip(ui: &mut Ui, avail: Option<&StreamAvailability>) {
        let Some(av) = avail else {
            return;
        };
        let (dot_col, label, bg, border) = match av {
            StreamAvailability::Online { .. } => (
                VoltrexTheme::PRIMARY_ACCENT,
                "LIVE",
                VoltrexTheme::SELECTED_BG,
                VoltrexTheme::PRIMARY_ACCENT,
            ),
            StreamAvailability::Offline { .. } => (
                VoltrexTheme::ERROR,
                "DOWN",
                Color32::from_rgb(0x2D, 0x16, 0x19),
                VoltrexTheme::ERROR,
            ),
            StreamAvailability::GeoBlocked => (
                VoltrexTheme::FAVOURITE,
                "GEO",
                Color32::from_rgb(0x2D, 0x26, 0x14),
                VoltrexTheme::FAVOURITE,
            ),
            StreamAvailability::Unknown => return,
        };

        egui::Frame::new()
            .fill(bg)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, dot_col);
                    ui.label(RichText::new(label).size(10.0).strong().color(dot_col));
                });
            });
    }

    /// Renders a small pill badge (e.g., LIVE, Desktop Edition, category).
    pub fn badge(ui: &mut Ui, text: &str, fill: Color32, stroke_col: Color32, fg: Color32) {
        egui::Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0, stroke_col))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(7, 2))
            .show(ui, |ui| {
                ui.label(RichText::new(text).size(11.0).strong().color(fg));
            });
    }

    /// Renders a country flag thumbnail, falling back to a fixed-size ISO code badge while loading.
    pub fn country_flag(ui: &mut Ui, flag_tex: Option<&TextureHandle>, code: &str, size: Vec2) {
        if let Some(tex) = flag_tex {
            ui.add(
                egui::Image::new((tex.id(), size))
                    .corner_radius(CornerRadius::same(4)),
            );
        } else {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(4), VoltrexTheme::MAIN_BG);
            p.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0, VoltrexTheme::BORDER),
                egui::StrokeKind::Inside,
            );
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                code,
                egui::FontId::proportional(10.5),
                VoltrexTheme::PRIMARY_ACCENT,
            );
        }
    }

    /// Renders a Country Card in the responsive country browser grid.
    /// Returns `(card_click_response, fav_star_clicked)`.
    pub fn country_card(
        ui: &mut Ui,
        flag_tex: Option<&TextureHandle>,
        code: &str,
        name: &str,
        channel_count: u32,
        selected: bool,
        focused: bool,
        is_fav: bool,
        width: f32,
        height: f32,
    ) -> (Response, bool) {
        let fill = if selected {
            VoltrexTheme::SELECTED_BG
        } else if focused {
            VoltrexTheme::HOVER_BG
        } else {
            VoltrexTheme::CARD_BG
        };
        let stroke = if selected || focused {
            Stroke::new(1.5, VoltrexTheme::PRIMARY_ACCENT)
        } else {
            Stroke::new(1.0, VoltrexTheme::BORDER)
        };

        let inner_w = (width - 22.0).max(120.0);
        let inner_h = (height - 20.0).max(40.0);
        let mut fav_clicked = false;
        let mut click_resp: Option<Response> = None;

        egui::Frame::new()
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.set_height(inner_h);
                ui.horizontal_centered(|ui| {
                    let left_w = (inner_w - 30.0).max(80.0);
                    let left_scope = ui.scope_builder(
                        egui::UiBuilder::new().sense(Sense::click()),
                        |ui| {
                            ui.set_width(left_w);
                            ui.set_height(inner_h);
                            ui.horizontal_centered(|ui| {
                                let flag_sz = Vec2::new(32.0, 22.0);
                                Self::country_flag(ui, flag_tex, code, flag_sz);
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(name)
                                                .size(13.5)
                                                .strong(),
                                        )
                                        .truncate(),
                                    );
                                    ui.label(
                                        RichText::new(format!("{channel_count} channels"))
                                            .size(11.5)
                                            .color(VoltrexTheme::TEXT_SECONDARY),
                                    );
                                });
                            });
                        },
                    );
                    click_resp = Some(left_scope.response);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let star_color = if is_fav {
                            VoltrexTheme::FAVOURITE
                        } else {
                            VoltrexTheme::TEXT_SECONDARY
                        };
                        let star_icon = if is_fav {
                            AppIcon::StarFilled
                        } else {
                            AppIcon::StarOutline
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(star_icon.glyph())
                                        .size(15.0)
                                        .color(star_color),
                                )
                                .frame(false)
                                .min_size(Vec2::new(22.0, 22.0)),
                            )
                            .on_hover_text(if is_fav {
                                "Remove country from Favourites"
                            } else {
                                "Add country to Favourites"
                            })
                            .clicked()
                        {
                            fav_clicked = true;
                        }
                    });
                });
            });

        (click_resp.expect("country card left scope"), fav_clicked)
    }

    /// Renders a virtualized channel row in the sidebar. Return flags: `(row_response, clicked_fav)`.
    pub fn channel_row(
        ui: &mut Ui,
        ch: &Channel,
        is_playing: bool,
        is_focused: bool,
        is_fav: bool,
        avail: Option<&StreamAvailability>,
        row_height: f32,
    ) -> (Response, bool) {
        let bg = if is_playing {
            VoltrexTheme::SELECTED_BG
        } else if is_focused {
            VoltrexTheme::HOVER_BG
        } else {
            VoltrexTheme::CARD_BG
        };
        let border = if is_playing || is_focused {
            Stroke::new(1.5, VoltrexTheme::PRIMARY_ACCENT)
        } else {
            Stroke::new(1.0, VoltrexTheme::BORDER)
        };

        let mut fav_clicked = false;
        let inner_h = (row_height - 14.0).max(28.0);
        let mut click_resp: Option<Response> = None;

        egui::Frame::new()
            .fill(bg)
            .stroke(border)
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.set_height(inner_h);
                ui.horizontal_centered(|ui| {
                    let has_chip = matches!(
                        avail,
                        Some(
                            StreamAvailability::Online { .. }
                                | StreamAvailability::Offline { .. }
                                | StreamAvailability::GeoBlocked
                        )
                    );
                    let right_controls_w = if has_chip { 84.0 } else { 32.0 };
                    let left_w = (ui.available_width() - right_controls_w).max(60.0);

                    // Left clickable channel info area (excludes the star button on the right)
                    let left_scope = ui.scope_builder(
                        egui::UiBuilder::new().sense(Sense::click()),
                        |ui| {
                            ui.set_width(left_w);
                            ui.set_height(inner_h);
                            ui.horizontal_centered(|ui| {
                                let initials: String = ch
                                    .name
                                    .split_whitespace()
                                    .take(2)
                                    .filter_map(|w| w.chars().next())
                                    .collect::<String>()
                                    .to_ascii_uppercase();
                                let badge_text = if initials.is_empty() {
                                    "TV".to_string()
                                } else {
                                    initials
                                };
                                egui::Frame::new()
                                    .fill(VoltrexTheme::MAIN_BG)
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(egui::Margin::symmetric(6, 4))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(badge_text)
                                                .size(11.0)
                                                .strong()
                                                .color(VoltrexTheme::PRIMARY_ACCENT),
                                        );
                                    });

                                ui.vertical(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&ch.name)
                                                .size(13.5)
                                                .strong(),
                                        )
                                        .truncate(),
                                    );
                                    let sub = ch
                                        .primary_category()
                                        .map(|c| c.to_string())
                                        .or_else(|| ch.languages.first().cloned())
                                        .unwrap_or_else(|| ch.country_code.clone());
                                    ui.label(
                                        RichText::new(sub)
                                            .size(11.0)
                                            .color(VoltrexTheme::TEXT_SECONDARY),
                                    );
                                });
                            });
                        },
                    );
                    click_resp = Some(left_scope.response);

                    // Right-aligned availability dot + favourite star, vertically centered
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let star_color = if is_fav {
                            VoltrexTheme::FAVOURITE
                        } else {
                            VoltrexTheme::TEXT_SECONDARY
                        };
                        let star_icon = if is_fav {
                            AppIcon::StarFilled
                        } else {
                            AppIcon::StarOutline
                        };
                        let star_btn = ui
                            .add(
                                egui::Button::new(
                                    RichText::new(star_icon.glyph())
                                        .size(16.0)
                                        .color(star_color),
                                )
                                .frame(false)
                                .min_size(Vec2::new(24.0, 24.0)),
                            )
                            .on_hover_text(if is_fav {
                                "Remove from Favourites"
                            } else {
                                "Add to Favourites"
                            });
                        if star_btn.clicked() {
                            fav_clicked = true;
                        }

                        Self::channel_status_chip(ui, avail);
                    });
                });
            });

        (click_resp.expect("left scope response"), fav_clicked)
    }
}
