//! "蚀月余烬" theme: eclipse-purple palette over the background art, large CJK text.
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};
use std::sync::Arc;

pub const ORCHID: Color32 = Color32::from_rgb(0xE6, 0xA4, 0xF2); // moon-rim highlight
pub const VIOLET: Color32 = Color32::from_rgb(0x9B, 0x5C, 0xFF);
pub const TEXT: Color32 = Color32::from_rgb(0xF1, 0xE8, 0xFF);
pub const DIM: Color32 = Color32::from_rgb(0xBC, 0xAE, 0xDC);
pub const GOOD: Color32 = Color32::from_rgb(0x9C, 0xF0, 0xC8);
pub const BAD: Color32 = Color32::from_rgb(0xFF, 0x8A, 0xA8);

const fn a(c: Color32, alpha: u8) -> Color32 { Color32::from_rgba_premultiplied(
    ((c.r() as u16 * alpha as u16) / 255) as u8, ((c.g() as u16 * alpha as u16) / 255) as u8,
    ((c.b() as u16 * alpha as u16) / 255) as u8, alpha) }

pub fn apply(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for f in ["C:\\Windows\\Fonts\\msyh.ttc", "C:\\Windows\\Fonts\\simhei.ttf", "C:\\Windows\\Fonts\\simsun.ttc"] {
        if let Ok(bytes) = std::fs::read(f) {
            fonts.font_data.insert("cjk".into(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "cjk".into());
            fonts.families.get_mut(&FontFamily::Monospace).unwrap().push("cjk".into());
            break;
        }
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.global_style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::proportional(30.0)),
        (TextStyle::Body, FontId::proportional(21.0)),
        (TextStyle::Button, FontId::proportional(21.0)),
        (TextStyle::Small, FontId::proportional(17.0)),
        (TextStyle::Monospace, FontId::monospace(19.0)),
    ].into();
    style.spacing.item_spacing = egui::vec2(10.0, 9.0);
    style.spacing.button_padding = egui::vec2(14.0, 6.0);
    style.spacing.interact_size = egui::vec2(48.0, 34.0);
    style.spacing.icon_width = 22.0;
    style.spacing.icon_width_inner = 12.0;
    style.spacing.combo_height = 520.0;

    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = Color32::from_rgba_premultiplied(18, 11, 32, 245);
    v.window_stroke = Stroke::new(1.0, a(VIOLET, 160));
    v.extreme_bg_color = Color32::from_rgba_premultiplied(8, 5, 18, 225);
    v.faint_bg_color = Color32::from_rgba_premultiplied(30, 18, 52, 120);
    v.hyperlink_color = ORCHID;
    v.selection.bg_fill = a(VIOLET, 200);
    v.selection.stroke = Stroke::new(1.5, ORCHID);
    let r = CornerRadius::same(8);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = Color32::TRANSPARENT;
    w.noninteractive.bg_stroke = Stroke::new(1.0, a(VIOLET, 90));
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.bg_fill = Color32::from_rgba_premultiplied(44, 26, 78, 215);
    w.inactive.weak_bg_fill = Color32::from_rgba_premultiplied(44, 26, 78, 215);
    w.inactive.bg_stroke = Stroke::new(1.0, a(VIOLET, 130));
    w.inactive.fg_stroke = Stroke::new(1.5, TEXT);
    w.hovered.bg_fill = Color32::from_rgba_premultiplied(92, 52, 150, 235);
    w.hovered.weak_bg_fill = Color32::from_rgba_premultiplied(92, 52, 150, 235);
    w.hovered.bg_stroke = Stroke::new(1.5, ORCHID);
    w.hovered.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    w.active.bg_fill = a(VIOLET, 245);
    w.active.weak_bg_fill = a(VIOLET, 245);
    w.active.bg_stroke = Stroke::new(2.0, ORCHID);
    w.active.fg_stroke = Stroke::new(2.0, Color32::WHITE);
    w.open = w.hovered;
    for s in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] { s.corner_radius = r; }
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(egui::ThemePreference::Dark);
}

pub struct Background { tex: egui::TextureHandle, aspect: f32 }

impl Background {
    pub fn load(ctx: &egui::Context) -> Option<Background> {
        let bytes: &[u8] = include_bytes!("../data/bg.jpg");
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (w, h) = img.dimensions();
        let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
        Some(Background { tex: ctx.load_texture("bg", ci, egui::TextureOptions::LINEAR), aspect: w as f32 / h as f32 })
    }

    /// cover-fit the art, then darken so text stays readable
    pub fn paint(&self, ui: &egui::Ui) {
        let rect = ui.max_rect();
        let ra = rect.width() / rect.height();
        let (mut u, mut v) = (egui::Rangef::new(0.0, 1.0), egui::Rangef::new(0.0, 1.0));
        if ra > self.aspect { let k = self.aspect / ra; v = egui::Rangef::new((1.0 - k) / 2.0, (1.0 + k) / 2.0); }
        else { let k = ra / self.aspect; u = egui::Rangef::new((1.0 - k) / 2.0, (1.0 + k) / 2.0); }
        let uv = egui::Rect::from_x_y_ranges(u, v);
        let p = ui.painter();
        p.image(self.tex.id(), rect, uv, Color32::WHITE);
        p.rect_filled(rect, 0.0, Color32::from_rgba_premultiplied(6, 3, 14, 120));
    }
}

/// translucent "glass" card with violet rim
pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(Color32::from_rgba_premultiplied(13, 8, 26, 212))
        .stroke(Stroke::new(1.2, a(VIOLET, 150)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(egui::RichText::new(title).heading().color(ORCHID));
                ui.add_space(4.0);
            }
            add(ui)
        })
        .inner
}

pub fn big_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.to_string()).size(23.0).strong().color(Color32::WHITE))
        .fill(a(VIOLET, 225))
        .stroke(Stroke::new(1.5, ORCHID))
        .min_size(egui::vec2(220.0, 46.0))
}
