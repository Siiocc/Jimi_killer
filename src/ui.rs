//! All pages. Layout: sidebar (navigation, vitals, connection) | page | one-line status bar.
//! Pages use fixed full-height panes, so the main action of a page never scrolls out of view.
use super::*;
use crate::theme::{
    area, card, chamfer_btn, chamfer_tl_br, chip, elided, glass, heading, line_color, list_row, nav_item, note, pane, rgba,
    split_footer, switch_at, toggle_switch, vital, Row, ACCENT, BAD, COLD, DIM, GOLD, GOOD, MUTED, ORCHID, ROW_H, TEXT,
};
use eframe::egui::{Align, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2};

const GAP: f32 = 10.0;

fn is_error(l: &str) -> bool { ["失败", "没找到", "缺失", "超时", "错误", "未连接"].iter().any(|k| l.contains(k)) }

/// Two columns: flexible left + `w` px right.
fn split_right(r: Rect, w: f32) -> (Rect, Rect) {
    let x = r.right() - w;
    (Rect::from_min_max(r.min, Pos2::new(x - GAP, r.bottom())), Rect::from_min_max(Pos2::new(x, r.top()), r.max))
}

fn scroll(ui: &mut egui::Ui, salt: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(ui, add);
}

fn hotkey_badge(ui: &mut egui::Ui, vk: u16, idx: usize, binding: &mut Option<(usize, KeyCapture)>) {
    let listening = binding.as_ref().is_some_and(|(b, _)| *b == idx);
    let label = if listening { "按新热键…".to_string() } else { input::vk_name(vk) };
    let (fill, stroke, col) = if listening {
        (Color32::from_rgba_premultiplied(76, 48, 16, 232), Stroke::new(1.4, GOLD), GOLD)
    } else if vk == 0 {
        (Color32::TRANSPARENT, Stroke::new(1.0, line_color(40)), MUTED)
    } else {
        (glass(205), Stroke::new(1.0, rgba(ACCENT, 100)), ORCHID)
    };
    let galley = ui.painter().layout_no_wrap(label, FontId::proportional(14.5), col);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new((galley.size().x + 20.0).max(66.0), 26.0), Sense::click());
    let stroke = if resp.hovered() && !listening { Stroke::new(1.3, ORCHID) } else { stroke };
    ui.painter().add(Shape::convex_polygon(chamfer_tl_br(rect, 6.0), fill, stroke));
    ui.painter().galley(rect.center() - galley.size() * 0.5, galley, col);
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("点击后按下新热键（Esc 取消，Delete / Backspace 清除）");
    if resp.clicked() {
        *binding = if listening { None } else { Some((idx, KeyCapture::begin())) };
    }
}

/// Switch row; the whole row is clickable. `more` is the full explanation shown on hover.
fn switch_row(
    ui: &mut egui::Ui, v: &mut bool, title: &str, sub: &str, more: &str,
    hk: Option<(u16, usize, &mut Option<(usize, KeyCapture)>)>,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 47.0), Sense::click());
    if resp.hovered() { ui.painter().rect_filled(rect, 5.0, rgba(ACCENT, 20)); }
    let changed = resp.clicked();
    if changed { *v = !*v; sound::play(*v); }
    switch_at(ui, Rect::from_center_size(Pos2::new(rect.left() + 32.0, rect.center().y), Vec2::new(46.0, 24.0)), resp.id, *v, resp.hovered());
    let x = rect.left() + 68.0;
    let right = rect.right() - if hk.is_some() { 108.0 } else { 8.0 };
    let p = ui.painter();
    let g = elided(p, title, 17.5, if *v { Color32::WHITE } else { TEXT }, right - x);
    p.galley(Pos2::new(x, rect.top() + 3.0), g, TEXT);
    let g = elided(p, sub, 14.0, if *v { DIM } else { MUTED }, right - x);
    p.galley(Pos2::new(x, rect.bottom() - 4.0 - g.size().y), g, MUTED);
    if let Some((vk, idx, binding)) = hk {
        let r = Rect::from_min_max(Pos2::new(right, rect.top()), Pos2::new(rect.right() - 6.0, rect.bottom()));
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt(("hk", idx)).max_rect(r).layout(Layout::right_to_left(Align::Center)));
        hotkey_badge(&mut c, vk, idx, binding);
    }
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if !more.is_empty() { resp.on_hover_text(more); }
    changed
}

/// label | searchable dropdown filling the row
fn combo(ui: &mut egui::Ui, id: &str, label: &str, list: &List, p: &mut Picker) {
    p.refresh(list, id);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(58.0, 32.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(58.0);
            ui.label(RichText::new(label).size(15.0).color(DIM));
        });
        let cur = list.get(p.sel).map(|e| e.1.as_str()).unwrap_or_default();
        egui::ComboBox::from_id_salt(id)
            .width(ui.available_width())
            .height(430.0)
            .truncate()
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .selected_text(RichText::new(cur).size(15.5).color(if p.sel == 0 { MUTED } else { TEXT }))
            .show_ui(ui, |ui| {
                ui.set_width(ui.available_width().max(400.0));
                let te = ui.add(egui::TextEdit::singleline(&mut p.filter).hint_text("输入关键字筛选").desired_width(f32::INFINITY));
                if ui.memory(|m| m.focused().is_none()) { te.request_focus(); }
                ui.spacing_mut().item_spacing.y = 2.0;
                if p.filtered.is_empty() { note(ui, "没有匹配的条目"); }
                let mut pick = None;
                egui::ScrollArea::vertical().max_height(360.0).show_rows(ui, ROW_H, p.filtered.len(), |ui, range| {
                    for k in range {
                        let i = p.filtered[k];
                        if list_row(ui, Row { title: &list[i].1, selected: p.sel == i, ..Default::default() }).0 { pick = Some(i); }
                    }
                });
                if let Some(i) = pick { p.sel = i; p.filter.clear(); ui.close(); }
            });
    });
}

impl App {
    pub(super) fn ui_shell(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("nav").resizable(false).show_separator_line(false).exact_size(206.0)
            .frame(egui::Frame::new().fill(glass(196)).inner_margin(egui::Margin::symmetric(14, 16)))
            .show(ui, |ui| self.ui_nav(ui));
        egui::Panel::bottom("status").resizable(false).show_separator_line(false).exact_size(if self.log_open { 210.0 } else { 40.0 })
            .frame(egui::Frame::new().fill(glass(224)).inner_margin(egui::Margin::symmetric(16, 5)))
            .show(ui, |ui| self.ui_status(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin::same(12))).show(ui, |ui| {
            let r = ui.available_rect_before_wrap();
            match self.tab {
                Tab::Common => self.ui_common(ui, r),
                Tab::Item => self.ui_item(ui, r),
                Tab::Relic => self.ui_relic(ui, r),
                Tab::Executor => self.ui_exec(ui, r),
                Tab::Summon => self.ui_summon(ui, r),
                Tab::About => self.ui_about(ui, r),
            }
        });
    }

    fn ui_nav(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Jimi_killer").size(27.0).color(Color32::WHITE));
        note(ui, "黑夜君临 1.03.3 · 离线");
        ui.add_space(14.0);
        ui.spacing_mut().item_spacing.y = 4.0;
        let (active, deflect, allies) = {
            let s = self.sh.lock().unwrap();
            let on = [s.lock_hp, s.lock_fp, s.lock_st, s.god, s.inf_skill, s.auto_revive, s.inf_goods, s.immune, s.twiggy_tear, s.fly_mode,
                self.atk_on, self.def_on, self.rune_on].iter().filter(|b| **b).count();
            (on, s.deflect, s.allies.len())
        };
        let num = |n: usize| (n > 0).then(|| n.to_string());
        for (t, name, badge) in [
            (Tab::Common, "常用", num(active)),
            (Tab::Item, "物品与装备", None),
            (Tab::Relic, "遗物", None),
            (Tab::Executor, "自动格挡", deflect.then(|| "开".to_string())),
            (Tab::Summon, "召唤 BOSS", num(allies)),
            (Tab::About, "说明", None),
        ] {
            if nav_item(ui, name, self.tab == t, badge) { self.tab = t; }
        }

        let (pid, missing, hp, fs) = {
            let s = self.sh.lock().unwrap();
            let g = s.game.as_ref();
            (g.map(|g| g.p.pid), g.map_or(0, |g| g.missing.len()), g.and_then(|g| g.hp()), g.and_then(|g| g.fp_st()))
        };
        let mut reconnect = false;
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            let w = ui.available_width();
            reconnect = chamfer_btn(ui, if pid.is_some() { "重新连接" } else { "连接游戏" }, pid.is_none(), Vec2::new(w, 34.0)).clicked();
            ui.add_space(6.0);
            let (col, txt, sub) = match pid {
                Some(p) if missing == 0 => (GOOD, "已连接".to_string(), format!("PID {p}")),
                Some(p) => (BAD, format!("已连接，缺 {missing} 项"), format!("PID {p}")),
                None => (BAD, "未连接游戏".to_string(), "先启动游戏再连接".to_string()),
            };
            note(ui, sub);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 20.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 4.5, col);
                ui.label(RichText::new(txt).size(16.0).color(col));
            });
            if let Some((c, m)) = hp {
                ui.add_space(10.0);
                if let Some((f, fm, st, sm)) = fs {
                    vital(ui, "精力", st, sm, GOOD);
                    vital(ui, "专注", f, fm, COLD);
                }
                vital(ui, "生命", c, m, BAD);
            }
        });
        if reconnect { self.connect(); }
    }

    fn ui_status(&mut self, ui: &mut egui::Ui) {
        let s = self.sh.lock().unwrap();
        let col = |l: &str| if is_error(l) { BAD } else { DIM };
        ui.horizontal(|ui| {
            ui.set_height(30.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if chamfer_btn(ui, if self.log_open { "收起日志" } else { "展开日志" }, false, Vec2::new(84.0, 26.0)).clicked() { self.log_open = !self.log_open; }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if self.log_open {
                        ui.label(RichText::new("运行日志").size(16.0).color(ORCHID));
                    } else if let Some(l) = s.log.last() {
                        ui.add(egui::Label::new(RichText::new(l).size(15.0).color(col(l))).truncate());
                    }
                });
            });
        });
        if self.log_open {
            egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for l in s.log.iter() { ui.label(RichText::new(l).size(15.0).color(col(l))); }
            });
        }
    }

    // ---------- 常用 ----------
    fn ui_common(&mut self, ui: &mut egui::Ui, r: Rect) {
        let (left, right) = split_right(r, (r.width() * 0.44).clamp(370.0, 520.0));
        let mut p = pane(ui, left, "switches");
        self.ui_switches(&mut p);
        let mut c = area(ui, right, "side");
        scroll(&mut c, "side", |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            self.ui_multipliers(ui);
            self.ui_level(ui);
            self.ui_currency(ui);
            self.ui_clear(ui);
        });
    }

    fn ui_switches(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            heading(ui, "开关");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if chamfer_btn(ui, "恢复默认热键", false, Vec2::new(100.0, 26.0)).clicked() {
                    self.binding_hotkey = None;
                    let mut s = self.sh.lock().unwrap();
                    s.hotkeys = DEFAULT_HOTKEYS;
                    s.hotkey_paused = false;
                    s.dirty = true;
                    s.log("已恢复全部默认热键");
                }
            });
        });
        scroll(ui, "sw", |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let b = &mut self.binding_hotkey;
            let mut guard = self.sh.lock().unwrap();
            let s = &mut *guard;
            let hks = s.hotkeys;
            for (v, i, title, sub, more) in [
                (&mut s.lock_hp, HK_LOCK_HP, "锁血", "血量一直满", ""),
                (&mut s.god, HK_GOD, "无敌", "攻击直接穿过身体", "取消受击判定：不掉血、不硬直、不积累异常。\n开着时打不到你，所以自动格挡不会触发。"),
                (&mut s.lock_fp, HK_LOCK_FP, "锁蓝", "专注值一直满", ""),
                (&mut s.lock_st, HK_LOCK_ST, "锁绿", "精力一直满", ""),
                (&mut s.inf_skill, HK_INF_SKILL, "无限大招 / 技艺", "大招槽常满，技艺零冷却", "包含可以多段充能的技艺。"),
                (&mut s.auto_revive, HK_REVIVE, "倒地三秒复活", "倒地后自动满血站起来", "受到致命伤时进入倒地状态，3 秒后自动满血复活。"),
                (&mut s.inf_goods, HK_INF_GOODS, "无限道具", "使用道具不消耗", "圣杯瓶、投掷物、增益道具、复活护符等。"),
                (&mut s.immune, HK_IMMUNE, "免疫异常", "毒、腐败、出血、冻伤等全部免疫", "毒 / 腐败 / 出血 / 死疫 / 冻伤 / 睡眠 / 发狂"),
                (&mut s.twiggy_tear, HK_TWIGGY, "死亡不掉卢恩", "附加细枝破露滴效果", "使用游戏原生的「细枝破露滴」效果和状态图标，死亡不掉卢恩与等级。"),
                (&mut s.fly_mode, HK_FLY, "飞行模式", "悬空移动，按住热键升降", "原生 WASD 水平移动，按住下面的上升 / 下降热键调整高度。"),
            ] {
                if switch_row(ui, v, title, sub, more, Some((hks[i], i, &mut *b))) { s.dirty = true; }
            }
            ui.horizontal_wrapped(|ui| {
                ui.add_space(68.0);
                let lab = |ui: &mut egui::Ui, t: &str| ui.label(RichText::new(t).size(14.5).color(DIM));
                lab(ui, "升");
                hotkey_badge(ui, hks[HK_FLY_UP], HK_FLY_UP, b);
                lab(ui, "降");
                hotkey_badge(ui, hks[HK_FLY_DOWN], HK_FLY_DOWN, b);
                lab(ui, "速度");
                ui.add(egui::DragValue::new(&mut s.fly_speed).range(2.0..=50.0).speed(0.5).suffix(" m/s"));
                if let Some(y) = s.fly_y { ui.label(RichText::new(format!("高度 {y:.1}")).size(14.5).color(GOOD)); }
            });
            if let Some(cd) = s.revive_countdown {
                ui.label(RichText::new(format!("倒地中：{cd:.1} 秒后自动复活…")).size(17.0).color(ORCHID));
            }
            ui.add_space(4.0);
            let (l, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().line_segment([l.left_center(), l.right_center()], Stroke::new(1.0, line_color(38)));
            ui.add_space(2.0);
            if switch_row(ui, &mut self.remember, "记住上次状态", "下次打开自动恢复开关和倍率", "保存在 Jimi_killer.json。热键和物品收藏不受此开关影响，始终保存。", None) {
                s.log(if self.remember { "已开启「记住上次状态」" } else { "已关闭「记住上次状态」（热键与收藏仍保留）" });
            }
        });
    }

    fn ui_multipliers(&mut self, ui: &mut egui::Ui) {
        let connected = self.sh.lock().unwrap().game.is_some();
        card(ui, "倍率", |ui| {
            for (k, (name, sub, pre)) in [("攻击", "你造成的伤害", "× "), ("防御", "受到的伤害", "÷ "), ("卢恩", "击杀和拾取获得", "× ")].into_iter().enumerate() {
                let (mut on, mut v) = match k { 0 => (self.atk_on, self.atk_mul), 1 => (self.def_on, self.def_mul), _ => (self.rune_on, self.rune_mul) };
                let (mut toggled, mut settled) = (false, true);
                ui.horizontal(|ui| {
                    toggled = toggle_switch(ui, &mut on).changed();
                    ui.label(RichText::new(name).size(17.5).color(if on { Color32::WHITE } else { TEXT }));
                    note(ui, sub);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let d = ui.add_sized([88.0, 30.0], egui::DragValue::new(&mut v).range(0.1..=100.0).speed(0.05).max_decimals(2).prefix(pre))
                            .on_hover_text("左右拖动或点击输入，开启时改完立即生效");
                        settled = !d.dragged() && !d.has_focus();
                    });
                });
                match k { 0 => self.atk_mul = v, 1 => self.def_mul = v, _ => self.rune_mul = v }
                if toggled {
                    let ok = self.set_mul(k, on);
                    sound::play(on && ok);
                } else if on && connected && settled && self.applied[k] != v {
                    self.set_mul(k, true);
                }
            }
        });
    }

    fn ui_level(&mut self, ui: &mut egui::Ui) {
        let (cur, cap) = self.with_game(|g| Ok((g.level(), g.level_cap()))).unwrap_or((None, None));
        let cap = cap.unwrap_or(30); // not connected / params not loaded yet: keep the saved target
        let mut want: Option<i32> = None;
        card(ui, "等级", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(cur.map_or("Lv. –".into(), |v| format!("Lv. {v}"))).size(23.0).color(if cur.is_some() { TEXT } else { MUTED }));
                ui.add_space(4.0);
                for (t, d) in [("－", -1), ("＋", 1)] {
                    if chamfer_btn(ui, t, false, Vec2::new(38.0, 30.0)).clicked() { want = cur.map(|c| (c + d).clamp(1, cap)); }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if chamfer_btn(ui, "设定", false, Vec2::new(56.0, 30.0)).clicked() { want = Some(self.level_input); }
                    ui.add_sized([70.0, 30.0], egui::DragValue::new(&mut self.level_input).range(1..=cap).prefix("Lv. "));
                });
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = if cap >= 30 { 4.0 } else { 6.0 };
                let presets: &[i32] = if cap >= 30 { &[1, 10, 15, 20, 25, 30] } else { &[1, 5, 10, 12, 15] };
                for &lv in presets {
                    if chip(ui, cur == Some(lv), &if lv == cap { format!("{cap} 满级") } else { lv.to_string() }, None) { want = Some(lv); }
                }
            });
            note(ui, "属性、血蓝精上限会同步重算并回满");
        });
        if let Some(lv) = want {
            let lv = lv.clamp(1, cap);
            self.level_input = lv;
            let r = self.with_game(|g| g.set_level(lv));
            sound::play(r.is_ok());
            self.report(r, |v| format!("等级已设为 Lv.{v}（属性与血蓝精上限已同步更新）"));
        }
    }

    fn ui_currency(&mut self, ui: &mut egui::Ui) {
        let cur = self.with_game(|g| Ok(g.runes())).ok().flatten();
        card(ui, "货币", |ui| {
            let label = |ui: &mut egui::Ui, t: &str, sub: &str| {
                ui.label(RichText::new(t).size(16.5).color(TEXT));
                if !sub.is_empty() { ui.label(RichText::new(sub).size(16.5).color(ORCHID)); }
            };
            ui.horizontal(|ui| {
                label(ui, "当前卢恩", &cur.map_or("–".into(), |v| v.to_string()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if chamfer_btn(ui, "设为", false, Vec2::new(56.0, 30.0)).clicked() {
                        let v = self.runes_input;
                        let r = self.with_game(|g| if g.set_runes(v) { Ok(()) } else { Err("写入失败（还没进入游戏？）".into()) });
                        self.report(r, |_| format!("卢恩设为 {v}"));
                    }
                    ui.add_sized([112.0, 30.0], egui::DragValue::new(&mut self.runes_input).range(0..=99_999_999));
                });
            });
            for (i, name) in ["卢恩", "暗痕", "君王印记"].into_iter().enumerate() {
                ui.horizontal(|ui| {
                    label(ui, name, "");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if chamfer_btn(ui, "增加", false, Vec2::new(56.0, 30.0)).clicked() {
                            let a = self.add_amount[i];
                            let r = self.with_game(|g| g.add_currency(i, a));
                            self.report(r, |_| format!("{name} {a:+}"));
                        }
                        ui.add_sized([112.0, 30.0], egui::DragValue::new(&mut self.add_amount[i]).range(-9_999_999..=9_999_999));
                    });
                });
            }
        });
    }

    fn ui_clear(&mut self, ui: &mut egui::Ui) {
        let (mode, vk) = {
            let s = self.sh.lock().unwrap();
            (s.game.as_ref().and_then(|g| g.game_mode()), s.hotkeys[HK_CLEAR])
        };
        let mut go = false;
        card(ui, "一键通关", |ui| {
            ui.horizontal(|ui| {
                go = ui.add_enabled_ui(mode == Some(2), |ui| chamfer_btn(ui, "立即通关本局", true, Vec2::new(140.0, 34.0))).inner.clicked();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| hotkey_badge(ui, vk, HK_CLEAR, &mut self.binding_hotkey));
            });
            note(ui, match mode {
                Some(2) => "正在出击，点击后直接进入胜利结算并发放奖励",
                Some(1) => "当前在圆桌厅堂，出击后可用",
                Some(_) => "当前不在出击中",
                None => "连接游戏并出击后可用",
            });
        });
        if go {
            let r = self.with_game(|g| g.instant_clear());
            sound::play(r.is_ok());
            self.report(r, |m| m);
        }
    }

    // ---------- 物品 ----------
    fn ui_item(&mut self, ui: &mut egui::Ui, r: Rect) {
        let (left, right) = split_right(r, (r.width() * 0.34).clamp(300.0, 400.0));
        let mut fav_log: Option<String> = None;
        let (l, favs, ver) = (&self.lists, &mut self.favorites, &mut self.fav_ver);
        let mut cat = self.cat;
        let mut top = area(ui, Rect::from_min_size(left.min, Vec2::new(left.width(), 34.0)), "cats");
        top.horizontal(|ui| {
            for (c, n) in [(ItemCat::Weapon, "武器"), (ItemCat::Talisman, "护符"), (ItemCat::Goods, "道具")] {
                if chamfer_btn(ui, n, cat == c, Vec2::new(92.0, 32.0)).clicked() { cat = c; }
            }
        });
        let body = Rect::from_min_max(left.min + Vec2::new(0.0, 34.0 + GAP), left.max);
        let sel = match self.cat {
            ItemCat::Weapon => browser(ui, body, "w", &l.weapons, &l.weapon_cats, &mut self.wb, favs, ver, &mut fav_log),
            ItemCat::Talisman => browser(ui, body, "t", &l.talismans, &l.talisman_cats, &mut self.tb, favs, ver, &mut fav_log),
            ItemCat::Goods => browser(ui, body, "g", &l.goods, &l.goods_cats, &mut self.gb, favs, ver, &mut fav_log),
        };
        if let Some(m) = fav_log { self.sh.lock().unwrap().log(m); }

        let mut p = pane(ui, right, "inject");
        match &sel {
            Some((id, n)) => {
                p.add(egui::Label::new(RichText::new(n).size(20.0).color(ORCHID)).truncate()).on_hover_text(n);
                note(&mut p, format!("ID {id} · {id:08X}"));
            }
            None => { heading(&mut p, "还没选物品"); note(&mut p, "在左边列表里点选一项"); }
        }
        p.add_space(6.0);
        let (mut b, mut f) = split_footer(&mut p, 72.0);
        scroll(&mut b, "cfg", |ui| match self.cat {
            ItemCat::Weapon => {
                ui.label(RichText::new("强化等级").size(15.0).color(DIM));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    for (i, t) in self.lists.weapon_tiers.iter().enumerate() { if chip(ui, self.tier == i, &t.1, None) { self.tier = i; } }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("武器词条").size(15.0).color(DIM));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for i in (0..3).rev() { if chip(ui, self.eff_tier == i, &format!("+{i}"), None) { self.eff_tier = i; } }
                        ui.label(RichText::new("等级").size(14.0).color(MUTED));
                    });
                });
                for k in 0..3 { combo(ui, &format!("eff{k}"), &format!("词条 {}", k + 1), &self.lists.weapon_effects, &mut self.eff[k]); }
                ui.add_space(6.0);
                combo(ui, "art", "战技", &self.lists.weapon_arts, &mut self.art);
                combo(ui, "mag0", "法术 1", &self.lists.magic_skills, &mut self.mag[0]);
                combo(ui, "mag1", "法术 2", &self.lists.magic_skills, &mut self.mag[1]);
                note(ui, "法术只对法杖 / 圣印记生效");
            }
            ItemCat::Goods => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("数量").size(15.0).color(DIM));
                    for q in [1, 3, 5, 8] { if chip(ui, self.qty == q, &q.to_string(), None) { self.qty = q; } }
                    ui.add_sized([56.0, 30.0], egui::DragValue::new(&mut self.qty).range(1..=8));
                });
            }
            ItemCat::Talisman => note(ui, "护符没有可调属性，直接注入即可"),
        });
        let w = f.available_width();
        if f.add_enabled_ui(sel.is_some(), |ui| chamfer_btn(ui, "注入", true, Vec2::new(w, 38.0))).inner.clicked() {
            if let Some((id, name)) = sel { self.do_inject(id, name); }
        }
        note(&mut f, match self.cat {
            ItemCat::Weapon => "放进空武器栏，满了就替换右手第 2 把",
            ItemCat::Talisman => "放进护符栏",
            ItemCat::Goods => "放进背包，一次最多 8 个",
        });
        self.cat = cat;
    }

    fn do_inject(&mut self, id: i64, name: String) {
        let g = |l: &List, p: &Picker| l.get(p.sel).map_or(-1, |e| e.0 as i32);
        let w = self.cat == ItemCat::Weapon;
        let req = ItemReq {
            id,
            upgrade: if w { self.lists.weapon_tiers.get(self.tier).map_or(0, |t| t.0 as u32) } else { 0 },
            effects: if w { [0, 1, 2].map(|k| g(&self.lists.weapon_effects, &self.eff[k])) } else { [-1; 3] },
            effect_tier: self.eff_tier,
            art: if w { g(&self.lists.weapon_arts, &self.art) } else { -1 },
            magic1: if w { g(&self.lists.magic_skills, &self.mag[0]) } else { -1 },
            magic2: if w { g(&self.lists.magic_skills, &self.mag[1]) } else { -1 },
            qty: self.qty, slot: AUTO_SLOT,
        };
        let r = self.with_game(|g| g.inject_item(&req));
        self.report(r, |m| format!("{name}：{m}"));
    }

    // ---------- 遗物 ----------
    fn ui_relic(&mut self, ui: &mut egui::Ui, r: Rect) {
        let (left, right) = split_right(r, (r.width() * 0.42).clamp(340.0, 500.0));
        let mut p = pane(ui, left, "relics");
        let picked = relic_browser(&mut p, &self.lists.relics, &mut self.rb);

        let mut p = pane(ui, right, "relic_cfg");
        match picked {
            Some(i) => {
                let r = &self.lists.relics[i];
                let (t, c) = RELIC_COLORS.get(r.color as usize).copied().unwrap_or(("?", DIM));
                p.horizontal(|ui| {
                    let (d, _) = ui.allocate_exact_size(Vec2::new(12.0, 24.0), Sense::hover());
                    ui.painter().circle_filled(d.center(), 6.0, c);
                    ui.add(egui::Label::new(RichText::new(&r.name).size(20.0).color(ORCHID)).truncate());
                });
                note(&mut p, format!("{t}色 · {} · ID {}", if r.deep { "深夜" } else { "普通" }, r.id));
            }
            None => { heading(&mut p, "还没选遗物"); note(&mut p, "在左边列表里点选一个"); }
        }
        p.add_space(6.0);
        let (mut b, mut f) = split_footer(&mut p, 92.0);
        scroll(&mut b, "rcfg", |ui| {
            for k in 0..3 {
                combo(ui, &format!("ra{k}"), &format!("词条 {}", k + 1), &self.lists.relic_effects, &mut self.rattr[k]);
                combo(ui, &format!("rd{k}"), "负面", &self.lists.relic_debuffs, &mut self.rdeb[k]);
                ui.add_space(8.0);
            }
            note(ui, "负面词条给深夜遗物用，普通遗物留空即可");
        });
        let w = f.available_width();
        if f.add_enabled_ui(picked.is_some(), |ui| chamfer_btn(ui, "注入遗物", true, Vec2::new(w, 38.0))).inner.clicked() {
            let id = |l: &List, p: &Picker| l.get(p.sel).map_or(-1, |e| e.0 as i32);
            let relic = picked.map_or(-1, |i| self.lists.relics[i].id as i32);
            let attrs = [0, 1, 2].map(|k| id(&self.lists.relic_effects, &self.rattr[k]));
            let deb = [0, 1, 2].map(|k| id(&self.lists.relic_debuffs, &self.rdeb[k]));
            let r = self.with_game(|g| g.inject_relic(relic, attrs, deb));
            self.report(r, |m| m);
        }
        f.label(RichText::new("带非法词条的遗物不要带去正版联机，建议先备份 %APPDATA%\\Nightreign").size(14.0).color(BAD));
    }

    // ---------- 自动格挡 ----------
    fn ui_exec(&mut self, ui: &mut egui::Ui, r: Rect) {
        let mut c = area(ui, Rect::from_min_size(r.min, Vec2::new(r.width().min(760.0), r.height())), "exec");
        let sh = self.sh.clone();
        let mut guard = sh.lock().unwrap();
        let s = &mut *guard;
        scroll(&mut c, "exec", |ui| {
            card(ui, "自动格挡", |ui| {
                let vk = s.hotkeys[HK_DEFLECT];
                if switch_row(ui, &mut s.deflect, "自动格挡 / 弹刀", "被打中的瞬间自动完美弹刀", "", Some((vk, HK_DEFLECT, &mut self.binding_hotkey))) { s.dirty = true; }
                if switch_row(ui, &mut s.dcfg.deflect_unblockable, "连不可格挡的攻击也弹", "掉落、毒、出血等非攻击伤害始终跳过", "", None) { s.dirty = true; }
                if s.god && s.deflect {
                    ui.label(RichText::new("无敌开着时攻击打不到你，自动格挡不会触发").size(15.0).color(GOLD));
                }
            });
            ui.add_space(2.0);
            card(ui, "运行状态", |ui| {
                ui.horizontal(|ui| {
                    let on = s.dinfo.hooked;
                    let (d, _) = ui.allocate_exact_size(Vec2::new(12.0, 24.0), Sense::hover());
                    ui.painter().circle_filled(d.center(), 5.0, if on { GOOD } else { MUTED });
                    ui.label(RichText::new(if on { "正在生效" } else { "未生效" }).size(17.0).color(if on { GOOD } else { DIM }));
                    ui.add_space(16.0);
                    ui.label(RichText::new(format!("已格挡 {} 次", s.dinfo.count)).size(17.0).color(TEXT));
                    if chamfer_btn(ui, "清零", false, Vec2::new(56.0, 28.0)).clicked() {
                        if let Some(g) = s.game.as_ref() { g.reset_deflect_count(); }
                        s.dinfo.count = 0;
                    }
                });
                if let Some(err) = &s.dinfo.last_err { ui.label(RichText::new(format!("上次错误：{err}")).color(BAD)); }
            });
            ui.add_space(2.0);
            card(ui, "说明", |ui| {
                for t in [
                    "360° 全方向生效，不掉血、不耗精力，保留火花、音效和对敌人的架势伤害。",
                    "不模拟键盘鼠标，不占用按键，游戏在后台也有效。",
                    "执行者拔出诅咒刀时触发金光完美弹刀并正常充能，其他角色触发对应的格挡动作。",
                    "关闭开关或退出修改器时自动还原。",
                ] { ui.label(RichText::new(t).size(15.5).color(DIM)); }
            });
        });
    }

    // ---------- 召唤 ----------
    fn summon(&mut self, npc: i32, think: i32, name: String) {
        let mut s = self.sh.lock().unwrap();
        if s.pending_spawn.is_some() { s.log("上一个召唤还在加载中，请稍等"); return; }
        let r = match s.game.as_mut() {
            None => Err("未连接游戏".to_string()),
            Some(g) => match g.player().and_then(|p| g.chr_pos(p)) {
                None => Err("读不到玩家位置（先进入游戏）".into()),
                Some(p) => g.request_spawn(npc, think, [p[0] + 2.0, p[1] + 0.5, p[2] + 2.0]),
            },
        };
        match r {
            Ok(()) => {
                s.pending_spawn = Some((npc, name.clone(), Instant::now()));
                s.log(format!("正在召唤「{name}」（c{:04} · NpcParam {npc}），首次加载模型可能要几秒…", npc / 10000));
            }
            Err(e) => s.log(format!("召唤失败：{e}")),
        }
    }

    fn ui_summon(&mut self, ui: &mut egui::Ui, r: Rect) {
        let (left, right) = split_right(r, (r.width() * 0.42).clamp(350.0, 480.0));
        let pending = self.sh.lock().unwrap().pending_spawn.is_some();
        let mut go: Option<(i32, i32, String)> = None;

        let mut p = pane(ui, left, "bosses");
        p.horizontal(|ui| {
            heading(ui, "选择 BOSS");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.boss_filter).hint_text("搜索全部名字 / 编号").desired_width(190.0));
            });
        });
        let f = self.boss_filter.trim().to_lowercase();
        p.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
            for (i, g) in BOSS_GROUPS.iter().enumerate() {
                if chip(ui, f.is_empty() && self.boss_group == i, g, None) { self.boss_group = i; self.boss_filter.clear(); }
            }
        });
        let shown: Vec<usize> = (0..self.lists.bosses.len()).filter(|&i| {
            let b = &self.lists.bosses[i];
            if f.is_empty() { b.group == BOSS_GROUPS[self.boss_group] }
            else { b.name.to_lowercase().contains(&f) || b.npc.to_string().contains(&f) || format!("c{:04}", b.npc / 10000).contains(&f) }
        }).collect();
        let (mut b, mut foot) = split_footer(&mut p, 66.0);
        b.spacing_mut().item_spacing.y = 2.0;
        if shown.is_empty() { note(&mut b, "没有匹配的 BOSS"); }
        egui::ScrollArea::vertical().id_salt("bosses").auto_shrink([false, false]).show_rows(&mut b, ROW_H, shown.len(), |ui, range| {
            for k in range {
                let i = shown[k];
                let b = &self.lists.bosses[i];
                let meta = format!("HP {} · c{:04}", b.hp, b.npc / 10000);
                if list_row(ui, Row { title: &b.name, meta: &meta, selected: self.boss_sel == Some(i), ..Default::default() }).0 { self.boss_sel = Some(i); }
            }
        });
        let sel = self.boss_sel.and_then(|i| self.lists.bosses.get(i));
        foot.with_layout(Layout::right_to_left(Align::Min), |ui| {
            let ok = sel.is_some() && !pending;
            if ui.add_enabled_ui(ok, |ui| chamfer_btn(ui, if pending { "加载中…" } else { "召唤到身边" }, true, Vec2::new(140.0, 42.0))).inner.clicked() {
                go = sel.map(|b| (b.npc, b.think, b.name.clone()));
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                match sel {
                    Some(b) => {
                        ui.add(egui::Label::new(RichText::new(&b.name).size(18.5).color(ORCHID)).truncate());
                        note(ui, format!("NpcParam {} · {}", b.npc, b.group));
                    }
                    None => note(ui, "点选一个 BOSS"),
                }
            });
        });

        let mut c = area(ui, right, "allies");
        scroll(&mut c, "allies", |ui| {
            self.ui_allies(ui);
            ui.add_space(2.0);
            self.ui_recruit(ui);
            ui.add_space(2.0);
            card(ui, "按编号召唤", |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("NpcParam").size(15.0).color(DIM));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add_enabled_ui(!pending && self.custom_npc >= 10000, |ui| chamfer_btn(ui, "召唤", false, Vec2::new(56.0, 30.0))).inner.clicked() {
                            let think = if self.custom_think > 0 { self.custom_think } else { self.custom_npc };
                            go = Some((self.custom_npc, think, self.lists.npc_name(self.custom_npc)));
                        }
                        ui.add_sized([130.0, 30.0], egui::DragValue::new(&mut self.custom_npc).range(0..=999_999_999).speed(0));
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("思考 ID").size(15.0).color(DIM));
                    note(ui, "0 = 同上");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(64.0);
                        ui.add_sized([130.0, 30.0], egui::DragValue::new(&mut self.custom_think).range(0..=999_999_999).speed(0));
                    });
                });
            });
        });
        if let Some((npc, think, name)) = go { self.summon(npc, think, name); }
    }

    fn ui_allies(&mut self, ui: &mut egui::Ui) {
        let mut guard = self.sh.lock().unwrap();
        let s = &mut *guard;
        card(ui, "我的队友", |ui| {
            switch_row(ui, &mut s.ally_god, "队友无敌", "召唤和策反来的都不会受伤", "", None);
            switch_row(ui, &mut s.ally_follow, "跟随我", "离太远时自动传送到身边", "", None);
            if s.ally_follow {
                ui.horizontal(|ui| {
                    ui.add_space(58.0);
                    ui.label(RichText::new("距离").size(14.5).color(DIM));
                    ui.add(egui::Slider::new(&mut s.follow_dist, 8.0..=80.0).fixed_decimals(0).trailing_fill(true).suffix(" 米"));
                });
            }
            if s.allies.is_empty() { note(ui, "还没有队友，召唤 BOSS 或策反附近的敌人"); }
            let (mut dismiss, mut pull) = (None, None);
            for (i, a) in s.allies.iter().enumerate() {
                let (hp, max) = s.game.as_ref().map_or((0, 0), |g| (g.chr_hp(a.chr).unwrap_or(0), g.chr_max_hp(a.chr).unwrap_or(0)));
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if chamfer_btn(ui, "解散", false, Vec2::new(54.0, 28.0)).on_hover_text(if a.spawned { "召唤来的会消失" } else { "策反来的会恢复敌对" }).clicked() { dismiss = Some(i); }
                        if chamfer_btn(ui, "拉过来", false, Vec2::new(64.0, 28.0)).clicked() { pull = Some(i); }
                        ui.with_layout(Layout::top_down(Align::Min), |ui| vital(ui, &a.name, hp, max, GOOD));
                    });
                });
            }
            if s.allies.len() > 1 && chamfer_btn(ui, "全部解散", false, Vec2::new(90.0, 28.0)).clicked() {
                let all = std::mem::take(&mut s.allies);
                if let Some(g) = s.game.as_mut() { for a in &all { g.dismiss(a); } }
                s.log(format!("已解散全部 {} 个队友", all.len()));
                return;
            }
            if let Some(i) = pull { if let Some(g) = s.game.as_ref() { g.bring_to_player(s.allies[i].chr); } }
            if let Some(i) = dismiss {
                let a = s.allies.remove(i);
                if let Some(g) = s.game.as_mut() { g.dismiss(&a); }
                s.log(format!("已解散「{}」", a.name));
            }
        });
    }

    fn ui_recruit(&mut self, ui: &mut egui::Ui) {
        let mut s = self.sh.lock().unwrap();
        card(ui, "策反附近的敌人", |ui| {
            if s.nearby.is_empty() {
                note(ui, if s.game.is_some() { "80 米内没有可策反的敌人" } else { "连接游戏后显示 80 米内的敌人" });
            }
            let mut pick: Option<Near> = None;
            for n in &s.nearby {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if chamfer_btn(ui, "策反", false, Vec2::new(54.0, 28.0)).clicked() { pick = Some(n.clone()); }
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            vital(ui, &format!("{} · {:.0} 米", self.lists.npc_name(n.npc), n.dist), n.hp, n.max_hp, BAD)
                        });
                    });
                });
            }
            if let Some(n) = pick {
                let name = self.lists.npc_name(n.npc);
                let r = match s.game.as_mut() { Some(g) => g.recruit(n.chr, name.clone(), false), None => Err("未连接游戏".into()) };
                match r {
                    Ok(a) => { s.allies.push(a); s.log(format!("已策反「{name}」")); }
                    Err(e) => s.log(format!("策反「{name}」失败：{e}")),
                }
            }
        });
    }

    // ---------- 说明 ----------
    fn ui_about(&mut self, ui: &mut egui::Ui, r: Rect) {
        let mut c = area(ui, Rect::from_min_size(r.min, Vec2::new(r.width().min(860.0), r.height())), "about");
        scroll(&mut c, "about", |ui| {
            card(ui, "使用说明", |ui| {
                for (h, t) in [
                    ("连接", "先用 HajimiMod 启动游戏并进圆桌厅，再打开本程序，或点左下角「连接游戏」。"),
                    ("热键", "点开关右边的按键就能改，支持组合键和鼠标侧键。Esc 取消，Delete 清除。数字键兼容主键盘与小键盘。"),
                    ("倍率", "打开开关即生效，之后改数值也会立即生效。"),
                    ("物品", "列表包含 HajimiMod（NRCombo 2.8.1）新增的武器、护符、道具和遗物，不开 MOD 时这些无效。点 ☆ 收藏常用物品。"),
                    ("召唤", "在身边生成所选 BOSS 并编入你的阵营，也可以策反附近的敌人。解散时，召唤来的会消失，策反来的恢复敌对。"),
                    ("保存", "热键和收藏始终保存在 Jimi_killer.json。打开「记住上次状态」后，开关和倍率也会保存。"),
                    ("退出", "关闭本程序会自动还原倍率、无敌、飞行、自动格挡等全部修改。"),
                ] {
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new(h).size(16.0).color(ORCHID));
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(RichText::new(t).size(16.0).color(TEXT)).wrap());
                    });
                }
                ui.add_space(4.0);
                ui.label(RichText::new("仅限离线游玩，不要用于正版联机。").size(16.0).color(BAD));
            });
            ui.add_space(2.0);
            let s = self.sh.lock().unwrap();
            if let Some(g) = s.game.as_ref() {
                card(ui, "特征码地址", |ui| {
                    egui::CollapsingHeader::new(RichText::new(format!("模块基址 0x{:X}，缺失 {} 项", g.p.base, g.missing.len())).size(15.0).color(DIM)).show(ui, |ui| {
                        let b = g.b;
                        for (n, v) in [("WorldChrMan", b.world_chr_man), ("GameDataMan", b.game_data_man), ("SoloParamRepository", b.solo_param), ("CSGaitem", b.cs_gaitem), ("MapItemMan", b.map_item_man), ("TlsDefaultCtx", b.tls_ctx), ("TlsMainObj", b.tls_main_obj), ("TlsIndex", b.tls_index), ("ItemInject", b.item_inject), ("Relic1", b.relic1), ("Relic2", b.relic2), ("Relic3", b.relic3), ("AddRunes", b.soul), ("AddMurk", b.murk), ("AddSigil", b.sigil), ("GuardCheck", b.guard_check), ("AddSpEffect", b.add_sp_effect), ("RemoveSpEffect", b.remove_sp_effect), ("EventFlag", b.event_flag), ("SetEventFlag", b.set_event_flag), ("GameFlowMan", b.game_flow_man), ("SetLevel", b.set_level), ("SyncLevel", b.sync_level), ("UpdateEquip", b.update_equip), ("SyncChrStats", b.sync_chr_stats), ("PhysicsWrite", b.phys_write)] {
                            ui.label(RichText::new(format!("{n:<20} {}", if v == 0 { "未找到".to_string() } else { format!("nightreign.exe+{:X}", v - g.p.base) })).monospace().size(14.0).color(DIM));
                        }
                    });
                });
            }
        });
    }
}

/// category list | series (expandable) → variants. Rows are virtualized.
#[allow(clippy::too_many_arguments)]
fn browser(
    ui: &mut egui::Ui, r: Rect, salt: &str, ws: &[Weapon], cats: &[(String, usize)], wb: &mut WeaponBrowser,
    favs: &mut BTreeSet<i64>, fav_ver: &mut u64, fav_log: &mut Option<String>,
) -> Option<(i64, String)> {
    let cw = 158.0;
    let mut p = pane(ui, Rect::from_min_size(r.min, Vec2::new(cw, r.height())), &format!("{salt}cats"));
    p.spacing_mut().item_spacing.y = 2.0;
    scroll(&mut p, "cats", |ui| {
        if list_row(ui, Row { title: "全部", meta: &ws.len().to_string(), selected: wb.cat.is_none(), ..Default::default() }).0 { wb.cat = None; }
        for (c, n) in cats {
            let on = wb.cat.as_deref() == Some(c.as_str());
            if list_row(ui, Row { title: c, meta: &n.to_string(), selected: on, ..Default::default() }).0 { wb.cat = Some(c.clone()); }
        }
    });

    let mut p = pane(ui, Rect::from_min_max(Pos2::new(r.left() + cw + GAP, r.top()), r.max), &format!("{salt}list"));
    let fav_cnt = ws.iter().filter(|w| favs.contains(&w.id)).count();
    p.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if chip(ui, wb.mod_only, "MOD", None) { wb.mod_only = !wb.mod_only; }
            if chip(ui, wb.fav_only, &format!("★ {fav_cnt}"), None) { wb.fav_only = !wb.fav_only; if wb.fav_only { wb.cat = None; } }
            ui.add_sized([ui.available_width(), 30.0], egui::TextEdit::singleline(&mut wb.filter).hint_text("搜索名字 / ID"));
        });
    });
    wb.refresh(ws, favs, *fav_ver);

    // flatten: (family index, Some(item)) — searches with few results open automatically
    let total: usize = wb.families.iter().map(|f| f.2.len()).sum();
    let auto = !wb.filter.trim().is_empty() && total <= 80;
    let mut rows: Vec<(usize, Option<usize>)> = vec![];
    for (k, (fam, _, m)) in wb.families.iter().enumerate() {
        if m.len() == 1 { rows.push((k, Some(m[0]))); continue; }
        rows.push((k, None));
        if auto != wb.open.contains(fam) { rows.extend(m.iter().map(|&i| (k, Some(i)))); }
    }
    p.spacing_mut().item_spacing.y = 2.0;
    if rows.is_empty() { note(&mut p, if wb.fav_only { "还没有收藏，点物品左边的 ☆ 收藏" } else { "没有匹配的物品" }); }
    egui::ScrollArea::vertical().id_salt("rows").auto_shrink([false, false]).show_rows(&mut p, ROW_H, rows.len(), |ui, range| {
        for &(k, item) in &rows[range] {
            let (fam, name, m) = &wb.families[k];
            match item {
                None => {
                    let fav = m.iter().any(|&i| favs.contains(&ws[i].id));
                    let meta = format!("{} 种{}", m.len(), if m.iter().any(|&i| ws[i].is_mod) { " · 含 MOD" } else { "" });
                    let open = auto != wb.open.contains(fam);
                    if list_row(ui, Row { title: name, meta: &meta, open: Some(open), color: fav.then_some(GOLD), ..Default::default() }).0
                        && !wb.open.remove(fam) { wb.open.insert(*fam); }
                }
                Some(i) => {
                    let w = &ws[i];
                    let on = favs.contains(&w.id);
                    let (hit, star) = list_row(ui, Row {
                        title: &w.name, meta: if w.is_mod { "MOD" } else { "" }, selected: wb.sel == Some(i),
                        indent: if m.len() > 1 { 20.0 } else { 0.0 }, star: Some(on), ..Default::default()
                    });
                    if hit { wb.sel = Some(i); }
                    if star {
                        if on { favs.remove(&w.id); } else { favs.insert(w.id); }
                        *fav_log = Some(format!("{}：{}", if on { "☆ 已取消收藏" } else { "★ 已收藏" }, w.name));
                        *fav_ver = fav_ver.wrapping_add(1);
                    }
                }
            }
        }
    });
    wb.sel.filter(|&i| i < ws.len()).map(|i| (ws[i].id, ws[i].name.clone()))
}

const RELIC_COLORS: [(&str, Color32); 5] = [
    ("红", Color32::from_rgb(0xF0, 0x5A, 0x5A)), ("蓝", Color32::from_rgb(0x5A, 0x9C, 0xF5)),
    ("黄", Color32::from_rgb(0xF2, 0xC2, 0x4E)), ("绿", Color32::from_rgb(0x6C, 0xD6, 0x84)),
    ("白", Color32::from_rgb(0xEE, 0xEE, 0xEE)),
];

pub(super) struct RelicBrowser { origin: u8, kind: u8, color: Option<u8>, filter: String, key: String, shown: Vec<usize>, pub(super) sel: Option<usize> }
impl RelicBrowser {
    pub(super) fn new() -> Self { Self { origin: 0, kind: 0, color: None, filter: String::new(), key: "\u{0}".into(), shown: vec![], sel: None } }
    fn refresh(&mut self, rs: &[Relic]) {
        let key = format!("{}{}{:?}\u{1}{}", self.origin, self.kind, self.color, self.filter);
        if key == self.key { return; }
        self.key = key;
        let f = self.filter.trim().to_lowercase();
        self.shown = (0..rs.len()).filter(|&i| {
            let r = &rs[i];
            (self.origin == 0 || (self.origin == 2) == r.is_mod)
                && (self.kind == 0 || (self.kind == 2) == r.deep)
                && self.color.is_none_or(|c| c == r.color)
                && (f.is_empty() || r.name.to_lowercase().contains(&f) || r.id.to_string().contains(&f))
        }).collect();
    }
}

fn relic_browser(ui: &mut egui::Ui, rs: &[Relic], rb: &mut RelicBrowser) -> Option<usize> {
    ui.horizontal(|ui| {
        heading(ui, "选择遗物");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(egui::TextEdit::singleline(&mut rb.filter).hint_text("搜索名字 / ID").desired_width(190.0));
        });
    });
    // clicking an active chip clears that filter
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        for (i, (t, c)) in RELIC_COLORS.iter().enumerate() {
            let on = rb.color == Some(i as u8);
            if chip(ui, on, t, Some(*c)) { rb.color = if on { None } else { Some(i as u8) }; }
        }
        ui.add_space(8.0);
        for (v, t) in [(1, "普通"), (2, "深夜")] { if chip(ui, rb.kind == v, t, None) { rb.kind = if rb.kind == v { 0 } else { v }; } }
        ui.add_space(8.0);
        for (v, t) in [(1, "原版"), (2, "MOD")] { if chip(ui, rb.origin == v, t, None) { rb.origin = if rb.origin == v { 0 } else { v }; } }
    });
    rb.refresh(rs);
    note(ui, format!("{} 个，再点一次筛选可取消", rb.shown.len()));
    ui.spacing_mut().item_spacing.y = 2.0;
    egui::ScrollArea::vertical().id_salt("relics").auto_shrink([false, false]).show_rows(ui, ROW_H, rb.shown.len(), |ui, range| {
        for k in range {
            let i = rb.shown[k];
            let r = &rs[i];
            let c = RELIC_COLORS.get(r.color as usize).map_or(DIM, |c| c.1);
            let meta = format!("{}{} · {}", if r.is_mod { "MOD · " } else { "" }, if r.deep { "深夜" } else { "普通" }, r.id);
            if list_row(ui, Row { title: &r.name, meta: &meta, dot: Some(c), selected: rb.sel == Some(i), ..Default::default() }).0 { rb.sel = Some(i); }
        }
    });
    rb.sel.filter(|&i| i < rs.len())
}
