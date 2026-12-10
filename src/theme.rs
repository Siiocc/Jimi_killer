//! "Void Yggdrasil · 蚀月余烬 (Embers of the Eclipse)" UI theme.
//! Mirrors the physics-void-vortex aesthetic: deep obsidian glass, chamfered corners,
//! luminous violet/orchid accents, LXGW WenKai typography, and animated click-toggle sliders.
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextStyle, Vec2};
use std::path::PathBuf;
use std::sync::Arc;

// Palette from Void_Yggdrasil (#06 蚀月余烬 + void-vortex UI tokens)
pub const VOID_BG: Color32 = Color32::from_rgb(0x04, 0x02, 0x08);
pub const ACCENT: Color32 = Color32::from_rgb(0xC9, 0x67, 0xFF);   // luminous violet-orchid (--acc)
pub const ORCHID: Color32 = Color32::from_rgb(0xE7, 0xC2, 0xFF);   // moon-rim glow (--glow)
pub const VIOLET: Color32 = Color32::from_rgb(0x9E, 0x52, 0xF5);   // deep eclipse violet
pub const COLD: Color32 = Color32::from_rgb(0x8A, 0x9B, 0xF2);     // celestial indigo (--cold)
pub const TEXT: Color32 = Color32::from_rgb(0xED, 0xE4, 0xFA);     // --ink
pub const DIM: Color32 = Color32::from_rgb(0xB9, 0xAE, 0xD3);      // --ink2
pub const MUTED: Color32 = Color32::from_rgb(0x7D, 0x73, 0x96);    // --ink3
pub const GOOD: Color32 = Color32::from_rgb(0x7E, 0xE6, 0xD6);     // sap-cyan glow
pub const BAD: Color32 = Color32::from_rgb(0xFF, 0x6A, 0x86);      // crimson-rose
pub const GOLD: Color32 = Color32::from_rgb(0xF5, 0xC8, 0x4C);     // favorite star gold

pub const fn rgba(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(
        ((c.r() as u16 * alpha as u16) / 255) as u8,
        ((c.g() as u16 * alpha as u16) / 255) as u8,
        ((c.b() as u16 * alpha as u16) / 255) as u8,
        alpha,
    )
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        lerp_u8(a.r(), b.r(), t),
        lerp_u8(a.g(), b.g(), t),
        lerp_u8(a.b(), b.b(), t),
        lerp_u8(a.a(), b.a(), t),
    )
}

/// Hairline lavender border (--line: rgba(205, 180, 255, 0.18))
pub fn line_color(alpha: u8) -> Color32 {
    rgba(Color32::from_rgb(0xCD, 0xB4, 0xFF), alpha)
}

/// Obsidian frosted glass (--glass: rgba(11, 7, 20, alpha))
pub const fn glass(alpha: u8) -> Color32 {
    rgba(Color32::from_rgb(0x0B, 0x07, 0x15), alpha)
}

/// Chamfered polygon with top-left & bottom-right corners cut by `c` px (matches `.ibtn` / cards).
pub fn chamfer_tl_br(r: Rect, c: f32) -> Vec<Pos2> {
    let c = c.min(r.width() * 0.35).min(r.height() * 0.45);
    vec![
        Pos2::new(r.left() + c, r.top()),
        Pos2::new(r.right(), r.top()),
        Pos2::new(r.right(), r.bottom() - c),
        Pos2::new(r.right() - c, r.bottom()),
        Pos2::new(r.left(), r.bottom()),
        Pos2::new(r.left(), r.top() + c),
    ]
}

/// Chamfered polygon with top-right & bottom-left corners cut by `c` px (matches `.chap-tab`).
pub fn chamfer_tr_bl(r: Rect, c: f32) -> Vec<Pos2> {
    let c = c.min(r.width() * 0.35).min(r.height() * 0.45);
    vec![
        Pos2::new(r.left(), r.top()),
        Pos2::new(r.right() - c, r.top()),
        Pos2::new(r.right(), r.top() + c),
        Pos2::new(r.right(), r.bottom()),
        Pos2::new(r.left() + c, r.bottom()),
        Pos2::new(r.left(), r.bottom() - c),
    ]
}

fn font_candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(local).join("Microsoft").join("Windows").join("Fonts");
        paths.push(base.join("LXGWWenKai-Regular.ttf"));
        paths.push(base.join("LXGWWenKai-Medium.ttf"));
    }
    for sys in [
        "C:\\Windows\\Fonts\\LXGWWenKai-Regular.ttf",
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\simhei.ttf",
        "C:\\Windows\\Fonts\\simsun.ttc",
    ] {
        paths.push(PathBuf::from(sys));
    }
    paths
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for path in font_candidates() {
        if let Ok(bytes) = std::fs::read(&path) {
            fonts.font_data.insert("cjk".into(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "cjk".into());
            fonts.families.get_mut(&FontFamily::Monospace).unwrap().push("cjk".into());
            break;
        }
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.global_style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::proportional(23.0)),
        (TextStyle::Body, FontId::proportional(18.5)),
        (TextStyle::Button, FontId::proportional(17.5)),
        (TextStyle::Small, FontId::proportional(14.5)),
        (TextStyle::Monospace, FontId::monospace(16.0)),
    ].into();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(13.0, 5.0);
    style.spacing.interact_size = egui::vec2(44.0, 32.0);
    style.spacing.icon_width = 20.0;
    style.spacing.icon_width_inner = 11.0;
    style.spacing.combo_height = 480.0;

    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = Color32::from_rgba_premultiplied(12, 8, 22, 245);
    v.window_stroke = Stroke::new(1.0, rgba(ACCENT, 130));
    v.extreme_bg_color = Color32::from_rgba_premultiplied(7, 4, 15, 220);
    v.faint_bg_color = Color32::from_rgba_premultiplied(24, 15, 42, 110);
    v.hyperlink_color = ORCHID;
    v.selection.bg_fill = rgba(ACCENT, 110);
    v.selection.stroke = Stroke::new(1.2, ORCHID);
    let r = CornerRadius::same(4);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = Color32::TRANSPARENT;
    w.noninteractive.bg_stroke = Stroke::new(1.0, line_color(44));
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.bg_fill = glass(205);
    w.inactive.weak_bg_fill = glass(190);
    w.inactive.bg_stroke = Stroke::new(1.0, line_color(56));
    w.inactive.fg_stroke = Stroke::new(1.2, TEXT);
    w.hovered.bg_fill = Color32::from_rgba_premultiplied(46, 24, 72, 225);
    w.hovered.weak_bg_fill = Color32::from_rgba_premultiplied(46, 24, 72, 225);
    w.hovered.bg_stroke = Stroke::new(1.2, ACCENT);
    w.hovered.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    w.active.bg_fill = rgba(VIOLET, 210);
    w.active.weak_bg_fill = rgba(VIOLET, 210);
    w.active.bg_stroke = Stroke::new(1.5, ORCHID);
    w.active.fg_stroke = Stroke::new(1.8, Color32::WHITE);
    w.open = w.hovered;
    for s in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        s.corner_radius = r;
    }
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(egui::ThemePreference::Dark);
}

pub struct Background {
    tex: egui::TextureHandle,
    aspect: f32,
}

impl Background {
    pub fn load(ctx: &egui::Context) -> Option<Background> {
        let bytes: &[u8] = include_bytes!("../data/bg.jpg");
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (w, h) = img.dimensions();
        let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
        Some(Background {
            tex: ctx.load_texture("bg", ci, egui::TextureOptions::LINEAR),
            aspect: w as f32 / h as f32,
        })
    }

    /// Cover-fit the Void Yggdrasil ("蚀月余烬") backdrop + void-vortex dark vignette & aura.
    pub fn paint(&self, ui: &egui::Ui) {
        let rect = ui.max_rect();
        let p = ui.painter();
        p.rect_filled(rect, 0.0, VOID_BG);

        let ra = rect.width() / rect.height().max(1.0);
        let (mut u, mut v) = (egui::Rangef::new(0.0, 1.0), egui::Rangef::new(0.0, 1.0));
        if ra > self.aspect {
            let k = self.aspect / ra;
            v = egui::Rangef::new((1.0 - k) / 2.0, (1.0 + k) / 2.0);
        } else {
            let k = ra / self.aspect;
            u = egui::Rangef::new((1.0 - k) / 2.0, (1.0 + k) / 2.0);
        }
        let uv = Rect::from_x_y_ranges(u, v);
        // Slightly muted art so the luminous purple eclipse & tree breathe cleanly behind obsidian glass
        p.image(self.tex.id(), rect, uv, Color32::from_rgba_unmultiplied(255, 255, 255, 195));

        // Subtle atmospheric veil matching `.backdrop::after`
        p.rect_filled(rect, 0.0, Color32::from_rgba_premultiplied(5, 3, 12, 132));

        // Soft ambient violet/cold corner halos
        let top_glow = Pos2::new(rect.center().x, rect.top() + rect.height() * 0.12);
        p.circle_filled(top_glow, rect.width() * 0.36, rgba(ACCENT, 16));
        let side_glow = Pos2::new(rect.right() - rect.width() * 0.14, rect.bottom() - rect.height() * 0.22);
        p.circle_filled(side_glow, rect.width() * 0.30, rgba(COLD, 14));

        // Edge vignette darkening toward #040208
        let edge_h = rect.height() * 0.24;
        let edge_w = rect.width() * 0.14;
        for step in 0..4 {
            let frac = (step + 1) as f32 / 4.0;
            let a = (24.0 * frac) as u8;
            let h = edge_h * (1.0 - frac * 0.72);
            let w = edge_w * (1.0 - frac * 0.72);
            p.rect_filled(Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + h)), 0.0, rgba(VOID_BG, a));
            p.rect_filled(Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - h), rect.max), 0.0, rgba(VOID_BG, a + 10));
            p.rect_filled(Rect::from_min_max(rect.min, Pos2::new(rect.left() + w, rect.bottom())), 0.0, rgba(VOID_BG, a));
            p.rect_filled(Rect::from_min_max(Pos2::new(rect.right() - w, rect.top()), rect.max), 0.0, rgba(VOID_BG, a));
        }
    }
}

/// Ornamental curved sigil flourish beneath the centered title (mirrors `.title .sig` in physics-void-vortex).
pub fn paint_title_sigil(ui: &mut egui::Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::hover());
    let p = ui.painter();
    let cy = rect.center().y;
    let cx = rect.center().x;
    let half = (width * 0.5).min(150.0);

    // Subtle glowing left/right waves
    let mut left_pts = Vec::with_capacity(25);
    let mut right_pts = Vec::with_capacity(25);
    for i in 0..=24 {
        let t = i as f32 / 24.0;
        let x_off = 12.0 + t * (half - 12.0);
        let y_wave = (t * std::f32::consts::PI * 2.0).sin() * 3.2 * (1.0 - t * 0.65);
        left_pts.push(Pos2::new(cx - x_off, cy + y_wave));
        right_pts.push(Pos2::new(cx + x_off, cy - y_wave));
    }
    p.add(Shape::line(left_pts.clone(), Stroke::new(3.0, rgba(ACCENT, 45))));
    p.add(Shape::line(right_pts.clone(), Stroke::new(3.0, rgba(ACCENT, 45))));
    p.add(Shape::line(left_pts, Stroke::new(1.3, rgba(ORCHID, 195))));
    p.add(Shape::line(right_pts, Stroke::new(1.3, rgba(ORCHID, 195))));

    // Center diamond sigil
    let d = 4.5;
    let diamond = vec![
        Pos2::new(cx, cy - d),
        Pos2::new(cx + d, cy),
        Pos2::new(cx, cy + d),
        Pos2::new(cx - d, cy),
    ];
    p.circle_filled(Pos2::new(cx, cy), 8.0, rgba(ACCENT, 45));
    p.add(Shape::convex_polygon(diamond, ORCHID, Stroke::NONE));
}

/// Void-Yggdrasil obsidian glass card with chamfered TL/BR corners, hairline rim & top accent bar.
pub fn card_tagged<R>(ui: &mut egui::Ui, tag: &str, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let bg_idx = ui.painter().add(Shape::Noop);
    let inner = egui::Frame::new()
        .fill(Color32::TRANSPARENT)
        .inner_margin(egui::Margin { left: 18, right: 18, top: 14, bottom: 15 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() || !tag.is_empty() {
                ui.horizontal(|ui| {
                    if !tag.is_empty() {
                        ui.label(egui::RichText::new(tag).size(13.5).color(ACCENT).monospace());
                        ui.label(egui::RichText::new("·").size(13.5).color(MUTED));
                    }
                    if !title.is_empty() {
                        ui.label(egui::RichText::new(title).size(20.5).strong().color(TEXT));
                    }
                });
                ui.add_space(4.0);
                // Crisp hairline rule with subtle luminous left highlight
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0), Sense::hover());
                let p = ui.painter();
                p.line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, line_color(44)));
                p.line_segment(
                    [r.left_center(), Pos2::new(r.left() + (r.width() * 0.22).min(140.0), r.center().y)],
                    Stroke::new(1.6, rgba(ACCENT, 190)),
                );
                ui.add_space(6.0);
            }
            add(ui)
        });
    let rect = inner.response.rect;
    let poly = chamfer_tl_br(rect, 13.0);
    let mut shapes = Vec::with_capacity(5);
    // Soft outer void shadow
    shapes.push(Shape::convex_polygon(
        chamfer_tl_br(rect.expand(1.5), 14.0),
        rgba(VOID_BG, 100),
        Stroke::NONE,
    ));
    // Main obsidian glass body + hairline lavender border
    shapes.push(Shape::convex_polygon(poly, glass(202), Stroke::new(1.1, line_color(62))));
    // Subtle luminous corner bevel highlight (top-left chamfer + top edge accent)
    let c = 13.0f32.min(rect.width() * 0.35).min(rect.height() * 0.45);
    shapes.push(Shape::line_segment(
        [Pos2::new(rect.left(), rect.top() + c), Pos2::new(rect.left() + c, rect.top())],
        Stroke::new(1.8, rgba(ORCHID, 190)),
    ));
    shapes.push(Shape::line_segment(
        [Pos2::new(rect.left() + c, rect.top()), Pos2::new(rect.left() + c + (rect.width() * 0.28).min(180.0), rect.top())],
        Stroke::new(1.5, rgba(ACCENT, 165)),
    ));
    // Bottom-right subtle cold indigo corner tick
    shapes.push(Shape::line_segment(
        [Pos2::new(rect.right(), rect.bottom() - c), Pos2::new(rect.right() - c, rect.bottom())],
        Stroke::new(1.5, rgba(COLD, 150)),
    ));
    ui.painter().set(bg_idx, Shape::Vec(shapes));
    inner.inner
}

/// Chamfered navigation tab card (mirrors `.chap-tab` in physics-void-vortex).
pub fn nav_tab(ui: &mut egui::Ui, num: &str, title: &str, sub: &str, active: bool) -> egui::Response {
    let desired = Vec2::new(ui.available_width(), 64.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    let poly = chamfer_tr_bl(rect, 12.0);

    if active {
        // Outer soft bloom
        p.add(Shape::convex_polygon(
            chamfer_tr_bl(rect.expand(2.0), 13.0),
            rgba(ACCENT, 42),
            Stroke::NONE,
        ));
    }

    let fill = if active {
        Color32::from_rgba_premultiplied(36, 16, 62, 224)
    } else if hovered {
        Color32::from_rgba_premultiplied(24, 13, 42, 215)
    } else {
        glass(198)
    };
    let border = if active {
        Stroke::new(1.5, ACCENT)
    } else if hovered {
        Stroke::new(1.2, rgba(ACCENT, 180))
    } else {
        Stroke::new(1.0, line_color(52))
    };
    p.add(Shape::convex_polygon(poly, fill, border));

    // Top luminous accent strip on active tab
    if active {
        p.line_segment(
            [Pos2::new(rect.left() + 1.0, rect.top() + 1.0), Pos2::new(rect.right() - 12.0, rect.top() + 1.0)],
            Stroke::new(2.0, ORCHID),
        );
    }

    // Text layout inside tab
    let pad_x = 12.0;
    let num_col = if active { ORCHID } else { ACCENT };
    p.text(
        Pos2::new(rect.left() + pad_x, rect.top() + 8.0),
        egui::Align2::LEFT_TOP,
        num,
        FontId::monospace(12.0),
        num_col,
    );
    if active {
        let dc = Pos2::new(rect.right() - 20.0, rect.top() + 14.0);
        let d = 4.0;
        let diamond = vec![
            Pos2::new(dc.x, dc.y - d),
            Pos2::new(dc.x + d, dc.y),
            Pos2::new(dc.x, dc.y + d),
            Pos2::new(dc.x - d, dc.y),
        ];
        p.circle_filled(dc, 7.0, rgba(ACCENT, 55));
        p.add(Shape::convex_polygon(diamond, ORCHID, Stroke::NONE));
    }
    p.text(
        Pos2::new(rect.left() + pad_x, rect.top() + 23.0),
        egui::Align2::LEFT_TOP,
        title,
        FontId::proportional(18.0),
        if active || hovered { Color32::WHITE } else { TEXT },
    );
    p.text(
        Pos2::new(rect.left() + pad_x, rect.bottom() - 8.0),
        egui::Align2::LEFT_BOTTOM,
        sub,
        FontId::proportional(12.5),
        if active { DIM } else { MUTED },
    );

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Chamfered button matching `.ibtn` / `.ibtn.primary` from physics-void-vortex.
pub fn chamfer_btn(ui: &mut egui::Ui, text: &str, primary: bool, min_size: Vec2) -> egui::Response {
    let font = FontId::proportional(if primary { 18.5 } else { 16.5 });
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let size = Vec2::new((galley.size().x + 28.0).max(min_size.x), (galley.size().y + 12.0).max(min_size.y));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let down = resp.is_pointer_button_down_on();
    let p = ui.painter();

    let c = if primary { 9.0 } else { 7.0 };
    if primary && (hovered || down) {
        p.add(Shape::convex_polygon(
            chamfer_tl_br(rect.expand(2.0), c + 1.0),
            rgba(ACCENT, 55),
            Stroke::NONE,
        ));
    }

    let (fill, stroke, text_col) = if primary {
        let f = if down {
            Color32::from_rgba_premultiplied(128, 52, 198, 245)
        } else if hovered {
            Color32::from_rgba_premultiplied(112, 46, 174, 240)
        } else {
            Color32::from_rgba_premultiplied(84, 34, 134, 232)
        };
        let s = Stroke::new(if hovered { 1.6 } else { 1.3 }, if hovered { ORCHID } else { ACCENT });
        (f, s, Color32::WHITE)
    } else {
        let f = if down {
            Color32::from_rgba_premultiplied(54, 28, 86, 235)
        } else if hovered {
            Color32::from_rgba_premultiplied(36, 20, 60, 228)
        } else {
            glass(205)
        };
        let s = Stroke::new(if hovered { 1.3 } else { 1.0 }, if hovered { ACCENT } else { line_color(60) });
        (f, s, if hovered { Color32::WHITE } else { DIM })
    };

    p.add(Shape::convex_polygon(chamfer_tl_br(rect, c), fill, stroke));
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(if primary { 18.5 } else { 16.5 }), text_col);
    p.galley(rect.center() - galley.size() * 0.5, galley, text_col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Animated left-right capsule toggle slider (click-triggered, no drag required).
pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let desired = Vec2::new(54.0, 28.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }

    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.14);
    let hovered = resp.hovered();
    let p = ui.painter();
    let radius = rect.height() * 0.5;

    // Soft outer violet glow when ON
    if t > 0.02 {
        let glow_alpha = (54.0 * t + if hovered { 20.0 } else { 0.0 }).min(85.0) as u8;
        p.rect_filled(rect.expand(2.5), CornerRadius::same((radius + 2.5) as u8), rgba(ACCENT, glow_alpha));
    }

    // Track fill & stroke smoothly interpolated OFF -> ON
    let track_off = if hovered {
        Color32::from_rgba_unmultiplied(28, 19, 46, 235)
    } else {
        Color32::from_rgba_unmultiplied(16, 11, 30, 235)
    };
    let track_on = if hovered {
        Color32::from_rgba_unmultiplied(178, 78, 240, 245)
    } else {
        Color32::from_rgba_unmultiplied(142, 58, 206, 238)
    };
    let track_fill = lerp_color(track_off, track_on, t);

    let rim_off = if hovered {
        Color32::from_rgba_unmultiplied(205, 180, 255, 155)
    } else {
        Color32::from_rgba_unmultiplied(205, 180, 255, 92)
    };
    let rim_on = Color32::from_rgba_unmultiplied(238, 198, 255, 235);
    let rim_col = lerp_color(rim_off, rim_on, t);

    p.rect(
        rect,
        CornerRadius::same(radius as u8),
        track_fill,
        Stroke::new(if hovered { 1.5 } else { 1.2 }, rim_col),
        StrokeKind::Inside,
    );

    // Subtle inner track dot/bar indicators for instant left/right readability
    if t > 0.45 {
        let a = ((t - 0.45) / 0.55 * 140.0) as u8;
        p.line_segment(
            [Pos2::new(rect.left() + 11.0, rect.center().y - 4.0), Pos2::new(rect.left() + 11.0, rect.center().y + 4.0)],
            Stroke::new(1.6, rgba(ORCHID, a)),
        );
    } else {
        let a = ((0.45 - t) / 0.45 * 90.0) as u8;
        p.circle_stroke(Pos2::new(rect.right() - 12.0, rect.center().y), 3.2, Stroke::new(1.2, rgba(DIM, a)));
    }

    // Sliding knob (left when OFF, right when ON)
    let pad = 3.5;
    let knob_r = radius - pad;
    let x_left = rect.left() + radius;
    let x_right = rect.right() - radius;
    let knob_center = Pos2::new(x_left + (x_right - x_left) * t, rect.center().y);

    let knob_off = if hovered {
        Color32::from_rgb(0xBE, 0xB2, 0xDB)
    } else {
        Color32::from_rgb(0x88, 0x7C, 0xAA)
    };
    let knob_on = Color32::from_rgb(0xFD, 0xF5, 0xFF);
    let knob_fill = lerp_color(knob_off, knob_on, t);
    let knob_stroke = lerp_color(Color32::from_rgba_unmultiplied(18, 12, 32, 180), ORCHID, t);

    // Subtle drop shadow under knob
    p.circle_filled(knob_center + Vec2::new(0.0, 1.0), knob_r + 0.5, rgba(VOID_BG, 110));
    p.circle(knob_center, knob_r, knob_fill, Stroke::new(1.1, knob_stroke));
    if t > 0.2 {
        p.circle_filled(knob_center, 3.0, rgba(ACCENT, (150.0 * t) as u8));
    }

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
