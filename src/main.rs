#![windows_subsystem = "windows"]
mod asm;
mod config;
mod game;
mod input;
mod mem;
mod sound;
mod theme;

use eframe::egui;
use game::{Game, ItemReq, AUTO_SLOT};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DATA: &str = include_str!("../data/items.json");

type List = Vec<(i64, String)>;

pub struct Weapon { id: i64, name: String, cat: String, family: i64, is_mod: bool }
pub struct Relic { id: i64, name: String, color: u8, deep: bool, is_mod: bool }

fn load_entries(v: &serde_json::Value, key: &str, cat_key: &str) -> (Vec<Weapon>, Vec<(String, usize)>) {
    let es: Vec<Weapon> = v[key].as_array().unwrap().iter().map(|e| Weapon {
        id: e[0].as_i64().unwrap(),
        name: e[1].as_str().unwrap().replace("&apos;", "'").replace("&amp;", "&"),
        cat: e[2].as_str().unwrap().to_string(),
        family: e[3].as_i64().unwrap(),
        is_mod: e[4].as_i64().unwrap() == 1,
    }).collect();
    let cats = v[cat_key].as_array().unwrap().iter().filter_map(|c| {
        let c = c.as_str().unwrap();
        let n = es.iter().filter(|w| w.cat == c).count();
        (n > 0).then(|| (c.to_string(), n))
    }).collect();
    (es, cats)
}

struct Lists {
    weapons: Vec<Weapon>,
    weapon_cats: Vec<(String, usize)>,
    talismans: Vec<Weapon>,
    talisman_cats: Vec<(String, usize)>,
    goods: Vec<Weapon>,
    goods_cats: Vec<(String, usize)>,
    relics: Vec<Relic>,
    weapon_effects: List,
    weapon_arts: List,
    magic_skills: List,
    weapon_tiers: List,
    relic_effects: List,
    relic_debuffs: List,
}

fn load_lists() -> Lists {
    let v: serde_json::Value = serde_json::from_str(DATA).expect("items.json");
    let get = |k: &str| -> List {
        v[k].as_array().unwrap().iter().map(|e| {
            let id = e[0].as_i64().unwrap();
            let mut name = e[1].as_str().unwrap().to_string();
            if let Some(p) = name.rfind('|') { // relic effect "roXXX|DoN|Y|CAT|名字"
                let parts: Vec<&str> = name.split('|').collect();
                let tag = parts.get(1).copied().unwrap_or("");
                name = format!("{} [{}]", &name[p + 1..], tag);
            }
            let name = match name.as_str() {
                "None" | "(Empty)" => "无（不添加）".to_string(),
                "Default +0" => "+0 普通".to_string(), "Blue +1" => "+1 蓝色".to_string(),
                "Purple +2" => "+2 紫色".to_string(), "Orange +3" => "+3 橙色".to_string(),
                _ => name,
            };
            (id, name.replace("&apos;", "'").replace("&amp;", "&").replace("&quot;", "\""))
        }).collect()
    };
    let (weapons, weapon_cats) = load_entries(&v, "weapons", "weapon_categories");
    let (talismans, talisman_cats) = load_entries(&v, "talismans", "talisman_categories");
    let (goods, goods_cats) = load_entries(&v, "goods", "goods_categories");
    let relics = v["relics"].as_array().unwrap().iter().map(|e| Relic {
        id: e[0].as_i64().unwrap(), name: e[1].as_str().unwrap().to_string(),
        color: e[2].as_i64().unwrap() as u8, deep: e[3].as_i64().unwrap() == 1, is_mod: e[4].as_i64().unwrap() == 1,
    }).collect();
    Lists {
        weapons, weapon_cats, talismans, talisman_cats, goods, goods_cats, relics,
        weapon_effects: get("weapon_effects"), weapon_arts: get("weapon_arts"), magic_skills: get("magic_skills"),
        weapon_tiers: get("weapon_tiers"),
        relic_effects: get("relic_effects"), relic_debuffs: get("relic_debuffs"),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeflectCfg {
    pub range: f32,
    pub anim_lo: i32,
    pub anim_hi: i32,
    pub hold_ms: u64,
    pub gap_ms: u64,
    pub tap_mode: bool,
    pub key: input::Key,
}

#[derive(Default, Clone)]
struct DeflectInfo {
    enemies: usize,
    nearest: Option<(f32, i32)>,
    attacking: bool,
    player_anim: i32,
}

struct Shared {
    game: Option<Game>,
    lock_hp: bool,
    lock_fp: bool,
    lock_st: bool,
    immune: bool,
    god: bool,
    deflect: bool,
    dcfg: DeflectCfg,
    dinfo: DeflectInfo,
    dirty: bool,
    log: Vec<String>,
}

impl Shared {
    fn log(&mut self, s: impl Into<String>) {
        let s = s.into();
        self.log.push(s);
        if self.log.len() > 200 { self.log.remove(0); }
    }
}

fn worker(sh: Arc<Mutex<Shared>>) {
    let mut keys = input::HotkeyEdges::default();
    let mut pressed = false;
    let mut phase_until = Instant::now();
    let mut was_god = false;
    let mut cands: Vec<usize> = vec![];
    let mut cands_at = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(10));
        let hk = keys.poll();
        let mut s = sh.lock().unwrap();
        if hk[0] { s.lock_hp = !s.lock_hp; let v = s.lock_hp; s.dirty = true; sound::play(v); s.log(format!("[F1] 锁血 {}", onoff(v))); }
        if hk[1] { s.god = !s.god; let v = s.god; s.dirty = true; sound::play(v); s.log(format!("[F2] 无敌 {}", onoff(v))); }
        if hk[2] { s.immune = !s.immune; let v = s.immune; s.dirty = true; sound::play(v); s.log(format!("[F10] 免疫异常 {}", onoff(v))); }
        if hk[4] { s.lock_fp = !s.lock_fp; let v = s.lock_fp; s.dirty = true; sound::play(v); s.log(format!("[F5] 锁蓝 {}", onoff(v))); }
        if hk[5] { s.lock_st = !s.lock_st; let v = s.lock_st; s.dirty = true; sound::play(v); s.log(format!("[F6] 锁绿 {}", onoff(v))); }
        if hk[3] { s.deflect = !s.deflect; let v = s.deflect; s.dirty = true; sound::play(v); s.log(format!("[F4] 执行者自动格挡 {}", onoff(v))); }
        let (lock_hp, immune, god, deflect, cfg) = (s.lock_hp, s.immune, s.god, s.deflect, s.dcfg.clone());
        let (lock_fp, lock_st) = (s.lock_fp, s.lock_st);
        let mut info = DeflectInfo::default();
        let mut want_attack = false;
        let mut fg = false;
        let mut lost = false;
        if let Some(g) = s.game.as_mut() {
            if !g.p.alive() { lost = true; } else {
                if lock_hp { g.fill_hp(); }
                if lock_fp { g.fill_fp(); }
                if lock_st { g.fill_stamina(); }
                if god != was_god { g.no_damage(god); was_god = god; } else if god { g.no_damage(true); }
                if immune { g.immune_tick(); }
                if deflect {
                    fg = input::is_foreground(g.p.pid);
                    if let Some(pl) = g.player() {
                        info.player_anim = g.chr_anim(pl).unwrap_or(-1);
                        if let Some(pp) = g.chr_pos(pl) {
                            let dist = |cp: [f32; 3]| ((cp[0] - pp[0]).powi(2) + (cp[1] - pp[1]).powi(2) + (cp[2] - pp[2]).powi(2)).sqrt();
                            if cands_at.elapsed() > Duration::from_millis(300) {
                                cands = g.all_chrs().into_iter()
                                    .filter(|&c| c != pl && g.chr_hp(c).unwrap_or(0) > 0)
                                    .filter(|&c| g.chr_pos(c).map_or(false, |cp| dist(cp) <= cfg.range + 15.0))
                                    .collect();
                                cands_at = Instant::now();
                            }
                            for &c in &cands {
                                let Some(cp) = g.chr_pos(c) else { continue };
                                let d = dist(cp);
                                if d > cfg.range { continue; }
                                if g.chr_hp(c).unwrap_or(0) <= 0 { continue; }
                                info.enemies += 1;
                                let anim = g.chr_anim(c).unwrap_or(-1);
                                if info.nearest.map_or(true, |(nd, _)| d < nd) { info.nearest = Some((d, anim)); }
                                let a = anim.rem_euclid(100_000);
                                if a >= cfg.anim_lo && a <= cfg.anim_hi { want_attack = true; }
                            }
                        }
                    }
                }
            }
        }
        if lost {
            s.game = None;
            s.log("游戏已退出，连接断开");
        }
        info.attacking = want_attack;
        s.dinfo = info;
        drop(s);

        // input outside the lock
        let active = deflect && fg && want_attack;
        let now = Instant::now();
        if !active {
            if pressed { input::send(cfg.key, false); pressed = false; }
            continue;
        }
        if !cfg.tap_mode {
            if !pressed { input::send(cfg.key, true); pressed = true; }
        } else if now >= phase_until {
            pressed = !pressed;
            input::send(cfg.key, pressed);
            phase_until = now + Duration::from_millis(if pressed { cfg.hold_ms } else { cfg.gap_ms });
        }
    }
}

fn onoff(b: bool) -> &'static str { if b { "开" } else { "关" } }

use theme::{card, big_button, ORCHID, VIOLET, DIM, GOOD, BAD};
use eframe::egui::{Color32, RichText};

#[derive(PartialEq, Clone, Copy)]
enum Tab { Common, Item, Relic, Executor, About }

#[derive(PartialEq, Clone, Copy)]
enum ItemCat { Weapon, Talisman, Goods }

struct Picker { filter: String, sel: usize, cache_key: String, filtered: Vec<usize> }
impl Picker {
    fn new() -> Picker { Picker { filter: String::new(), sel: 0, cache_key: "\u{0}".into(), filtered: vec![] } }
    fn refresh(&mut self, list: &List, tag: &str) {
        let key = format!("{tag}\u{1}{}", self.filter);
        if key == self.cache_key { return; }
        self.cache_key = key;
        let f = self.filter.trim().to_lowercase();
        self.filtered = (0..list.len()).filter(|&i| {
            f.is_empty() || list[i].1.to_lowercase().contains(&f) || list[i].0.to_string().contains(&f) || format!("{:x}", list[i].0).contains(&f)
        }).collect();
    }
}

/// searchable dropdown row: label | search box | combo
fn combo(ui: &mut egui::Ui, id: &str, label: &str, list: &List, p: &mut Picker, width: f32) {
    p.refresh(list, id);
    ui.horizontal(|ui| {
        ui.add_sized([150.0, 34.0], egui::Label::new(RichText::new(label).color(DIM)));
        ui.add(egui::TextEdit::singleline(&mut p.filter).hint_text("搜索").desired_width(110.0));
        let cur = list.get(p.sel).map(|e| e.1.clone()).unwrap_or_default();
        egui::ComboBox::from_id_salt(id).width(width).height(520.0).selected_text(cur).show_ui(ui, |ui| {
            for &i in p.filtered.iter().take(400) {
                ui.selectable_value(&mut p.sel, i, &list[i].1);
            }
            if p.filtered.len() > 400 { ui.label(format!("……还有 {} 项，请输入关键字缩小范围", p.filtered.len() - 400)); }
        });
    });
}

/// weapon browser: category → family → variant
struct WeaponBrowser {
    cat: Option<String>,
    filter: String,
    mod_only: bool,
    key: String,
    families: Vec<(i64, String, Vec<usize>)>,
    sel: Option<usize>,
}
impl WeaponBrowser {
    fn new() -> Self { Self { cat: None, filter: String::new(), mod_only: false, key: "\u{0}".into(), families: vec![], sel: None } }
    fn refresh(&mut self, ws: &[Weapon]) {
        let key = format!("{:?}\u{1}{}\u{1}{}", self.cat, self.filter, self.mod_only);
        if key == self.key { return; }
        self.key = key;
        let f = self.filter.trim().to_lowercase();
        let mut fams: Vec<(i64, String, Vec<usize>)> = vec![];
        let mut idx: std::collections::HashMap<(i64, &str), usize> = Default::default();
        for (i, w) in ws.iter().enumerate() {
            if self.cat.as_deref().map_or(false, |c| c != w.cat) { continue; }
            if self.mod_only && !w.is_mod { continue; }
            if !f.is_empty() && !w.name.to_lowercase().contains(&f) && !format!("{:x}", w.id).contains(&f) && !w.id.to_string().contains(&f) { continue; }
            let k = (w.family, w.cat.as_str());
            match idx.get(&k) {
                Some(&j) => fams[j].2.push(i),
                None => { idx.insert(k, fams.len()); fams.push((w.family, String::new(), vec![i])); }
            }
        }
        for fam in fams.iter_mut() {
            let base = fam.2.iter().find(|&&i| ws[i].id == fam.0).copied().unwrap_or(fam.2[0]);
            fam.1 = ws[base].name.clone();
        }
        self.families = fams;
    }
}

struct App {
    sh: Arc<Mutex<Shared>>,
    lists: Lists,
    bg: Option<theme::Background>,
    tab: Tab,
    atk_mul: f32,
    def_mul: f32,
    atk_on: bool,
    def_on: bool,
    remember: bool,
    last_saved: Option<config::SavedState>,
    runes_input: i32,
    add_amount: [i32; 3],
    cat: ItemCat,
    wb: WeaponBrowser,
    tb: WeaponBrowser,
    gb: WeaponBrowser,
    rb: RelicBrowser,
    eff: [Picker; 3],
    art: Picker,
    mag: [Picker; 2],
    tier: usize,
    eff_tier: u32,
    qty: u32,
    rattr: [Picker; 3],
    rdeb: [Picker; 3],
}

impl App {
    fn new(cc: &eframe::CreationContext) -> App {
        theme::apply(&cc.egui_ctx);
        let loaded = config::SavedState::load();
        let restored = loaded.as_ref().map_or(false, |c| c.remember);
        let init = if restored { loaded.unwrap() } else { config::SavedState::default() };
        let sh = Arc::new(Mutex::new(Shared {
            game: None, lock_hp: init.lock_hp, lock_fp: init.lock_fp, lock_st: init.lock_st,
            immune: init.immune, god: init.god, deflect: init.deflect,
            dcfg: init.dcfg.clone(),
            dinfo: DeflectInfo::default(), dirty: false, log: vec![],
        }));
        { let sh2 = sh.clone(); std::thread::spawn(move || worker(sh2)); }
        let mut app = App {
            sh, lists: load_lists(), bg: theme::Background::load(&cc.egui_ctx), tab: Tab::Common,
            atk_mul: init.atk_mul, def_mul: init.def_mul, atk_on: init.atk_on, def_on: init.def_on,
            remember: init.remember, last_saved: Some(init.clone()),
            runes_input: init.runes_input, add_amount: init.add_amount,
            cat: ItemCat::Weapon, wb: WeaponBrowser::new(), tb: WeaponBrowser::new(), gb: WeaponBrowser::new(), rb: RelicBrowser::new(),
            eff: [Picker::new(), Picker::new(), Picker::new()], art: Picker::new(), mag: [Picker::new(), Picker::new()],
            tier: 0, eff_tier: 0, qty: 1,
            rattr: [Picker::new(), Picker::new(), Picker::new()], rdeb: [Picker::new(), Picker::new(), Picker::new()],
        };
        if restored { app.sh.lock().unwrap().log("已自动恢复上次状态"); }
        match std::env::var("JIMI_TEST_TAB").as_deref() { // dev only
            Ok("item") => { app.tab = Tab::Item; app.wb.cat = Some("刀".into()); }
            Ok("tal") => { app.tab = Tab::Item; app.cat = ItemCat::Talisman; }
            Ok("goods") => { app.tab = Tab::Item; app.cat = ItemCat::Goods; app.gb.cat = Some("投掷物".into()); }
            Ok("relic") => app.tab = Tab::Relic,
            Ok("exec") => app.tab = Tab::Executor,
            _ => {}
        }
        app.connect();
        app
    }

    fn snapshot(&self) -> config::SavedState {
        let s = self.sh.lock().unwrap();
        config::SavedState {
            remember: self.remember,
            lock_hp: s.lock_hp, lock_fp: s.lock_fp, lock_st: s.lock_st,
            god: s.god, immune: s.immune, deflect: s.deflect,
            atk_mul: self.atk_mul, def_mul: self.def_mul,
            atk_on: self.atk_on, def_on: self.def_on,
            runes_input: self.runes_input, add_amount: self.add_amount,
            dcfg: s.dcfg.clone(),
        }
    }

    fn sync_config(&mut self) {
        { let mut s = self.sh.lock().unwrap(); s.dirty = false; }
        let cur = self.snapshot();
        let prev_remember = self.last_saved.as_ref().map_or(false, |p| p.remember);
        if self.remember {
            if self.last_saved.as_ref() != Some(&cur) {
                cur.save();
                self.last_saved = Some(cur);
            }
        } else if prev_remember {
            let off = config::SavedState::default();
            off.save();
            self.last_saved = Some(off);
        }
    }

    fn connect(&mut self) {
        let mut ok = false;
        {
            let mut s = self.sh.lock().unwrap();
            if let Some(g) = s.game.as_mut() { g.restore_all(); g.p.free(g.scratch); }
            s.game = None;
            match Game::attach() {
                Ok(g) => {
                    let msg = if g.missing.is_empty() { format!("已连接 nightreign.exe（PID {}），全部特征码正常", g.p.pid) }
                        else { format!("已连接（PID {}），缺失：{}", g.p.pid, g.missing.join("、")) };
                    s.game = Some(g);
                    s.log(msg);
                    ok = true;
                }
                Err(e) => s.log(e),
            }
        }
        if ok {
            if self.atk_on {
                let m = self.atk_mul;
                let r = self.with_game(|g| g.atk_scale("pc", "AtkParam_Pc", m, true));
                self.report(r, |n| format!("已恢复攻击倍率 ×{m}（{n} 行）"));
            }
            if self.def_on {
                let m = self.def_mul;
                let r = self.with_game(|g| g.atk_scale("npc", "AtkParam_Npc", 1.0 / m, false));
                self.report(r, |n| format!("已恢复防御倍率 ÷{m}（{n} 行）"));
            }
        }
    }

    fn with_game<R>(&self, f: impl FnOnce(&mut Game) -> Result<R, String>) -> Result<R, String> {
        let mut s = self.sh.lock().unwrap();
        match s.game.as_mut() { Some(g) => f(g), None => Err("未连接游戏".into()) }
    }
    fn report<R>(&self, r: Result<R, String>, ok: impl FnOnce(R) -> String) {
        let msg = match r { Ok(v) => ok(v), Err(e) => format!("失败：{e}") };
        self.sh.lock().unwrap().log(msg);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.ctx().request_repaint_after(Duration::from_millis(200));
        if let Some(bg) = &self.bg { bg.paint(ui); }
        let (connected, pid, missing_cnt) = {
            let s = self.sh.lock().unwrap();
            (s.game.is_some(), s.game.as_ref().map(|g| g.p.pid).unwrap_or(0), s.game.as_ref().map(|g| g.missing.len()).unwrap_or(0))
        };
        egui::Panel::top("top").frame(egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 12, bottom: 8 })).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Jimi_killer").size(42.0).strong().color(ORCHID));
                ui.add_space(8.0);
                ui.label(RichText::new("黑夜君临 1.03.3 · HajimiMod 离线修改器").size(22.0).color(DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("重新连接").clicked() { self.connect(); }
                    if connected && missing_cnt == 0 { ui.label(RichText::new(format!("● 已连接  PID {pid}")).color(GOOD).strong()); }
                    else if connected { ui.label(RichText::new(format!("▲ 已连接  PID {pid}（缺 {missing_cnt} 个特征码）")).color(BAD).strong()); }
                    else { ui.label(RichText::new("● 未连接").color(BAD).strong()); }
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for (t, n) in [(Tab::Common, "常 用"), (Tab::Item, "物品 / 装备"), (Tab::Relic, "遗 物"), (Tab::Executor, "执行者自动格挡"), (Tab::About, "说 明")] {
                    let on = self.tab == t;
                    let txt = RichText::new(n).size(23.0).strong().color(if on { Color32::WHITE } else { DIM });
                    let b = egui::Button::new(txt).min_size(egui::vec2(130.0, 42.0))
                        .fill(if on { Color32::from_rgba_premultiplied(120, 70, 210, 230) } else { Color32::from_rgba_premultiplied(18, 10, 34, 190) })
                        .stroke(egui::Stroke::new(if on { 2.0 } else { 1.0 }, if on { ORCHID } else { VIOLET.gamma_multiply(0.6) }));
                    if ui.add(b).clicked() { self.tab = t; }
                }
            });
        });
        egui::Panel::bottom("log").resizable(true).default_size(130.0)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(20, 8))).show(ui, |ui| {
            egui::Frame::new().fill(Color32::from_rgba_premultiplied(6, 3, 14, 215)).corner_radius(10)
                .stroke(egui::Stroke::new(1.0, VIOLET.gamma_multiply(0.5))).inner_margin(10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    for l in self.sh.lock().unwrap().log.iter() { ui.label(RichText::new(l).size(18.0).color(DIM)); }
                });
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(20, 6))).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.tab {
                Tab::Common => self.ui_common(ui),
                Tab::Item => self.ui_item(ui),
                Tab::Relic => self.ui_relic(ui),
                Tab::Executor => self.ui_exec(ui),
                Tab::About => self.ui_about(ui),
            });
        });
        self.sync_config();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.sync_config();
        if let Ok(mut s) = self.sh.lock() {
            s.deflect = false;
            if let Some(g) = s.game.as_mut() { g.restore_all(); g.p.free(g.scratch); }
        }
        input::send(input::Key::MouseRight, false);
    }
}

fn toggle(ui: &mut egui::Ui, v: &mut bool, title: &str, sub: &str, key: &str) {
    ui.horizontal(|ui| {
        let txt = RichText::new(if *v { "开" } else { "关" }).size(20.0).strong().color(Color32::WHITE);
        let b = egui::Button::new(txt).min_size(egui::vec2(64.0, 36.0))
            .fill(if *v { Color32::from_rgba_premultiplied(130, 70, 220, 240) } else { Color32::from_rgba_premultiplied(40, 26, 64, 220) })
            .stroke(egui::Stroke::new(1.5, if *v { ORCHID } else { VIOLET.gamma_multiply(0.5) }));
        if ui.add(b).clicked() { *v = !*v; sound::play(*v); }
        ui.label(RichText::new(title).size(23.0).strong().color(Color32::WHITE));
        ui.label(RichText::new(sub).color(DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.label(RichText::new(key).color(ORCHID).monospace()); });
    });
}

impl App {
    fn ui_common(&mut self, ui: &mut egui::Ui) {
        card(ui, "开关", |ui| {
            let mut s = self.sh.lock().unwrap();
            toggle(ui, &mut s.lock_hp, "锁血", "血量一直满", "F1");
            toggle(ui, &mut s.lock_fp, "锁蓝", "专注值（FP）一直满", "F5");
            toggle(ui, &mut s.lock_st, "锁绿", "精力（耐力）一直满", "F6");
            toggle(ui, &mut s.god, "无敌", "不受伤害", "F2");
            toggle(ui, &mut s.immune, "免疫异常", "毒 / 腐败 / 出血 / 死疫 / 冻伤 / 睡眠 / 发狂", "F10");
            if let Some((c, m)) = s.game.as_ref().and_then(|g| g.hp()) {
                ui.label(RichText::new(format!("当前血量  {c} / {m}")).color(GOOD));
            }
            if let Some((f, fm, st, sm)) = s.game.as_ref().and_then(|g| g.fp_st()) {
                ui.label(RichText::new(format!("专注值  {f} / {fm}　　精力  {st} / {sm}")).color(GOOD));
            }
            drop(s);
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            let before = self.remember;
            toggle(ui, &mut self.remember, "记住上次状态", "开启后自动保存开关、倍率与弹刀参数，下次打开自动恢复", "自动");
            if self.remember != before {
                let msg = if self.remember { "已开启「记住上次状态」（将保存在 Jimi_killer.json）" } else { "已关闭「记住上次状态」" };
                self.sh.lock().unwrap().log(msg);
            }
        });
        ui.add_space(10.0);
        card(ui, "攻击 / 防御倍率", |ui| {
            ui.horizontal(|ui| {
                ui.add_sized([150.0, 34.0], egui::Label::new("攻击倍率  ×"));
                ui.add(egui::DragValue::new(&mut self.atk_mul).range(0.1..=100.0).speed(0.1));
                if ui.button("应用").clicked() {
                    let m = self.atk_mul;
                    let r = self.with_game(|g| g.atk_scale("pc", "AtkParam_Pc", m, true));
                    if r.is_ok() { self.atk_on = true; sound::play(true); }
                    self.report(r, |n| format!("攻击倍率 ×{m} 已应用（{n} 行）"));
                }
                if ui.button("还原").clicked() { let _ = self.with_game(|g| { g.atk_restore("pc"); Ok(()) }); self.atk_on = false; sound::play(false); self.sh.lock().unwrap().log("攻击倍率已还原"); }
                if self.atk_on { ui.label(RichText::new("● 已生效").color(GOOD)); }
            });
            ui.horizontal(|ui| {
                ui.add_sized([150.0, 34.0], egui::Label::new("防御倍率  ÷"));
                ui.add(egui::DragValue::new(&mut self.def_mul).range(0.1..=100.0).speed(0.1));
                if ui.button("应用").clicked() {
                    let m = self.def_mul;
                    let r = self.with_game(|g| g.atk_scale("npc", "AtkParam_Npc", 1.0 / m, false));
                    if r.is_ok() { self.def_on = true; sound::play(true); }
                    self.report(r, |n| format!("防御倍率 ÷{m} 已应用（{n} 行）"));
                }
                if ui.button("还原").clicked() { let _ = self.with_game(|g| { g.atk_restore("npc"); Ok(()) }); self.def_on = false; sound::play(false); self.sh.lock().unwrap().log("防御倍率已还原"); }
                if self.def_on { ui.label(RichText::new("● 已生效").color(GOOD)); }
            });
            ui.label(RichText::new("攻击倍率：你方攻击伤害 ×N　防御倍率：敌人攻击伤害 ÷N　（关闭修改器自动还原）").color(DIM));
        });
        ui.add_space(10.0);
        card(ui, "卢恩 / 暗痕 / 君王印记", |ui| {
            let cur = self.with_game(|g| Ok(g.runes())).ok().flatten();
            ui.horizontal(|ui| {
                ui.add_sized([150.0, 34.0], egui::Label::new("当前卢恩"));
                ui.label(RichText::new(cur.map_or("-".into(), |v| v.to_string())).size(24.0).strong().color(ORCHID));
                ui.add_space(20.0);
                ui.add(egui::DragValue::new(&mut self.runes_input).range(0..=99_999_999));
                if ui.button("设为该值").clicked() {
                    let v = self.runes_input;
                    let r = self.with_game(|g| if g.set_runes(v) { Ok(()) } else { Err("写入失败（还没进入游戏？）".into()) });
                    self.report(r, |_| format!("卢恩设为 {v}"));
                }
            });
            for (i, name) in ["卢恩", "暗痕", "君王印记"].iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_sized([150.0, 34.0], egui::Label::new(format!("增加{name}")));
                    ui.add(egui::DragValue::new(&mut self.add_amount[i]).range(-9_999_999..=9_999_999));
                    if ui.button("增加").clicked() {
                        let a = self.add_amount[i];
                        let r = self.with_game(|g| g.add_currency(i, a));
                        self.report(r, |_| format!("{name} +{a}"));
                    }
                });
            }
        });
    }

    fn ui_item(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (c, n) in [(ItemCat::Weapon, "武 器"), (ItemCat::Talisman, "护 符"), (ItemCat::Goods, "道具 / 消耗品")] {
                let on = self.cat == c;
                let b = egui::Button::new(RichText::new(n).size(22.0).strong()).min_size(egui::vec2(150.0, 40.0)).selected(on);
                if ui.add(b).clicked() { self.cat = c; }
            }
        });
        ui.add_space(6.0);
        let chosen: Option<(i64, String)> = match self.cat {
            ItemCat::Weapon => browser(ui, "w", &self.lists.weapons, &self.lists.weapon_cats, &mut self.wb, "武器类型", "把", "搜索武器名 / ID，例如 黑刀、火焰"),
            ItemCat::Talisman => browser(ui, "t", &self.lists.talismans, &self.lists.talisman_cats, &mut self.tb, "护符分类", "个", "搜索护符名 / ID"),
            ItemCat::Goods => browser(ui, "g", &self.lists.goods, &self.lists.goods_cats, &mut self.gb, "道具分类", "个", "搜索道具名 / ID"),
        };
        ui.add_space(10.0);
        card(ui, "", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("已选：").color(DIM));
                match &chosen {
                    Some((id, n)) => { ui.label(RichText::new(n).size(24.0).strong().color(ORCHID)); ui.label(RichText::new(format!("ID {id:08X}")).color(DIM).monospace()); }
                    None => { ui.label(RichText::new("（在上面点选一项）").color(DIM)); }
                }
            });
            if self.cat == ItemCat::Weapon {
                ui.horizontal(|ui| {
                    ui.add_sized([150.0, 34.0], egui::Label::new(RichText::new("强化等级").color(DIM)));
                    egui::ComboBox::from_id_salt("tier").width(180.0).selected_text(self.lists.weapon_tiers.get(self.tier).map(|t| t.1.clone()).unwrap_or_default())
                        .show_ui(ui, |ui| { for (i, t) in self.lists.weapon_tiers.iter().enumerate() { ui.selectable_value(&mut self.tier, i, &t.1); } });
                    ui.add_space(20.0);
                    ui.label(RichText::new("词条等级").color(DIM));
                    egui::ComboBox::from_id_salt("etier").width(90.0).selected_text(format!("+{}", self.eff_tier))
                        .show_ui(ui, |ui| { for i in 0..3 { ui.selectable_value(&mut self.eff_tier, i, format!("+{i}")); } });
                });
                for k in 0..3 { combo(ui, &format!("eff{k}"), &format!("武器词条 {}", k + 1), &self.lists.weapon_effects, &mut self.eff[k], 420.0); }
                combo(ui, "art", "战技", &self.lists.weapon_arts, &mut self.art, 420.0);
                combo(ui, "mag0", "法术 1", &self.lists.magic_skills, &mut self.mag[0], 420.0);
                combo(ui, "mag1", "法术 2", &self.lists.magic_skills, &mut self.mag[1], 420.0);
                ui.label(RichText::new("法术只对法杖 / 圣印记生效").color(DIM).small());
            }
            if self.cat == ItemCat::Goods {
                ui.horizontal(|ui| { ui.add_sized([150.0, 34.0], egui::Label::new(RichText::new("数量").color(DIM))); ui.add(egui::DragValue::new(&mut self.qty).range(1..=8)); });
            }
            ui.add_space(8.0);
            if ui.add(big_button("注入到背包 / 装备栏")).clicked() {
                if let Some((id, name)) = chosen.clone() { self.do_inject(id, name); }
                else { self.sh.lock().unwrap().log("请先选择要注入的物品"); }
            }
            ui.label(RichText::new("武器放进空的武器栏（没有空位就替换右手第 2 把）；护符放进护符栏；道具进背包（最多 8 个）。").color(DIM).small());
        });
    }

    fn do_inject(&mut self, id: i64, name: String) {
        let g = |l: &List, p: &Picker| l.get(p.sel).map_or(-1, |e| e.0 as i32);
        let w = self.cat == ItemCat::Weapon;
        let req = ItemReq {
            id,
            upgrade: if w { self.lists.weapon_tiers.get(self.tier).map_or(0, |t| t.0 as u32) } else { 0 },
            effects: if w { [g(&self.lists.weapon_effects, &self.eff[0]), g(&self.lists.weapon_effects, &self.eff[1]), g(&self.lists.weapon_effects, &self.eff[2])] } else { [-1; 3] },
            effect_tier: self.eff_tier,
            art: if w { g(&self.lists.weapon_arts, &self.art) } else { -1 },
            magic1: if w { g(&self.lists.magic_skills, &self.mag[0]) } else { -1 },
            magic2: if w { g(&self.lists.magic_skills, &self.mag[1]) } else { -1 },
            qty: self.qty, slot: AUTO_SLOT,
        };
        let r = self.with_game(|g| g.inject_item(&req));
        self.report(r, |m| format!("{name}：{m}"));
    }

    fn ui_relic(&mut self, ui: &mut egui::Ui) {
        let picked = relic_browser(ui, &self.lists.relics, &mut self.rb);
        ui.add_space(10.0);
        card(ui, "词条与注入", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("已选遗物：").color(DIM));
                match picked {
                    Some(i) => {
                        let r = &self.lists.relics[i];
                        let (t, c) = RELIC_COLORS.get(r.color as usize).copied().unwrap_or(("?", DIM));
                        ui.label(RichText::new("●").size(24.0).color(c));
                        ui.label(RichText::new(&r.name).size(24.0).strong().color(ORCHID));
                        ui.label(RichText::new(format!("{t}色 · {} · ID {}", if r.deep { "深夜" } else { "普通" }, r.id)).color(DIM));
                    }
                    None => { ui.label(RichText::new("（在上面点选一个遗物）").color(DIM)); }
                }
            });
            ui.label(RichText::new("选遗物种类和最多 3 条词条（负面词条给深夜遗物用），注入后去背包 / 遗物仪式查看。").color(DIM));
            ui.add_space(4.0);
            for k in 0..3 {
                combo(ui, &format!("ra{k}"), &format!("词条 {}", k + 1), &self.lists.relic_effects, &mut self.rattr[k], 520.0);
                combo(ui, &format!("rd{k}"), &format!("　└ 负面 {}", k + 1), &self.lists.relic_debuffs, &mut self.rdeb[k], 520.0);
            }
            ui.add_space(8.0);
            if ui.add(big_button("注入遗物")).clicked() {
                let id = |l: &List, p: &Picker| l.get(p.sel).map_or(-1, |e| e.0 as i32);
                let relic = picked.map_or(-1, |i| self.lists.relics[i].id as i32);
                let attrs = [id(&self.lists.relic_effects, &self.rattr[0]), id(&self.lists.relic_effects, &self.rattr[1]), id(&self.lists.relic_effects, &self.rattr[2])];
                let deb = [id(&self.lists.relic_debuffs, &self.rdeb[0]), id(&self.lists.relic_debuffs, &self.rdeb[1]), id(&self.lists.relic_debuffs, &self.rdeb[2])];
                let r = self.with_game(|g| g.inject_relic(relic, attrs, deb));
                self.report(r, |m| m);
            }
            ui.label(RichText::new("离线专用：带非法词条的遗物不要带去正版联机。改之前建议备份 %APPDATA%\\Nightreign。").color(BAD).small());
        });
    }

    fn ui_exec(&mut self, ui: &mut egui::Ui) {
        let mut s = self.sh.lock().unwrap();
        card(ui, "执行者自动格挡", |ui| {
            toggle(ui, &mut s.deflect, "自动弹刀", "敌人出招时自动连点格挡键", "F4");
            ui.label(RichText::new("选执行者、拔出诅咒刀后开启；拔刀状态下按格挡就是弹刀。只在游戏窗口在前台时才按键。").color(DIM));
        });
        ui.add_space(10.0);
        card(ui, "参数", |ui| {
            let c = &mut s.dcfg;
            ui.horizontal(|ui| { ui.add_sized([180.0, 34.0], egui::Label::new("触发距离（米）")); ui.add(egui::Slider::new(&mut c.range, 1.0..=20.0)); });
            ui.horizontal(|ui| {
                ui.add_sized([180.0, 34.0], egui::Label::new("攻击动作 ID 范围"));
                ui.add(egui::DragValue::new(&mut c.anim_lo).range(0..=99999));
                ui.label("~");
                ui.add(egui::DragValue::new(&mut c.anim_hi).range(0..=99999));
            });
            ui.horizontal(|ui| {
                ui.add_sized([180.0, 34.0], egui::Label::new("方式"));
                ui.radio_value(&mut c.tap_mode, true, "连点（推荐）");
                ui.radio_value(&mut c.tap_mode, false, "按住");
            });
            if c.tap_mode {
                ui.horizontal(|ui| {
                    ui.add_sized([180.0, 34.0], egui::Label::new("连点节奏"));
                    ui.label("按下"); ui.add(egui::DragValue::new(&mut c.hold_ms).range(16..=500).suffix(" ms"));
                    ui.label("松开"); ui.add(egui::DragValue::new(&mut c.gap_ms).range(16..=500).suffix(" ms"));
                });
            }
            ui.horizontal(|ui| {
                ui.add_sized([180.0, 34.0], egui::Label::new("格挡键"));
                egui::ComboBox::from_id_salt("key").width(200.0).selected_text(c.key.name()).show_ui(ui, |ui| {
                    for k in input::Key::ALL { ui.selectable_value(&mut c.key, k, k.name()); }
                });
            });
        });
        ui.add_space(10.0);
        let i = s.dinfo.clone();
        card(ui, "实时调试", |ui| {
            ui.label(format!("玩家当前动作 ID：{}", i.player_anim));
            ui.label(format!("范围内敌人：{}", i.enemies));
            match i.nearest {
                Some((d, a)) => ui.label(format!("最近敌人：{d:.1} 米　动作 ID {a}（后 5 位 {}）", a.rem_euclid(100_000))),
                None => ui.label("最近敌人：无"),
            };
            if i.attacking { ui.label(RichText::new("● 检测到攻击 → 正在格挡").size(24.0).strong().color(BAD)); }
            else { ui.label(RichText::new("○ 未检测到攻击").color(DIM)); }
            ui.label(RichText::new("敌人出招时这里没有变红：把出招时看到的动作 ID 范围填到上面的参数里。").color(DIM).small());
        });
    }

    fn ui_about(&mut self, ui: &mut egui::Ui) {
        card(ui, "使用说明", |ui| {
            for t in [
                "1. 先用 HajimiMod 启动游戏，进圆桌厅后打开本程序（或点右上角「重新连接」）。",
                "2. 物品列表包含 HajimiMod（NRCombo 2.8.1）新增的武器、护符、道具、遗物和遗物词条；不开 MOD 时这些无效。",
                "3. 热键：F1 锁血　F2 无敌　F10 免疫异常　F4 执行者自动格挡　F5 锁蓝　F6 锁绿（开启叮、关闭咚）。",
                "4. 开启「记住上次状态」后会在同目录保存 Jimi_killer.json，下次打开自动恢复。关闭本程序会自动还原倍率与无敌。",
                "仅限离线游玩，不要用于正版联机。",
            ] { ui.label(t); }
        });
        let s = self.sh.lock().unwrap();
        if let Some(g) = s.game.as_ref() {
            ui.add_space(10.0);
            card(ui, "地址", |ui| {
                ui.label(RichText::new(format!("模块基址 0x{:X}", g.p.base)).monospace());
                let b = g.b;
                for (n, v) in [("WorldChrMan", b.world_chr_man), ("GameDataMan", b.game_data_man), ("SoloParamRepository", b.solo_param), ("CSGaitem", b.cs_gaitem), ("MapItemMan", b.map_item_man), ("TlsDefaultCtx", b.tls_ctx), ("TlsMainObj", b.tls_main_obj), ("TlsIndex", b.tls_index), ("ItemInject", b.item_inject), ("Relic1", b.relic1), ("Relic2", b.relic2), ("Relic3", b.relic3), ("AddRunes", b.soul), ("AddMurk", b.murk), ("AddSigil", b.sigil)] {
                    ui.label(RichText::new(format!("{n:<20} {}", if v == 0 { "未找到".to_string() } else { format!("nightreign.exe+{:X}", v - g.p.base) })).monospace().color(DIM));
                }
            });
        }
    }
}

/// category list (left) → series (collapsible) → variants (right)
#[allow(clippy::too_many_arguments)]
fn browser(ui: &mut egui::Ui, salt: &str, ws: &[Weapon], cats: &[(String, usize)], wb: &mut WeaponBrowser, title: &str, unit: &str, hint: &str) -> Option<(i64, String)> {
    wb.refresh(ws);
    ui.horizontal_top(|ui| {
        egui::Frame::new().fill(Color32::from_rgba_premultiplied(13, 8, 26, 212)).corner_radius(12)
            .stroke(egui::Stroke::new(1.2, VIOLET.gamma_multiply(0.6))).inner_margin(10).show(ui, |ui| { ui.vertical(|ui| {
            ui.set_width(230.0);
            ui.label(RichText::new(title).heading().color(ORCHID));
            egui::ScrollArea::vertical().id_salt((salt, "cats")).max_height(440.0).show(ui, |ui| {
                if ui.selectable_label(wb.cat.is_none(), format!("全部  ({})", ws.len())).clicked() { wb.cat = None; }
                for (c, n) in cats {
                    let on = wb.cat.as_deref() == Some(c.as_str());
                    if ui.selectable_label(on, format!("{c}  ({n})")).clicked() { wb.cat = Some(c.clone()); }
                }
            });
        }); });
        egui::Frame::new().fill(Color32::from_rgba_premultiplied(13, 8, 26, 212)).corner_radius(12)
            .stroke(egui::Stroke::new(1.2, VIOLET.gamma_multiply(0.6))).inner_margin(10).show(ui, |ui| { ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut wb.filter).hint_text(hint).desired_width(320.0));
                ui.checkbox(&mut wb.mod_only, "只看 MOD 新增");
                let n: usize = wb.families.iter().map(|f| f.2.len()).sum();
                ui.label(RichText::new(format!("{} 组 / {} {unit}", wb.families.len(), n)).color(DIM));
            });
            egui::ScrollArea::vertical().id_salt((salt, "fams")).max_height(400.0).auto_shrink([false, true]).show(ui, |ui| {
                const MAX: usize = 300;
                for (fam, name, members) in wb.families.iter().take(MAX) {
                    let any_mod = members.iter().any(|&i| ws[i].is_mod);
                    if members.len() == 1 {
                        let i = members[0];
                        let txt = format!("{}{}", ws[i].name, if ws[i].is_mod { "  [MOD]" } else { "" });
                        if ui.selectable_label(wb.sel == Some(i), txt).clicked() { wb.sel = Some(i); }
                    } else {
                        let head = RichText::new(format!("{name}   ·  {} 种{}", members.len(), if any_mod { "  [含 MOD]" } else { "" }));
                        egui::CollapsingHeader::new(head).id_salt((salt, *fam, ws[members[0]].cat.as_str())).show(ui, |ui| {
                            for &i in members {
                                let txt = format!("{}{}", ws[i].name, if ws[i].is_mod { "  [MOD]" } else { "" });
                                if ui.selectable_label(wb.sel == Some(i), txt).clicked() { wb.sel = Some(i); }
                            }
                        });
                    }
                }
                if wb.families.len() > MAX {
                    ui.label(RichText::new(format!("……还有 {} 组，请在左边选分类或输入关键字", wb.families.len() - MAX)).color(DIM));
                }
            });
        }); });
    });
    wb.sel.filter(|&i| i < ws.len()).map(|i| (ws[i].id, ws[i].name.clone()))
}

const RELIC_COLORS: [(&str, Color32); 5] = [
    ("红", Color32::from_rgb(0xF0, 0x5A, 0x5A)), ("蓝", Color32::from_rgb(0x5A, 0x9C, 0xF5)),
    ("黄", Color32::from_rgb(0xF2, 0xC2, 0x4E)), ("绿", Color32::from_rgb(0x6C, 0xD6, 0x84)),
    ("白", Color32::from_rgb(0xEE, 0xEE, 0xEE)),
];

struct RelicBrowser { origin: u8, kind: u8, color: Option<u8>, filter: String, key: String, shown: Vec<usize>, sel: Option<usize> }
impl RelicBrowser {
    fn new() -> Self { Self { origin: 0, kind: 0, color: None, filter: String::new(), key: "\u{0}".into(), shown: vec![], sel: None } }
    fn refresh(&mut self, rs: &[Relic]) {
        let key = format!("{}{}{:?}\u{1}{}", self.origin, self.kind, self.color, self.filter);
        if key == self.key { return; }
        self.key = key;
        let f = self.filter.trim().to_lowercase();
        self.shown = (0..rs.len()).filter(|&i| {
            let r = &rs[i];
            (self.origin == 0 || (self.origin == 2) == r.is_mod)
                && (self.kind == 0 || (self.kind == 2) == r.deep)
                && self.color.map_or(true, |c| c == r.color)
                && (f.is_empty() || r.name.to_lowercase().contains(&f) || r.id.to_string().contains(&f))
        }).collect();
    }
}

fn chip(ui: &mut egui::Ui, on: bool, text: &str, color: Option<Color32>) -> bool {
    let mut rt = RichText::new(text).size(20.0).strong();
    if let Some(c) = color { rt = rt.color(c); }
    let b = egui::Button::new(rt).min_size(egui::vec2(72.0, 36.0)).selected(on)
        .stroke(egui::Stroke::new(if on { 2.0 } else { 1.0 }, if on { ORCHID } else { VIOLET.gamma_multiply(0.5) }));
    ui.add(b).clicked()
}

fn relic_browser(ui: &mut egui::Ui, rs: &[Relic], rb: &mut RelicBrowser) -> Option<usize> {
    rb.refresh(rs);
    card(ui, "选择遗物", |ui| {
        ui.horizontal(|ui| {
            ui.add_sized([90.0, 34.0], egui::Label::new(RichText::new("来源").color(DIM)));
            for (v, t) in [(0u8, "全部"), (1, "原版"), (2, "MOD")] { if chip(ui, rb.origin == v, t, None) { rb.origin = v; } }
            ui.add_space(24.0);
            ui.add_sized([90.0, 34.0], egui::Label::new(RichText::new("种类").color(DIM)));
            for (v, t) in [(0u8, "全部"), (1, "普通"), (2, "深夜")] { if chip(ui, rb.kind == v, t, None) { rb.kind = v; } }
        });
        ui.horizontal(|ui| {
            ui.add_sized([90.0, 34.0], egui::Label::new(RichText::new("颜色").color(DIM)));
            if chip(ui, rb.color.is_none(), "全部", None) { rb.color = None; }
            for (i, (t, c)) in RELIC_COLORS.iter().enumerate() {
                if chip(ui, rb.color == Some(i as u8), &format!("● {t}"), Some(*c)) { rb.color = Some(i as u8); }
            }
        });
        ui.horizontal(|ui| {
            ui.add_sized([90.0, 34.0], egui::Label::new(RichText::new("搜索").color(DIM)));
            ui.add(egui::TextEdit::singleline(&mut rb.filter).hint_text("遗物名 / ID").desired_width(320.0));
            ui.label(RichText::new(format!("{} 个", rb.shown.len())).color(DIM));
        });
        egui::Frame::new().fill(Color32::from_rgba_premultiplied(6, 3, 14, 160)).corner_radius(8).inner_margin(8).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().id_salt("relics").max_height(320.0).auto_shrink([false, true]).show_rows(ui, 34.0, rb.shown.len(), |ui, range| {
                for k in range {
                    let i = rb.shown[k];
                    let r = &rs[i];
                    ui.horizontal(|ui| {
                        let (t, c) = RELIC_COLORS.get(r.color as usize).copied().unwrap_or(("?", DIM));
                        ui.label(RichText::new("●").size(22.0).color(c));
                        if ui.selectable_label(rb.sel == Some(i), RichText::new(&r.name).size(21.0)).clicked() { rb.sel = Some(i); }
                        ui.label(RichText::new(format!("{t}{}", if r.deep { " · 深夜" } else { " · 普通" })).color(DIM).small());
                        if r.is_mod { ui.label(RichText::new("MOD").color(ORCHID).small().strong()); }
                    });
                }
            });
        });
    });
    rb.sel.filter(|&i| i < rs.len())
}

fn main() -> eframe::Result {
    let mut vp = egui::ViewportBuilder::default().with_inner_size([1240.0, 860.0]).with_min_inner_size([1000.0, 700.0]).with_title("Jimi_killer");
    if let Ok(img) = image::load_from_memory(include_bytes!("../data/icon64.png")) {
        let img = img.to_rgba8();
        let (w, h) = img.dimensions();
        vp = vp.with_icon(Arc::new(egui::IconData { rgba: img.into_raw(), width: w, height: h }));
    }
    if let Ok(pos) = std::env::var("JIMI_TEST_POS") { // dev only: render off-screen
        let v: Vec<f32> = pos.split(',').filter_map(|x| x.parse().ok()).collect();
        if v.len() == 2 { vp = vp.with_position([v[0], v[1]]); }
    }
    let opts = eframe::NativeOptions { viewport: vp, ..Default::default() };
    eframe::run_native("Jimi_killer", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
