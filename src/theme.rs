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
pub const MUTED: Color32 = Color32::from_rgb(0x9A, 0x8F, 0xB4);    // --ink3 (readable on glass)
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
        (TextStyle::Body, FontId::proportional(16.5)),
        (TextStyle::Button, FontId::proportional(16.0)),
        (TextStyle::Small, FontId::proportional(14.5)),
        (TextStyle::Monospace, FontId::monospace(16.0)),
    ].into();
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(13.0, 5.0);
    style.spacing.interact_size = egui::vec2(44.0, 30.0);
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
        p.image(self.tex.id(), rect, uv, Color32::from_rgba_unmultiplied(255, 255, 255, 205));
        p.rect_filled(rect, 0.0, Color32::from_rgba_premultiplied(4, 2, 10, 96));
    }
}

/// Chamfered button matching `.ibtn` / `.ibtn.primary` from physics-void-vortex.
pub fn chamfer_btn(ui: &mut egui::Ui, text: &str, primary: bool, min_size: Vec2) -> egui::Response {
    let font = FontId::proportional(if primary { 17.0 } else { 15.5 });
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let size = Vec2::new((galley.size().x + 20.0).max(min_size.x), (galley.size().y + 6.0).max(min_size.y));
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
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(if primary { 17.0 } else { 15.5 }), text_col);
    p.galley(rect.center() - galley.size() * 0.5, galley, text_col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Animated left-right capsule toggle slider (click-triggered, no drag required).
pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(46.0, 24.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    switch_at(ui, rect, resp.id, *on, resp.hovered());
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Paint the animated switch into `rect` (for rows that handle the click themselves).
pub fn switch_at(ui: &egui::Ui, rect: Rect, id: egui::Id, on: bool, hovered: bool) {
    let t = ui.ctx().animate_bool_with_time(id, on, 0.14);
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
}

// ---------- layout primitives ----------

fn glass_shape(rect: Rect) -> Shape {
    let c = 12.0;
    Shape::Vec(vec![
        Shape::convex_polygon(chamfer_tl_br(rect, c), glass(214), Stroke::new(1.0, line_color(46))),
        Shape::line_segment(
            [Pos2::new(rect.left(), rect.top() + c), Pos2::new(rect.left() + c, rect.top())],
            Stroke::new(1.6, rgba(ORCHID, 170)),
        ),
    ])
}

/// Child ui filling `rect` with the given vertical layout, clipped to it.
pub fn area(ui: &mut egui::Ui, rect: Rect, salt: &str) -> egui::Ui {
    let mut c = ui.new_child(egui::UiBuilder::new().id_salt(salt).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    c.set_clip_rect(rect.expand(3.0).intersect(ui.clip_rect()));
    c
}

/// Glass pane of a fixed size (full-height columns).
pub fn pane(ui: &mut egui::Ui, rect: Rect, salt: &str) -> egui::Ui {
    ui.painter().add(glass_shape(rect));
    area(ui, rect.shrink2(Vec2::new(14.0, 12.0)), salt)
}

/// Glass card that grows with its content.
pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let bg = ui.painter().add(Shape::Noop);
    let inner = egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        heading(ui, title);
        ui.add_space(2.0);
        add(ui)
    });
    ui.painter().set(bg, glass_shape(inner.response.rect));
    inner.inner
}

pub fn heading(ui: &mut egui::Ui, title: &str) {
    ui.label(egui::RichText::new(title).size(18.5).color(ORCHID));
}
pub fn note(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text).size(14.0).color(MUTED));
}

/// Split the remaining space of `ui` into (body, footer of height `h`), so main actions stay visible.
pub fn split_footer(ui: &mut egui::Ui, h: f32) -> (egui::Ui, egui::Ui) {
    let r = ui.available_rect_before_wrap();
    let y = r.bottom() - h;
    ui.painter().line_segment([Pos2::new(r.left(), y), Pos2::new(r.right(), y)], Stroke::new(1.0, line_color(40)));
    let body = area(ui, Rect::from_min_max(r.min, Pos2::new(r.right(), y - 8.0)), "body");
    let foot = area(ui, Rect::from_min_max(Pos2::new(r.left(), y + 10.0), r.max), "foot");
    (body, foot)
}

/// One line of text cut with "…" at `max_w`.
pub fn elided(p: &egui::Painter, text: &str, size: f32, color: Color32, max_w: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), FontId::proportional(size), color);
    job.wrap.max_width = max_w.max(8.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    p.layout_job(job)
}

#[derive(Default)]
pub struct Row<'a> {
    pub title: &'a str,
    pub meta: &'a str,
    pub selected: bool,
    pub indent: f32,
    pub color: Option<Color32>,
    /// colored dot before the title
    pub dot: Option<Color32>,
    /// favorite star before the title
    pub star: Option<bool>,
    /// expand arrow before the title
    pub open: Option<bool>,
}
pub const ROW_H: f32 = 32.0;

/// Full-width clickable list row. Returns (row clicked, star clicked).
pub fn list_row(ui: &mut egui::Ui, row: Row) -> (bool, bool) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::click());
    let mut x = rect.left() + 10.0 + row.indent;
    let cy = rect.center().y;
    let star = row.star.map(|on| {
        let r = Rect::from_center_size(Pos2::new(x + 8.0, cy), Vec2::new(26.0, ROW_H));
        let sr = ui.interact(r, resp.id.with("star"), Sense::click()).on_hover_text(if on { "取消收藏" } else { "加入收藏" });
        (on, r.center(), sr)
    });
    if !ui.is_rect_visible(rect) { return (false, false); }
    let p = ui.painter();
    let hovered = resp.hovered();
    if row.selected {
        p.rect(rect, 4.0, rgba(VIOLET, 118), Stroke::new(1.0, rgba(ORCHID, 150)), StrokeKind::Inside);
    } else if hovered {
        p.rect_filled(rect, 4.0, rgba(VIOLET, 48));
    }
    if let Some((on, c, sr)) = &star {
        let col = if *on || sr.hovered() { GOLD } else { rgba(MUTED, 170) };
        p.text(*c, egui::Align2::CENTER_CENTER, if *on { "★" } else { "☆" }, FontId::proportional(17.0), col);
        x += 26.0;
    }
    if let Some(open) = row.open {
        let c = Pos2::new(x + 7.0, cy);
        let pts = if open {
            vec![c + Vec2::new(-4.5, -2.5), c + Vec2::new(4.5, -2.5), c + Vec2::new(0.0, 3.5)]
        } else {
            vec![c + Vec2::new(-2.5, -4.5), c + Vec2::new(3.5, 0.0), c + Vec2::new(-2.5, 4.5)]
        };
        p.add(Shape::convex_polygon(pts, if hovered { ORCHID } else { MUTED }, Stroke::NONE));
        x += 26.0;
    }
    if let Some(c) = row.dot {
        p.circle_filled(Pos2::new(x + 6.0, cy), 5.5, c);
        x += 22.0;
    }
    let mut right = rect.right() - 10.0;
    if !row.meta.is_empty() {
        let g = elided(p, row.meta, 14.0, if row.selected { DIM } else { MUTED }, rect.width() * 0.5);
        right -= g.size().x;
        p.galley(Pos2::new(right, cy - g.size().y * 0.5), g, MUTED);
        right -= 12.0;
    }
    let col = row.color.unwrap_or(if row.selected { Color32::WHITE } else { TEXT });
    let g = elided(p, row.title, 16.5, col, right - x);
    p.galley(Pos2::new(x, cy - g.size().y * 0.5), g, col);
    let star_clicked = star.is_some_and(|s| s.2.clicked());
    let clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
    (clicked && !star_clicked, star_clicked)
}

/// Sidebar entry; `badge` shows a small count on the right.
pub fn nav_item(ui: &mut egui::Ui, title: &str, active: bool, badge: Option<String>) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::click());
    let p = ui.painter();
    let (fill, stroke) = if active {
        (Color32::from_rgba_premultiplied(62, 26, 102, 235), Stroke::new(1.2, ACCENT))
    } else if resp.hovered() {
        (Color32::from_rgba_premultiplied(30, 16, 50, 210), Stroke::new(1.0, line_color(60)))
    } else {
        (Color32::TRANSPARENT, Stroke::NONE)
    };
    p.add(Shape::convex_polygon(chamfer_tl_br(rect, 9.0), fill, stroke));
    let col = if active { Color32::WHITE } else if resp.hovered() { TEXT } else { DIM };
    p.text(Pos2::new(rect.left() + 16.0, rect.center().y), egui::Align2::LEFT_CENTER, title, FontId::proportional(18.0), col);
    if let Some(b) = badge {
        let g = p.layout_no_wrap(b, FontId::proportional(13.5), VOID_BG);
        let r = Rect::from_center_size(Pos2::new(rect.right() - 22.0, rect.center().y), Vec2::new((g.size().x + 12.0).max(20.0), 19.0));
        p.rect_filled(r, 9.5, GOOD);
        p.galley(r.center() - g.size() * 0.5, g, VOID_BG);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Thin labelled gauge for HP / FP / stamina.
pub fn vital(ui: &mut egui::Ui, name: &str, cur: i32, max: i32, col: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 27.0), Sense::hover());
    let p = ui.painter();
    p.text(rect.left_top(), egui::Align2::LEFT_TOP, name, FontId::proportional(13.5), DIM);
    p.text(rect.right_top(), egui::Align2::RIGHT_TOP, format!("{cur} / {max}"), FontId::proportional(13.5), TEXT);
    let bar = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - 5.0), Pos2::new(rect.right(), rect.bottom() - 1.0));
    p.rect_filled(bar, 2.0, line_color(34));
    let t = if max > 0 { (cur as f32 / max as f32).clamp(0.0, 1.0) } else { 0.0 };
    if t > 0.0 { p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * t, bar.height())), 2.0, col); }
}

/// Selectable filter chip.
pub fn chip(ui: &mut egui::Ui, on: bool, text: &str, dot: Option<Color32>) -> bool {
    let col = if on { Color32::WHITE } else { DIM };
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(15.5), col);
    let dw = if dot.is_some() { 16.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new((galley.size().x + dw + 22.0).max(46.0), 30.0), Sense::click());
    let p = ui.painter();
    let (fill, stroke) = if on {
        (Color32::from_rgba_premultiplied(76, 32, 126, 232), Stroke::new(1.2, ACCENT))
    } else if resp.hovered() {
        (Color32::from_rgba_premultiplied(36, 20, 62, 224), Stroke::new(1.0, rgba(ACCENT, 170)))
    } else {
        (glass(190), Stroke::new(1.0, line_color(44)))
    };
    p.add(Shape::convex_polygon(chamfer_tl_br(rect, 6.0), fill, stroke));
    let x = rect.center().x - (galley.size().x + dw) * 0.5;
    if let Some(c) = dot { p.circle_filled(Pos2::new(x + 5.0, rect.center().y), 5.0, c); }
    p.galley(Pos2::new(x + dw, rect.center().y - galley.size().y * 0.5), galley, col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
