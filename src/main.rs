#![windows_subsystem = "windows"]
mod asm;
mod config;
mod game;
mod input;
mod mem;
mod sound;
mod theme;

use eframe::egui;
use game::{Ally, Game, ItemReq, AUTO_SLOT};
use input::{
    CaptureEvent, KeyCapture, DEFAULT_HOTKEYS, HK_CLEAR, HK_DEFLECT, HK_FLY, HK_FLY_DOWN,
    HK_FLY_UP, HK_GOD, HK_IMMUNE, HK_INF_GOODS, HK_INF_SKILL, HK_LOCK_FP, HK_LOCK_HP,
    HK_LOCK_ST, HK_REVIVE, HK_TWIGGY, HOTKEY_COUNT, HOTKEY_NAMES,
};
use std::collections::{BTreeSet, HashMap};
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
    bosses: Vec<Boss>,
    npc_names: HashMap<i32, String>,
}

/// Summonable character: NpcParam row, think row, display name, group, base HP.
pub struct Boss { npc: i32, think: i32, name: String, group: String, hp: i64 }
const BOSS_GROUPS: [&str; 4] = ["黑夜之王", "深夜 BOSS", "野外 BOSS", "精英 / 敌人"];

impl Lists {
    /// Display name for an NpcParam id: exact boss-bar name, else first name of the same model.
    fn npc_name(&self, npc: i32) -> String {
        if let Some(n) = self.npc_names.get(&(npc / 10)) { return n.clone(); }
        let m = npc / 10000;
        (m * 1000..m * 1000 + 1000).find_map(|k| self.npc_names.get(&k).cloned())
            .unwrap_or_else(|| if npc > 0 { format!("c{m:04}（{npc}）") } else { "未知角色".into() })
    }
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
        bosses: v["bosses"].as_array().unwrap().iter().map(|e| Boss {
            npc: e[0].as_i64().unwrap() as i32, think: e[1].as_i64().unwrap() as i32,
            name: e[2].as_str().unwrap().to_string(), group: e[3].as_str().unwrap().to_string(),
            hp: e[4].as_i64().unwrap(),
        }).collect(),
        npc_names: v["npc_names"].as_array().unwrap().iter()
            .map(|e| (e[0].as_i64().unwrap() as i32, e[1].as_str().unwrap().to_string())).collect(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeflectCfg {
    pub deflect_unblockable: bool,
}

#[derive(Default, Clone)]
struct DeflectInfo {
    hooked: bool,
    count: u32,
    last_err: Option<String>,
}

struct Shared {
    game: Option<Game>,
    lock_hp: bool,
    lock_fp: bool,
    lock_st: bool,
    immune: bool,
    god: bool,
    inf_skill: bool,
    auto_revive: bool,
    inf_goods: bool,
    twiggy_tear: bool,
    fly_mode: bool,
    fly_speed: f32,
    fly_y: Option<f32>,
    revive_countdown: Option<f32>,
    deflect: bool,
    dcfg: DeflectCfg,
    dinfo: DeflectInfo,
    hotkeys: [u16; HOTKEY_COUNT],
    hotkey_paused: bool,
    allies: Vec<Ally>,
    ally_god: bool,
    ally_follow: bool,
    follow_dist: f32,
    pending_spawn: Option<(i32, String, Instant)>,
    nearby: Vec<Near>,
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

/// A nearby hostile character that can be recruited.
#[derive(Clone)]
struct Near { chr: usize, npc: i32, hp: i32, max_hp: i32, dist: f32 }

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Spawn completion, ally upkeep (team / invincible / follow) and the nearby-enemy list.
fn summon_tick(s: &mut Shared) {
    let (god, follow, fdist) = (s.ally_god, s.ally_follow, s.follow_dist);
    let mut logs: Vec<String> = vec![];
    let Some(g) = s.game.as_mut() else { return };
    let chrs = g.all_chrs();
    let pl = g.player();
    let ppos = pl.and_then(|p| g.chr_pos(p));
    // 1. pending spawn
    let mut new_ally = None;
    let mut done = false;
    if let Some((npc, name, t0)) = s.pending_spawn.clone() {
        if let Some(chr) = g.spawn_result() {
            done = true;
            match g.recruit(chr, name.clone(), true) {
                Ok(a) => { logs.push(format!("已召唤「{name}」并编入我方阵营")); new_ally = Some(a); }
                Err(e) => logs.push(format!("「{name}」已生成，但编入我方失败：{e}")),
            }
        } else if t0.elapsed() > Duration::from_secs(20) {
            done = true;
            logs.push(format!("召唤「{name}」({npc}) 超时：游戏没有生成角色（模型可能不存在或当前地图不支持）"));
        }
    }
    // 2. allies upkeep
    let team = g.player_team();
    let mut gone = vec![];
    for (i, a) in s.allies.iter().enumerate() {
        let alive = chrs.contains(&a.chr) && g.chr_hp(a.chr).map_or(false, |h| h > 0);
        if !alive { gone.push(i); continue; }
        if let (Some(t), Some(cur)) = (team, g.chr_team(a.chr)) {
            if t != 0 && cur != t { g.set_chr_team(a.chr, t); }
        }
        g.chr_no_damage(a.chr, god);
        if follow {
            if let (Some(pp), Some(ap)) = (ppos, g.chr_pos(a.chr)) {
                if dist(pp, ap) > fdist { g.bring_to_player(a.chr); }
            }
        }
    }
    // 3. nearby hostile characters
    let mut near = vec![];
    if let (Some(pp), Some(t)) = (ppos, team) {
        for &c in &chrs {
            if Some(c) == pl || s.allies.iter().any(|a| a.chr == c) { continue; }
            let (Some(hp), Some(pos)) = (g.chr_hp(c), g.chr_pos(c)) else { continue };
            if hp <= 0 { continue; }
            let d = dist(pp, pos);
            if d > 80.0 || g.chr_team(c) == Some(t) { continue; }
            let npc = g.chr_npc(c).unwrap_or(0);
            if npc <= 0 { continue; }
            near.push(Near { chr: c, npc, hp, max_hp: g.chr_max_hp(c).unwrap_or(hp), dist: d });
        }
    }
    near.sort_by(|a, b| a.dist.total_cmp(&b.dist));
    near.truncate(16);
    for i in gone.into_iter().rev() {
        let a = s.allies.remove(i);
        logs.push(format!("队友「{}」已阵亡或离开当前区域", a.name));
    }
    if let Some(a) = new_ally { s.allies.push(a); }
    if done { s.pending_spawn = None; }
    s.nearby = near;
    for l in logs { s.log(l); }
}

fn worker(sh: Arc<Mutex<Shared>>) {
    let mut keys = input::HotkeyEdges::default();
    let mut was_god = false;
    let mut was_goods = false;
    let mut was_revive = false;
    let mut was_twiggy = false;
    let mut last_twiggy_chk: Option<Instant> = None;
    let mut was_fly = false;
    let mut fly_y = 0.0f32;
    let mut last_fly_pl: Option<usize> = None;
    let mut downed_at: Option<Instant> = None;
    let mut last_revive_try: Option<Instant> = None;
    let mut applied_deflect: Option<(usize, bool, bool)> = None;
    let mut last_summon = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(10));
        let (vks, paused) = {
            let s = sh.lock().unwrap();
            (s.hotkeys, s.hotkey_paused)
        };
        let hk = keys.poll(&vks, paused);
        let fly_up_held = !paused && input::is_combo_down(vks[HK_FLY_UP]);
        let fly_dn_held = !paused && input::is_combo_down(vks[HK_FLY_DOWN]);
        let mut s = sh.lock().unwrap();
        let kn = |idx: usize| input::vk_name(vks[idx]);
        if hk[HK_LOCK_HP] { s.lock_hp = !s.lock_hp; let v = s.lock_hp; s.dirty = true; sound::play(v); s.log(format!("[{}] 锁血 {}", kn(HK_LOCK_HP), onoff(v))); }
        if hk[HK_GOD] { s.god = !s.god; let v = s.god; s.dirty = true; sound::play(v); s.log(format!("[{}] 无敌（无 Hitbox） {}", kn(HK_GOD), onoff(v))); }
        if hk[HK_IMMUNE] { s.immune = !s.immune; let v = s.immune; s.dirty = true; sound::play(v); s.log(format!("[{}] 免疫异常 {}", kn(HK_IMMUNE), onoff(v))); }
        if hk[HK_LOCK_FP] { s.lock_fp = !s.lock_fp; let v = s.lock_fp; s.dirty = true; sound::play(v); s.log(format!("[{}] 锁蓝 {}", kn(HK_LOCK_FP), onoff(v))); }
        if hk[HK_LOCK_ST] { s.lock_st = !s.lock_st; let v = s.lock_st; s.dirty = true; sound::play(v); s.log(format!("[{}] 锁绿 {}", kn(HK_LOCK_ST), onoff(v))); }
        if hk[HK_INF_SKILL] { s.inf_skill = !s.inf_skill; let v = s.inf_skill; s.dirty = true; sound::play(v); s.log(format!("[{}] 无限大招/技艺 {}", kn(HK_INF_SKILL), onoff(v))); }
        if hk[HK_REVIVE] { s.auto_revive = !s.auto_revive; let v = s.auto_revive; s.dirty = true; sound::play(v); s.log(format!("[{}] 倒地三秒复活 {}", kn(HK_REVIVE), onoff(v))); }
        if hk[HK_INF_GOODS] { s.inf_goods = !s.inf_goods; let v = s.inf_goods; s.dirty = true; sound::play(v); s.log(format!("[{}] 无限道具 {}", kn(HK_INF_GOODS), onoff(v))); }
        if hk[HK_TWIGGY] { s.twiggy_tear = !s.twiggy_tear; let v = s.twiggy_tear; s.dirty = true; sound::play(v); s.log(format!("[{}] 死亡不掉卢恩（细枝破露滴） {}", kn(HK_TWIGGY), onoff(v))); }
        if hk[HK_FLY] { s.fly_mode = !s.fly_mode; let v = s.fly_mode; sound::play(v); s.log(format!("[{}] 飞行模式 {}", kn(HK_FLY), onoff(v))); }
        if hk[HK_DEFLECT] { s.deflect = !s.deflect; let v = s.deflect; s.dirty = true; sound::play(v); s.log(format!("[{}] 自动格挡 {}", kn(HK_DEFLECT), onoff(v))); }
        if hk[HK_CLEAR] {
            let res = match s.game.as_ref() {
                Some(g) => g.instant_clear(),
                None => Err("未连接游戏".into()),
            };
            match res {
                Ok(msg) => { sound::play(true); s.log(format!("[{}] 局内一键通关：{msg}", kn(HK_CLEAR))); }
                Err(e) => { sound::play(false); s.log(format!("[{}] 局内一键通关失败：{e}", kn(HK_CLEAR))); }
            }
        }
        let (lock_hp, immune, god, deflect, cfg) = (s.lock_hp, s.immune, s.god, s.deflect, s.dcfg.clone());
        let (lock_fp, lock_st) = (s.lock_fp, s.lock_st);
        let (inf_skill, auto_revive, inf_goods, twiggy_tear) = (s.inf_skill, s.auto_revive, s.inf_goods, s.twiggy_tear);
        let (fly_mode, fly_speed) = (s.fly_mode, s.fly_speed);
        let mut info = DeflectInfo { last_err: s.dinfo.last_err.clone(), ..DeflectInfo::default() };
        let mut deflect_err: Option<String> = None;
        let mut fly_err: Option<String> = None;
        let mut revive_log: Option<&'static str> = None;
        let mut revive_cd: Option<f32> = None;
        let mut cur_fly_y: Option<f32> = None;
        let mut lost = false;
        if let Some(g) = s.game.as_mut() {
            if !g.p.alive() { lost = true; } else {
                if lock_hp { g.fill_hp(); }
                if lock_fp { g.fill_fp(); }
                if lock_st { g.fill_stamina(); }
                if god != was_god { g.no_damage(god); was_god = god; } else if god { g.no_damage(true); }
                if immune { g.immune_tick(); }
                if inf_skill { g.inf_skill_tick(); }
                if inf_goods != was_goods { g.no_goods_consume(inf_goods); was_goods = inf_goods; } else if inf_goods { g.no_goods_consume(true); }

                if twiggy_tear {
                    let due = !was_twiggy || last_twiggy_chk.map_or(true, |t| t.elapsed() >= Duration::from_millis(250));
                    if due && g.player().is_some() {
                        g.maintain_twiggy_tear(true);
                        was_twiggy = true;
                        last_twiggy_chk = Some(Instant::now());
                    }
                } else if was_twiggy {
                    g.maintain_twiggy_tear(false);
                    was_twiggy = false;
                    last_twiggy_chk = None;
                }

                if fly_mode {
                    let cur_pl = g.player();
                    if let Some(pl) = cur_pl {
                        if !was_fly || last_fly_pl != Some(pl) {
                            if let Some(pos) = g.chr_pos(pl) {
                                fly_y = pos[1];
                                match g.set_fly_mode(true, fly_y) {
                                    Ok(()) => {
                                        was_fly = true;
                                        last_fly_pl = Some(pl);
                                    }
                                    Err(e) => {
                                        fly_err = Some(e);
                                    }
                                }
                            }
                        } else {
                            g.set_no_gravity(true);
                            g.zero_in_air_timer();
                            let step = fly_speed.clamp(2.0, 50.0) * 0.010;
                            if fly_up_held { fly_y += step; }
                            if fly_dn_held { fly_y -= step; }
                            g.update_fly_y(fly_y);
                        }
                        if was_fly { cur_fly_y = Some(fly_y); }
                    }
                } else if was_fly {
                    let _ = g.set_fly_mode(false, 0.0);
                    was_fly = false;
                    last_fly_pl = None;
                }

                if auto_revive {
                    was_revive = true;
                    if let Some((hp, max_hp)) = g.hp() {
                        if max_hp > 0 {
                            let downed = hp <= 0 || g.has_sp_effect(102_100);
                            if !downed {
                                if downed_at.is_some() {
                                    revive_log = Some("自动复活完成！");
                                    downed_at = None;
                                    last_revive_try = None;
                                }
                                g.arm_auto_revive();
                            } else {
                                let start = match downed_at {
                                    Some(t) => t,
                                    None => {
                                        let t = Instant::now();
                                        downed_at = Some(t);
                                        last_revive_try = None;
                                        g.on_downed_start();
                                        revive_log = Some("检测到倒地，3 秒后自动复活...");
                                        t
                                    }
                                };
                                let el = start.elapsed();
                                revive_cd = Some((3.0 - el.as_secs_f32()).max(0.0));
                                if el >= Duration::from_secs(3)
                                    && last_revive_try.map_or(true, |t| t.elapsed() >= Duration::from_millis(800))
                                {
                                    g.trigger_revive();
                                    last_revive_try = Some(Instant::now());
                                }
                            }
                        }
                    }
                } else if was_revive {
                    g.disarm_auto_revive();
                    was_revive = false;
                    downed_at = None;
                    last_revive_try = None;
                }

                let want = (g.scratch, deflect, cfg.deflect_unblockable);
                if applied_deflect != Some(want) {
                    match g.set_auto_deflect(deflect, cfg.deflect_unblockable) {
                        Ok(()) => {
                            applied_deflect = Some(want);
                            info.last_err = None;
                        }
                        Err(e) => {
                            deflect_err = Some(e);
                            applied_deflect = Some((g.scratch, false, cfg.deflect_unblockable));
                        }
                    }
                }
                info.hooked = g.deflect_hooked();
                info.count = g.deflect_count();
            }
        } else {
            applied_deflect = None;
            was_god = false;
            was_goods = false;
            was_revive = false;
            was_twiggy = false;
            last_twiggy_chk = None;
            was_fly = false;
            last_fly_pl = None;
            downed_at = None;
            last_revive_try = None;
        }
        if let Some(msg) = revive_log { s.log(msg); }
        s.revive_countdown = revive_cd;
        s.fly_y = cur_fly_y;
        if let Some(e) = fly_err {
            s.fly_mode = false;
            s.fly_y = None;
            s.log(format!("飞行模式失败：{e}"));
        }
        if let Some(e) = deflect_err {
            s.deflect = false;
            info.last_err = Some(e.clone());
            s.log(format!("自动格挡失败：{e}"));
        }
        if lost {
            s.game = None;
            applied_deflect = None;
            was_god = false;
            was_goods = false;
            was_revive = false;
            was_twiggy = false;
            last_twiggy_chk = None;
            was_fly = false;
            last_fly_pl = None;
            downed_at = None;
            last_revive_try = None;
            s.revive_countdown = None;
            s.fly_y = None;
            info.hooked = false;
            s.log("游戏已退出，连接断开");
        }
        s.dinfo = info;
        if s.game.is_none() {
            s.allies.clear();
            s.nearby.clear();
            s.pending_spawn = None;
        } else if last_summon.elapsed() >= Duration::from_millis(250) {
            last_summon = Instant::now();
            summon_tick(&mut s);
        }
    }
}

fn onoff(b: bool) -> &'static str { if b { "开" } else { "关" } }

use theme::{
    card_tagged, chamfer_btn, chamfer_tl_br, glass, line_color, nav_tab, paint_title_sigil,
    rgba, toggle_switch, ACCENT, BAD, DIM, GOLD, GOOD, MUTED, ORCHID, TEXT,
};
use eframe::egui::{Color32, FontId, RichText, Sense, Shape, Stroke, Vec2};

#[derive(PartialEq, Clone, Copy)]
enum Tab { Common, Item, Relic, Executor, Summon, About }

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
    fav_only: bool,
    key: String,
    families: Vec<(i64, String, Vec<usize>)>,
    sel: Option<usize>,
}
impl WeaponBrowser {
    fn new() -> Self { Self { cat: None, filter: String::new(), mod_only: false, fav_only: false, key: "\u{0}".into(), families: vec![], sel: None } }
    fn refresh(&mut self, ws: &[Weapon], favs: &BTreeSet<i64>, fav_ver: u64) {
        let key = format!("{:?}\u{1}{}\u{1}{}\u{1}{}\u{1}{}", self.cat, self.filter, self.mod_only, self.fav_only, if self.fav_only { fav_ver } else { 0 });
        if key == self.key { return; }
        self.key = key;
        let f = self.filter.trim().to_lowercase();
        let mut fams: Vec<(i64, String, Vec<usize>)> = vec![];
        let mut idx: std::collections::HashMap<(i64, &str), usize> = Default::default();
        for (i, w) in ws.iter().enumerate() {
            if self.cat.as_deref().map_or(false, |c| c != w.cat) { continue; }
            if self.mod_only && !w.is_mod { continue; }
            if self.fav_only && !favs.contains(&w.id) { continue; }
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
    rune_mul: f32,
    atk_on: bool,
    def_on: bool,
    rune_on: bool,
    level_input: i32,
    remember: bool,
    last_saved: Option<config::SavedState>,
    binding_hotkey: Option<(usize, KeyCapture)>,
    favorites: BTreeSet<i64>,
    fav_ver: u64,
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
    boss_group: usize,
    boss_filter: String,
    boss_sel: Option<usize>,
    custom_npc: i32,
    custom_think: i32,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> App {
        theme::apply(&cc.egui_ctx);
        let loaded = config::SavedState::load();
        let restored = loaded.as_ref().map_or(false, |c| c.remember);
        let mut init = if restored {
            loaded.clone().unwrap()
        } else {
            config::SavedState::default()
        };
        // Custom hotkeys & item favorites are ALWAYS restored regardless of `remember`.
        if let Some(cfg) = &loaded {
            init.hotkeys = cfg.hotkeys;
            init.favorites = cfg.favorites.clone();
        }
        let favorites: BTreeSet<i64> = init.favorites.iter().copied().collect();
        let sh = Arc::new(Mutex::new(Shared {
            game: None, lock_hp: init.lock_hp, lock_fp: init.lock_fp, lock_st: init.lock_st,
            immune: init.immune, god: init.god,
            inf_skill: init.inf_skill, auto_revive: init.auto_revive, inf_goods: init.inf_goods,
            twiggy_tear: init.twiggy_tear, fly_mode: false, fly_speed: init.fly_speed, fly_y: None,
            revive_countdown: None, deflect: init.deflect,
            dcfg: init.dcfg.clone(),
            dinfo: DeflectInfo::default(),
            hotkeys: init.hotkeys,
            hotkey_paused: false,
            allies: vec![], ally_god: true, ally_follow: true, follow_dist: 25.0,
            pending_spawn: None, nearby: vec![],
            dirty: false, log: vec![],
        }));
        { let sh2 = sh.clone(); std::thread::spawn(move || worker(sh2)); }
        let mut app = App {
            sh, lists: load_lists(), bg: theme::Background::load(&cc.egui_ctx), tab: Tab::Common,
            atk_mul: init.atk_mul, def_mul: init.def_mul, rune_mul: init.rune_mul,
            atk_on: init.atk_on, def_on: init.def_on, rune_on: init.rune_on,
            level_input: init.level_input,
            remember: init.remember, last_saved: Some(init.for_persistence()),
            binding_hotkey: None,
            favorites, fav_ver: 1,
            runes_input: init.runes_input, add_amount: init.add_amount,
            cat: ItemCat::Weapon, wb: WeaponBrowser::new(), tb: WeaponBrowser::new(), gb: WeaponBrowser::new(), rb: RelicBrowser::new(),
            eff: [Picker::new(), Picker::new(), Picker::new()], art: Picker::new(), mag: [Picker::new(), Picker::new()],
            tier: 0, eff_tier: 0, qty: 1,
            rattr: [Picker::new(), Picker::new(), Picker::new()], rdeb: [Picker::new(), Picker::new(), Picker::new()],
            boss_group: 0, boss_filter: String::new(), boss_sel: None, custom_npc: 0, custom_think: 0,
        };
        if restored { app.sh.lock().unwrap().log("已自动恢复上次状态"); }
        match std::env::var("JIMI_TEST_TAB").as_deref() { // dev only
            Ok("item") => { app.tab = Tab::Item; app.wb.cat = Some("刀".into()); }
            Ok("tal") => { app.tab = Tab::Item; app.cat = ItemCat::Talisman; }
            Ok("goods") => { app.tab = Tab::Item; app.cat = ItemCat::Goods; app.gb.cat = Some("投掷物".into()); }
            Ok("relic") => app.tab = Tab::Relic,
            Ok("exec") => app.tab = Tab::Executor,
            Ok("summon") => { app.tab = Tab::Summon; app.boss_sel = Some(3); }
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
            god: s.god, immune: s.immune,
            inf_skill: s.inf_skill, auto_revive: s.auto_revive, inf_goods: s.inf_goods,
            twiggy_tear: s.twiggy_tear,
            deflect: s.deflect,
            atk_mul: self.atk_mul, def_mul: self.def_mul, rune_mul: self.rune_mul,
            atk_on: self.atk_on, def_on: self.def_on, rune_on: self.rune_on,
            level_input: self.level_input, fly_speed: s.fly_speed,
            runes_input: self.runes_input, add_amount: self.add_amount,
            dcfg: s.dcfg.clone(),
            hotkeys: s.hotkeys,
            favorites: self.favorites.iter().copied().collect(),
        }
    }

    fn sync_config(&mut self) {
        { let mut s = self.sh.lock().unwrap(); s.dirty = false; }
        let cur = self.snapshot().for_persistence();
        if self.last_saved.as_ref() != Some(&cur) {
            cur.save();
            self.last_saved = Some(cur);
        }
    }

    fn poll_hotkey_capture(&mut self) {
        let ev = self.binding_hotkey.as_mut().and_then(|(idx, cap)| cap.poll().map(|e| (*idx, e)));
        if let Some((idx, ev)) = ev {
            self.binding_hotkey = None;
            let mut s = self.sh.lock().unwrap();
            s.hotkey_paused = false;
            match ev {
                CaptureEvent::Cancel => {
                    s.log(format!("已取消修改「{}」热键", HOTKEY_NAMES[idx]));
                }
                CaptureEvent::Clear => {
                    s.hotkeys[idx] = 0;
                    s.dirty = true;
                    s.log(format!("已清除「{}」的热键绑定", HOTKEY_NAMES[idx]));
                }
                CaptureEvent::Key(vk) => {
                    let mut cleared = None;
                    for j in 0..HOTKEY_COUNT {
                        if j != idx && s.hotkeys[j] == vk {
                            s.hotkeys[j] = 0;
                            cleared = Some(HOTKEY_NAMES[j]);
                        }
                    }
                    s.hotkeys[idx] = vk;
                    s.dirty = true;
                    let kname = input::vk_name(vk);
                    if let Some(old) = cleared {
                        s.log(format!("已将「{}」热键设为 {kname}（原「{old}」已解绑）", HOTKEY_NAMES[idx]));
                    } else {
                        s.log(format!("已将「{}」热键设为 {kname}", HOTKEY_NAMES[idx]));
                    }
                }
            }
        } else {
            let paused = self.binding_hotkey.is_some();
            let mut s = self.sh.lock().unwrap();
            if s.hotkey_paused != paused {
                s.hotkey_paused = paused;
            }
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
            if self.rune_on {
                let m = self.rune_mul;
                let r = self.with_game(|g| g.set_rune_mul(true, m));
                self.report(r, |_| format!("已恢复卢恩掉落倍率 ×{m}"));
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
        self.poll_hotkey_capture();
        let repaint_ms = if self.binding_hotkey.is_some() { 25 } else { 200 };
        ui.ctx().request_repaint_after(Duration::from_millis(repaint_ms));
        if let Some(bg) = &self.bg { bg.paint(ui); }
        let (connected, pid, missing_cnt) = {
            let s = self.sh.lock().unwrap();
            (s.game.is_some(), s.game.as_ref().map(|g| g.p.pid).unwrap_or(0), s.game.as_ref().map(|g| g.missing.len()).unwrap_or(0))
        };
        egui::Panel::top("top").frame(egui::Frame::new().inner_margin(egui::Margin { left: 22, right: 22, top: 10, bottom: 8 })).show(ui, |ui| {
            // Top bar matching `.top-bar` in physics-void-vortex
            ui.horizontal(|ui| {
                ui.label(RichText::new("◆ Void Yggdrasil · 黑夜君临 1.03.3 · HajimiMod").size(14.5).italics().color(ORCHID));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if chamfer_btn(ui, "重新连接", false, Vec2::new(92.0, 30.0)).clicked() { self.connect(); }
                    ui.add_space(6.0);
                    let (dot_col, status_txt) = if connected && missing_cnt == 0 {
                        (GOOD, format!("● 已连接 · PID {pid}"))
                    } else if connected {
                        (BAD, format!("▲ 已连接 · PID {pid}（缺 {missing_cnt} 项）"))
                    } else {
                        (BAD, "○ 未连接游戏".to_string())
                    };
                    egui::Frame::new()
                        .fill(glass(190))
                        .stroke(Stroke::new(1.0, rgba(dot_col, 110)))
                        .corner_radius(3)
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(status_txt).size(14.0).color(dot_col));
                        });
                });
            });

            // Centered luminous title + ornamental sigil wave (`.title` + `.sig`)
            ui.vertical_centered(|ui| {
                let title_font = FontId::proportional(32.0);
                let title_str = "J I M I _ K I L L E R";
                let galley = ui.painter().layout_no_wrap(title_str.into(), title_font.clone(), Color32::WHITE);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x + 24.0, galley.size().y + 4.0), Sense::hover());
                let center = rect.center() - galley.size() * 0.5;
                let p = ui.painter();
                // Multi-pass soft violet bloom behind title (CSS text-shadow equivalent)
                for (dx, dy, a) in [(-2.0, 0.0, 38), (2.0, 0.0, 38), (0.0, -2.0, 38), (0.0, 2.0, 38), (0.0, 0.0, 75)] {
                    let g = p.layout_no_wrap(title_str.into(), title_font.clone(), rgba(ACCENT, a));
                    p.galley(center + Vec2::new(dx, dy), g, rgba(ACCENT, a));
                }
                let main_g = p.layout_no_wrap(title_str.into(), title_font, Color32::from_rgb(0xF6, 0xEE, 0xFF));
                p.galley(center, main_g, Color32::from_rgb(0xF6, 0xEE, 0xFF));
                paint_title_sigil(ui, 280.0);
            });

            ui.add_space(4.0);

            // 5-column chamfered `.chap-nav` tab bar
            let tabs = [
                (Tab::Common,   "01 · CORE",   "常 用",       "开关 · 一键通关 · 货币"),
                (Tab::Item,     "02 · ARMORY", "物品 / 装备", "武器 · 护符 · 道具 · 收藏"),
                (Tab::Relic,    "03 · RELICS", "遗 物",       "词条 · 深夜遗物注入"),
                (Tab::Executor, "04 · PARRY",  "自动格挡",    "Hitbox 受击直触弹刀"),
                (Tab::Summon,   "05 · ALLY",   "召唤 BOSS",   "召唤助战 · 策反敌人"),
                (Tab::About,    "06 · CODEX",  "说 明",       "使用说明 · 特征码地址"),
            ];
            ui.columns(6, |cols| {
                for (i, (t, num, name, sub)) in tabs.into_iter().enumerate() {
                    if nav_tab(&mut cols[i], num, name, sub, self.tab == t).clicked() {
                        self.tab = t;
                    }
                }
            });
        });
        egui::Panel::bottom("log").resizable(true).default_size(116.0)
            .frame(egui::Frame::new().inner_margin(egui::Margin { left: 22, right: 22, top: 4, bottom: 10 })).show(ui, |ui| {
            let bg_idx = ui.painter().add(Shape::Noop);
            let inner = egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    for l in self.sh.lock().unwrap().log.iter() {
                        ui.label(RichText::new(format!("› {l}")).size(15.0).color(DIM));
                    }
                });
            });
            let r = inner.response.rect;
            ui.painter().set(bg_idx, Shape::convex_polygon(
                chamfer_tl_br(r, 10.0),
                glass(212),
                Stroke::new(1.0, line_color(52)),
            ));
        });
        egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin { left: 22, right: 22, top: 4, bottom: 4 })).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.tab {
                Tab::Common => self.ui_common(ui),
                Tab::Item => self.ui_item(ui),
                Tab::Relic => self.ui_relic(ui),
                Tab::Executor => self.ui_exec(ui),
                Tab::Summon => self.ui_summon(ui),
                Tab::About => self.ui_about(ui),
            });
        });
        self.sync_config();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.sync_config();
        if let Ok(mut s) = self.sh.lock() {
            s.deflect = false;
            s.fly_mode = false;
            s.twiggy_tear = false;
            let allies = std::mem::take(&mut s.allies);
            if let Some(g) = s.game.as_mut() {
                for a in &allies { g.dismiss(a); }
                g.restore_all(); g.p.free(g.scratch);
            }
        }
    }
}

fn hotkey_badge(ui: &mut egui::Ui, vk: u16, idx: usize, binding: &mut Option<(usize, KeyCapture)>) {
    let listening = binding.as_ref().map_or(false, |(b, _)| *b == idx);
    let label = if listening {
        "按任意键 (Esc取消/Del清除)".to_string()
    } else {
        input::vk_name(vk)
    };
    let font = FontId::monospace(14.5);
    let galley = ui.painter().layout_no_wrap(label.clone(), font.clone(), Color32::WHITE);
    let min_w = if listening { galley.size().x + 24.0 } else { (galley.size().x + 22.0).max(76.0) };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(min_w, 28.0), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();

    let (fill, stroke, text_col) = if listening {
        (
            Color32::from_rgba_premultiplied(76, 48, 16, 232),
            Stroke::new(1.5, GOLD),
            GOLD,
        )
    } else if hovered {
        (
            Color32::from_rgba_premultiplied(44, 22, 74, 228),
            Stroke::new(1.2, ACCENT),
            ORCHID,
        )
    } else if vk == 0 {
        (glass(185), Stroke::new(1.0, line_color(40)), MUTED)
    } else {
        (glass(205), Stroke::new(1.0, rgba(ACCENT, 115)), ORCHID)
    };

    p.add(Shape::convex_polygon(chamfer_tl_br(rect, 6.0), fill, stroke));
    let galley = p.layout_no_wrap(label, font, text_col);
    p.galley(rect.center() - galley.size() * 0.5, galley, text_col);

    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("点击自定义热键（Esc 取消，Delete / Backspace 清除绑定）");
    if resp.clicked() {
        if listening {
            *binding = None;
        } else {
            *binding = Some((idx, KeyCapture::begin()));
        }
    }
}

fn toggle(ui: &mut egui::Ui, v: &mut bool, title: &str, sub: &str, key: &str) {
    ui.horizontal(|ui| {
        if toggle_switch(ui, v).changed() {
            sound::play(*v);
        }
        ui.add_space(4.0);
        ui.label(RichText::new(title).size(19.0).strong().color(if *v { Color32::WHITE } else { TEXT }));
        ui.label(RichText::new(sub).size(15.5).color(DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            egui::Frame::new()
                .fill(glass(175))
                .stroke(Stroke::new(1.0, line_color(44)))
                .corner_radius(3)
                .inner_margin(egui::Margin::symmetric(10, 3))
                .show(ui, |ui| {
                    ui.label(RichText::new(key).size(14.0).color(MUTED).monospace());
                });
        });
    });
}

fn toggle_hk(
    ui: &mut egui::Ui,
    v: &mut bool,
    title: &str,
    sub: &str,
    vk: u16,
    idx: usize,
    binding: &mut Option<(usize, KeyCapture)>,
) {
    ui.horizontal(|ui| {
        if toggle_switch(ui, v).changed() {
            sound::play(*v);
        }
        ui.add_space(4.0);
        ui.label(RichText::new(title).size(19.0).strong().color(if *v { Color32::WHITE } else { TEXT }));
        ui.label(RichText::new(sub).size(15.5).color(DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            hotkey_badge(ui, vk, idx, binding);
        });
    });
}

impl App {
    fn ui_common(&mut self, ui: &mut egui::Ui) {
        let mut reset_hk = false;
        card_tagged(ui, "01 · SWITCHES", "核心开关", |ui| {
            let mut s = self.sh.lock().unwrap();
            let hks = s.hotkeys;
            toggle_hk(ui, &mut s.lock_hp, "锁血", "血量一直满", hks[HK_LOCK_HP], HK_LOCK_HP, &mut self.binding_hotkey);
            toggle_hk(ui, &mut s.lock_fp, "锁蓝", "专注值（FP）一直满", hks[HK_LOCK_FP], HK_LOCK_FP, &mut self.binding_hotkey);
            toggle_hk(ui, &mut s.lock_st, "锁绿", "精力（耐力）一直满", hks[HK_LOCK_ST], HK_LOCK_ST, &mut self.binding_hotkey);
            toggle_hk(ui, &mut s.god, "无敌（无 Hitbox）", "取消受击判定：攻击直接穿过身体，不掉血、不硬直、不积异常（开着时自动格挡不会触发）", hks[HK_GOD], HK_GOD, &mut self.binding_hotkey);
            toggle_hk(ui, &mut s.inf_skill, "无限大招 / 技艺", "大招槽始终满、技艺零冷却（含多段充能）", hks[HK_INF_SKILL], HK_INF_SKILL, &mut self.binding_hotkey);
            toggle_hk(ui, &mut s.auto_revive, "倒地三秒复活", "单人/联机致命伤均进入倒地状态，3 秒后自动满血复活", hks[HK_REVIVE], HK_REVIVE, &mut self.binding_hotkey);
            toggle_hk(ui, &mut s.inf_goods, "无限道具", "圣杯瓶、投掷物、增益道具、复活护符等使用不消耗", hks[HK_INF_GOODS], HK_INF_GOODS, &mut self.binding_hotkey);
            toggle_hk(ui, &mut s.immune, "免疫异常", "毒 / 腐败 / 出血 / 死疫 / 冻伤 / 睡眠 / 发狂", hks[HK_IMMUNE], HK_IMMUNE, &mut self.binding_hotkey);
            toggle_hk(ui, &mut s.twiggy_tear, "死亡不掉卢恩（细枝破露滴）", "附加「细枝破露滴」原生露滴效果与状态图标，死亡不掉卢恩与等级", hks[HK_TWIGGY], HK_TWIGGY, &mut self.binding_hotkey);
            toggle_hk(ui, &mut s.fly_mode, "飞行模式", "无重力悬空（原生 WASD 水平移动），按住上升/下降热键自由升降", hks[HK_FLY], HK_FLY, &mut self.binding_hotkey);
            ui.horizontal(|ui| {
                ui.add_space(60.0);
                ui.label(RichText::new("向上飞行").size(14.5).color(DIM));
                hotkey_badge(ui, hks[HK_FLY_UP], HK_FLY_UP, &mut self.binding_hotkey);
                ui.add_space(8.0);
                ui.label(RichText::new("向下飞行").size(14.5).color(DIM));
                hotkey_badge(ui, hks[HK_FLY_DOWN], HK_FLY_DOWN, &mut self.binding_hotkey);
                ui.add_space(12.0);
                ui.label(RichText::new("升降速度").size(14.5).color(DIM));
                ui.add(egui::DragValue::new(&mut s.fly_speed).range(2.0..=50.0).speed(0.5).suffix(" m/s"));
                if let Some(y) = s.fly_y {
                    ui.add_space(10.0);
                    ui.label(RichText::new(format!("● 高度 Y {y:.1}")).size(14.5).color(GOOD).monospace());
                }
            });
            if let Some(cd) = s.revive_countdown {
                ui.label(RichText::new(format!("● 倒地中：{cd:.1} 秒后自动复活…")).size(18.0).strong().color(ORCHID));
            }
            if let Some((c, m)) = s.game.as_ref().and_then(|g| g.hp()) {
                let fp_st = s.game.as_ref().and_then(|g| g.fp_st());
                let stat = match fp_st {
                    Some((f, fm, st, sm)) => format!("生命 {c}/{m}　·　专注 {f}/{fm}　·　精力 {st}/{sm}"),
                    None => format!("生命 {c}/{m}"),
                };
                ui.add_space(2.0);
                ui.label(RichText::new(stat).size(15.5).color(GOOD).monospace());
            }
            drop(s);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("点击滑钮开关，点击右侧徽章自定义热键（Delete 清除）").color(MUTED).small());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if chamfer_btn(ui, "恢复默认热键", false, Vec2::new(118.0, 28.0)).clicked() { reset_hk = true; }
                });
            });
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, line_color(38)));
            ui.add_space(6.0);
            let before = self.remember;
            toggle(ui, &mut self.remember, "记住上次状态", "开启后自动保存开关、倍率与弹刀参数，下次打开自动恢复（热键与物品收藏始终保存）", "自动");
            if self.remember != before {
                let msg = if self.remember { "已开启「记住上次状态」（将保存在 Jimi_killer.json）" } else { "已关闭「记住上次状态」（自定义热键与收藏仍保留）" };
                self.sh.lock().unwrap().log(msg);
            }
        });
        if reset_hk {
            self.binding_hotkey = None;
            let mut s = self.sh.lock().unwrap();
            s.hotkeys = DEFAULT_HOTKEYS;
            s.hotkey_paused = false;
            s.dirty = true;
            s.log("已恢复全部默认热键");
        }
        ui.add_space(10.0);
        let mut want_level: Option<i32> = None;
        card_tagged(ui, "02 · LEVEL", "快捷升级 / 等级设置", |ui| {
            let cur_lv = self.with_game(|g| Ok(g.level())).ok().flatten();
            ui.horizontal(|ui| {
                ui.add_sized([120.0, 30.0], egui::Label::new(RichText::new("当前等级").color(DIM)));
                let lv_txt = cur_lv.map_or("-".into(), |v| format!("Lv. {v}"));
                ui.label(RichText::new(lv_txt).size(20.0).strong().color(ORCHID).monospace());
                ui.add_space(14.0);
                if chamfer_btn(ui, "-1 级", false, Vec2::new(66.0, 30.0)).clicked() {
                    if let Some(c) = cur_lv { want_level = Some((c - 1).clamp(1, 15)); }
                }
                if chamfer_btn(ui, "+1 级", true, Vec2::new(66.0, 30.0)).clicked() {
                    if let Some(c) = cur_lv { want_level = Some((c + 1).clamp(1, 15)); }
                }
                ui.add_space(8.0);
                for preset in [5, 10, 12, 15] {
                    let lbl = if preset == 15 { "Lv.15 满级".to_string() } else { format!("Lv.{preset}") };
                    if chamfer_btn(ui, &lbl, preset == 15, Vec2::new(62.0, 30.0)).clicked() {
                        want_level = Some(preset);
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.add_sized([120.0, 30.0], egui::Label::new(RichText::new("指定等级").color(DIM)));
                ui.add(egui::DragValue::new(&mut self.level_input).range(1..=15).prefix("Lv. "));
                if chamfer_btn(ui, "设为该等级", false, Vec2::new(106.0, 30.0)).clicked() {
                    want_level = Some(self.level_input);
                }
            });
            ui.label(RichText::new("调用游戏原生升级重算函数，同步刷新八维属性、血/蓝/精上限与装备补正并回满状态（1–15 级）。").color(MUTED).small());
        });
        if let Some(lv) = want_level {
            self.level_input = lv;
            let r = self.with_game(|g| g.set_level(lv));
            sound::play(r.is_ok());
            self.report(r, |v| format!("等级已设为 Lv.{v}（属性与血蓝精上限已同步更新）"));
        }
        ui.add_space(10.0);
        let mut do_clear = false;
        card_tagged(ui, "03 · EXPEDITION", "局内快捷操作", |ui| {
            let (mode, clear_vk) = {
                let s = self.sh.lock().unwrap();
                (s.game.as_ref().and_then(|g| g.game_mode()), s.hotkeys[HK_CLEAR])
            };
            ui.horizontal(|ui| {
                if chamfer_btn(ui, "◆ 局内一键通关", true, Vec2::new(196.0, 38.0)).clicked() { do_clear = true; }
                ui.add_space(12.0);
                match mode {
                    Some(2) => { ui.label(RichText::new("● 当前：出击局内（可触发）").size(16.0).color(GOOD).strong()); }
                    Some(1) => { ui.label(RichText::new("○ 当前：圆桌厅堂（进局后可用）").size(16.0).color(DIM)); }
                    Some(m) => { ui.label(RichText::new(format!("○ 当前：非出击模式 ({m})")).size(16.0).color(DIM)); }
                    None => { ui.label(RichText::new("○ 未连接游戏").size(16.0).color(MUTED)); }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    hotkey_badge(ui, clear_vk, HK_CLEAR, &mut self.binding_hotkey);
                });
            });
            ui.label(RichText::new("在出击第 1 / 2 / 3 天局内直接标记黑夜王讨伐并进入胜利结算界面（发放暗痕 / 遗物并返回圆桌厅堂）；圆桌厅堂自动保护防误触。").color(MUTED).small());
        });
        if do_clear {
            let r = self.with_game(|g| g.instant_clear());
            sound::play(r.is_ok());
            self.report(r, |m| m);
        }
        ui.add_space(10.0);
        card_tagged(ui, "04 · MULTIPLIER", "攻击 / 防御 / 卢恩倍率", |ui| {
            ui.horizontal(|ui| {
                ui.add_sized([135.0, 30.0], egui::Label::new(RichText::new("攻击倍率  ×").color(DIM)));
                ui.add(egui::DragValue::new(&mut self.atk_mul).range(0.1..=100.0).speed(0.1));
                if chamfer_btn(ui, "应用", true, Vec2::new(68.0, 30.0)).clicked() {
                    let m = self.atk_mul;
                    let r = self.with_game(|g| g.atk_scale("pc", "AtkParam_Pc", m, true));
                    if r.is_ok() { self.atk_on = true; sound::play(true); }
                    self.report(r, |n| format!("攻击倍率 ×{m} 已应用（{n} 行）"));
                }
                if chamfer_btn(ui, "还原", false, Vec2::new(68.0, 30.0)).clicked() { let _ = self.with_game(|g| { g.atk_restore("pc"); Ok(()) }); self.atk_on = false; sound::play(false); self.sh.lock().unwrap().log("攻击倍率已还原"); }
                if self.atk_on { ui.label(RichText::new("● 已生效").size(15.5).color(GOOD)); }
            });
            ui.horizontal(|ui| {
                ui.add_sized([135.0, 30.0], egui::Label::new(RichText::new("防御倍率  ÷").color(DIM)));
                ui.add(egui::DragValue::new(&mut self.def_mul).range(0.1..=100.0).speed(0.1));
                if chamfer_btn(ui, "应用", true, Vec2::new(68.0, 30.0)).clicked() {
                    let m = self.def_mul;
                    let r = self.with_game(|g| g.atk_scale("npc", "AtkParam_Npc", 1.0 / m, false));
                    if r.is_ok() { self.def_on = true; sound::play(true); }
                    self.report(r, |n| format!("防御倍率 ÷{m} 已应用（{n} 行）"));
                }
                if chamfer_btn(ui, "还原", false, Vec2::new(68.0, 30.0)).clicked() { let _ = self.with_game(|g| { g.atk_restore("npc"); Ok(()) }); self.def_on = false; sound::play(false); self.sh.lock().unwrap().log("防御倍率已还原"); }
                if self.def_on { ui.label(RichText::new("● 已生效").size(15.5).color(GOOD)); }
            });
            ui.horizontal(|ui| {
                ui.add_sized([135.0, 30.0], egui::Label::new(RichText::new("卢恩倍率  ×").color(DIM)));
                ui.add(egui::DragValue::new(&mut self.rune_mul).range(0.1..=100.0).speed(0.1));
                if chamfer_btn(ui, "应用", true, Vec2::new(68.0, 30.0)).clicked() {
                    let m = self.rune_mul;
                    let r = self.with_game(|g| g.set_rune_mul(true, m));
                    if r.is_ok() { self.rune_on = true; sound::play(true); }
                    self.report(r, |_| format!("卢恩掉落倍率 ×{m} 已应用"));
                }
                if chamfer_btn(ui, "还原", false, Vec2::new(68.0, 30.0)).clicked() {
                    let _ = self.with_game(|g| g.set_rune_mul(false, 1.0));
                    self.rune_on = false;
                    sound::play(false);
                    self.sh.lock().unwrap().log("卢恩掉落倍率已还原");
                }
                if self.rune_on { ui.label(RichText::new("● 已生效").size(15.5).color(GOOD)); }
            });
            ui.label(RichText::new("攻击：你方伤害 ×N　·　防御：敌方伤害 ÷N　·　卢恩：击杀/掉落获取卢恩 ×N（不影响消费与手动加卢恩，关闭自动还原）").color(MUTED).small());
        });
        ui.add_space(10.0);
        card_tagged(ui, "05 · CURRENCY", "卢恩 / 暗痕 / 君王印记", |ui| {
            let cur = self.with_game(|g| Ok(g.runes())).ok().flatten();
            ui.horizontal(|ui| {
                ui.add_sized([135.0, 30.0], egui::Label::new(RichText::new("当前卢恩").color(DIM)));
                ui.label(RichText::new(cur.map_or("-".into(), |v| v.to_string())).size(20.0).strong().color(ORCHID).monospace());
                ui.add_space(16.0);
                ui.add(egui::DragValue::new(&mut self.runes_input).range(0..=99_999_999));
                if chamfer_btn(ui, "设为该值", false, Vec2::new(92.0, 30.0)).clicked() {
                    let v = self.runes_input;
                    let r = self.with_game(|g| if g.set_runes(v) { Ok(()) } else { Err("写入失败（还没进入游戏？）".into()) });
                    self.report(r, |_| format!("卢恩设为 {v}"));
                }
            });
            for (i, name) in ["卢恩", "暗痕", "君王印记"].iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_sized([135.0, 30.0], egui::Label::new(RichText::new(format!("增加{name}")).color(DIM)));
                    ui.add(egui::DragValue::new(&mut self.add_amount[i]).range(-9_999_999..=9_999_999));
                    if chamfer_btn(ui, "增加", false, Vec2::new(72.0, 30.0)).clicked() {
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
                if chamfer_btn(ui, n, on, Vec2::new(136.0, 36.0)).clicked() { self.cat = c; }
            }
        });
        ui.add_space(6.0);
        let mut fav_log: Option<String> = None;
        let chosen: Option<(i64, String)> = match self.cat {
            ItemCat::Weapon => browser(ui, "w", &self.lists.weapons, &self.lists.weapon_cats, &mut self.wb, &mut self.favorites, &mut self.fav_ver, &mut fav_log, "武器类型", "把", "搜索武器名 / ID，例如 黑刀、火焰"),
            ItemCat::Talisman => browser(ui, "t", &self.lists.talismans, &self.lists.talisman_cats, &mut self.tb, &mut self.favorites, &mut self.fav_ver, &mut fav_log, "护符分类", "个", "搜索护符名 / ID"),
            ItemCat::Goods => browser(ui, "g", &self.lists.goods, &self.lists.goods_cats, &mut self.gb, &mut self.favorites, &mut self.fav_ver, &mut fav_log, "道具分类", "个", "搜索道具名 / ID"),
        };
        if let Some(m) = fav_log { self.sh.lock().unwrap().log(m); }
        ui.add_space(10.0);
        card_tagged(ui, "INJECT", "物品属性与注入", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("已选：").color(DIM));
                match &chosen {
                    Some((id, n)) => {
                        ui.label(RichText::new(n).size(21.0).strong().color(ORCHID));
                        ui.label(RichText::new(format!("ID {id:08X}")).color(MUTED).monospace());
                        ui.add_space(10.0);
                        let starred = self.favorites.contains(id);
                        let lbl = if starred { "★ 已收藏" } else { "☆ 收藏" };
                        if chamfer_btn(ui, lbl, starred, Vec2::new(92.0, 30.0)).clicked() {
                            if starred {
                                self.favorites.remove(id);
                                self.sh.lock().unwrap().log(format!("☆ 已取消收藏：{n}"));
                            } else {
                                self.favorites.insert(*id);
                                self.sh.lock().unwrap().log(format!("★ 已收藏：{n}"));
                            }
                            self.fav_ver = self.fav_ver.wrapping_add(1);
                        }
                    }
                    None => { ui.label(RichText::new("（在上面点选一项）").color(MUTED)); }
                }
            });
            if self.cat == ItemCat::Weapon {
                ui.horizontal(|ui| {
                    ui.add_sized([150.0, 32.0], egui::Label::new(RichText::new("强化等级").color(DIM)));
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
                ui.label(RichText::new("法术只对法杖 / 圣印记生效").color(MUTED).small());
            }
            if self.cat == ItemCat::Goods {
                ui.horizontal(|ui| { ui.add_sized([150.0, 32.0], egui::Label::new(RichText::new("数量").color(DIM))); ui.add(egui::DragValue::new(&mut self.qty).range(1..=8)); });
            }
            ui.add_space(8.0);
            if chamfer_btn(ui, "注入到背包 / 装备栏", true, Vec2::new(220.0, 40.0)).clicked() {
                if let Some((id, name)) = chosen.clone() { self.do_inject(id, name); }
                else { self.sh.lock().unwrap().log("请先选择要注入的物品"); }
            }
            ui.label(RichText::new("武器放进空的武器栏（没有空位就替换右手第 2 把）；护符放进护符栏；道具进背包（最多 8 个）。").color(MUTED).small());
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
        card_tagged(ui, "RELIC INJECT", "词条与注入", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("已选遗物：").color(DIM));
                match picked {
                    Some(i) => {
                        let r = &self.lists.relics[i];
                        let (t, c) = RELIC_COLORS.get(r.color as usize).copied().unwrap_or(("?", DIM));
                        ui.label(RichText::new("●").size(20.0).color(c));
                        ui.label(RichText::new(&r.name).size(20.5).strong().color(ORCHID));
                        ui.label(RichText::new(format!("{t}色 · {} · ID {}", if r.deep { "深夜" } else { "普通" }, r.id)).color(MUTED));
                    }
                    None => { ui.label(RichText::new("（在上面点选一个遗物）").color(MUTED)); }
                }
            });
            ui.label(RichText::new("选遗物种类和最多 3 条词条（负面词条给深夜遗物用），注入后去背包 / 遗物仪式查看。").color(MUTED).small());
            ui.add_space(4.0);
            for k in 0..3 {
                combo(ui, &format!("ra{k}"), &format!("词条 {}", k + 1), &self.lists.relic_effects, &mut self.rattr[k], 520.0);
                combo(ui, &format!("rd{k}"), &format!("　└ 负面 {}", k + 1), &self.lists.relic_debuffs, &mut self.rdeb[k], 520.0);
            }
            ui.add_space(8.0);
            if chamfer_btn(ui, "注入遗物", true, Vec2::new(190.0, 40.0)).clicked() {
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
        let deflect_vk = s.hotkeys[HK_DEFLECT];
        card_tagged(ui, "HITBOX PARRY", "自动格挡（Hitbox 受击直触 · 不占按键）", |ui| {
            toggle_hk(ui, &mut s.deflect, "自动格挡 / 弹刀", "攻击碰到玩家 Hitbox 时直接触发格挡动作与完美弹刀效果", deflect_vk, HK_DEFLECT, &mut self.binding_hotkey);
            ui.add_space(4.0);
            toggle(ui, &mut s.dcfg.deflect_unblockable, "强行弹反不可格挡攻击", "连带弹反标记为不可防御的招式（掉落 / 毒出血等非攻击伤害始终自动跳过）", "可选");
            ui.add_space(6.0);
            for line in [
                "• 不模拟任何键盘/鼠标按键，不占用右键或任何热键，后台窗口也能生效。",
                "• 360° 全方向受击直触：0 掉血、0 精力消耗（不破防）、自动触发火花 / 金属弹刀音效 / 敌人架势伤害与弹反遗物效果。",
                "• 执行者拔出诅咒刀时直接触发金光完美弹刀并正常充能；其它角色/武器触发对应格挡动作与防御反击窗口。",
                "• 关闭开关或退出修改器时自动还原游戏原始指令。",
            ] {
                ui.label(RichText::new(line).size(15.5).color(DIM));
            }
        });
        ui.add_space(10.0);
        let i = s.dinfo.clone();
        card_tagged(ui, "STATUS", "运行状态", |ui| {
            if i.hooked {
                ui.label(RichText::new("● 受击判定 Hook 已生效（攻击命中 Hitbox 即刻触发格挡）").size(18.5).strong().color(GOOD));
            } else {
                ui.label(RichText::new("○ 未开启（游戏代码处于原始状态）").size(18.5).color(MUTED));
            }
            if let Some(err) = &i.last_err {
                ui.label(RichText::new(format!("上次错误：{err}")).color(BAD));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("已触发自动格挡次数：{}", i.count)).size(19.0).strong().color(ORCHID));
                ui.add_space(16.0);
                if chamfer_btn(ui, "清零", false, Vec2::new(68.0, 28.0)).clicked() {
                    if let Some(g) = s.game.as_ref() { g.reset_deflect_count(); }
                    s.dinfo.count = 0;
                }
            });
        });
    }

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

    fn ui_summon(&mut self, ui: &mut egui::Ui) {
        let pending = self.sh.lock().unwrap().pending_spawn.as_ref().map(|p| p.1.clone());
        card_tagged(ui, "SUMMON", "召唤 BOSS 助战", |ui| {
            ui.horizontal(|ui| {
                for (i, g) in BOSS_GROUPS.iter().enumerate() {
                    let n = self.lists.bosses.iter().filter(|b| b.group == *g).count();
                    if chip(ui, self.boss_group == i, &format!("{g} ({n})"), None) { self.boss_group = i; }
                }
                ui.add_space(12.0);
                ui.add(egui::TextEdit::singleline(&mut self.boss_filter).hint_text("搜索名字 / 编号").desired_width(200.0));
            });
            ui.add_space(4.0);
            let f = self.boss_filter.trim().to_lowercase();
            let shown: Vec<usize> = (0..self.lists.bosses.len()).filter(|&i| {
                let b = &self.lists.bosses[i];
                if f.is_empty() { b.group == BOSS_GROUPS[self.boss_group] }
                else { b.name.to_lowercase().contains(&f) || b.npc.to_string().contains(&f) || format!("c{:04}", b.npc / 10000).contains(&f) }
            }).collect();
            let total_w = ui.available_width();
            ui.horizontal_top(|ui| {
                egui::Frame::new().fill(Color32::from_rgba_premultiplied(6, 3, 14, 160)).corner_radius(8).inner_margin(8).show(ui, |ui| { ui.vertical(|ui| {
                    ui.set_width(total_w * 0.58);
                    egui::ScrollArea::vertical().id_salt("bosses").max_height(300.0).auto_shrink([false, true]).show_rows(ui, 34.0, shown.len(), |ui, range| {
                        for k in range {
                            let i = shown[k];
                            let b = &self.lists.bosses[i];
                            ui.horizontal(|ui| {
                                if ui.selectable_label(self.boss_sel == Some(i), RichText::new(&b.name).size(20.0)).clicked() { self.boss_sel = Some(i); }
                                ui.label(RichText::new(format!("c{:04} · HP {}", b.npc / 10000, b.hp)).color(DIM).small());
                            });
                        }
                    });
                }); });
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    if let Some(b) = self.boss_sel.and_then(|i| self.lists.bosses.get(i)) {
                        ui.label(RichText::new(&b.name).size(24.0).strong().color(ORCHID));
                        ui.label(RichText::new(format!("{} · 模型 c{:04}", b.group, b.npc / 10000)).color(DIM));
                        ui.label(RichText::new(format!("NpcParam {} · 思考 {}", b.npc, b.think)).color(DIM));
                        ui.add_space(8.0);
                        let (npc, think, name) = (b.npc, b.think, b.name.clone());
                        let label = if pending.is_some() { "加载中…" } else { "召唤到身边" };
                        if chamfer_btn(ui, label, true, Vec2::new(200.0, 44.0)).clicked() && pending.is_none() {
                            self.summon(npc, think, name);
                        }
                    } else {
                        ui.label(RichText::new("← 先在左边选一个 BOSS").size(18.0).color(MUTED));
                    }
                    ui.add_space(14.0);
                    ui.label(RichText::new("按编号召唤").color(DIM));
                    ui.horizontal(|ui| {
                        ui.label("NpcParam");
                        ui.add_sized([150.0, 30.0], egui::DragValue::new(&mut self.custom_npc).range(0..=999_999_999).speed(0));
                    });
                    ui.horizontal(|ui| {
                        ui.label("思考 ID");
                        ui.add_sized([150.0, 30.0], egui::DragValue::new(&mut self.custom_think).range(0..=999_999_999).speed(0));
                        ui.label(RichText::new("0 = 同上").color(MUTED).small());
                    });
                    if chamfer_btn(ui, "按编号召唤", false, Vec2::new(140.0, 34.0)).clicked() && pending.is_none() && self.custom_npc >= 10000 {
                        let (npc, think) = (self.custom_npc, if self.custom_think > 0 { self.custom_think } else { self.custom_npc });
                        let name = self.lists.npc_name(npc);
                        self.summon(npc, think, name);
                    }
                });
            });
        });
        ui.add_space(10.0);
        let mut s = self.sh.lock().unwrap();
        card_tagged(ui, "ALLIES", "队友设置与列表", |ui| {
            toggle(ui, &mut s.ally_god, "队友无敌", "召唤 / 策反来的队友不会受到伤害", "推荐");
            toggle(ui, &mut s.ally_follow, "跟随我", "离得太远时自动把队友传送到身边", "推荐");
            if s.ally_follow {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("跟随距离").color(DIM));
                    ui.add(egui::Slider::new(&mut s.follow_dist, 8.0..=80.0).suffix(" 米"));
                });
            }
            ui.add_space(6.0);
            if s.allies.is_empty() {
                ui.label(RichText::new("还没有队友。召唤 BOSS 或在下面策反附近的敌人。").color(MUTED));
            }
            let mut dismiss: Option<usize> = None;
            let mut pull: Option<usize> = None;
            let allies = s.allies.clone();
            for (i, a) in allies.iter().enumerate() {
                let (hp, max) = s.game.as_ref().map_or((0, 0), |g| (g.chr_hp(a.chr).unwrap_or(0), g.chr_max_hp(a.chr).unwrap_or(0)));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} {}", if a.spawned { "✦" } else { "⇄" }, a.name)).size(19.0).color(GOOD));
                    ui.label(RichText::new(format!("c{:04} · HP {hp}/{max}", a.npc / 10000)).color(DIM));
                    if chamfer_btn(ui, "拉过来", false, Vec2::new(76.0, 28.0)).clicked() { pull = Some(i); }
                    if chamfer_btn(ui, if a.spawned { "解散（消失）" } else { "解散（恢复敌对）" }, false, Vec2::new(140.0, 28.0)).clicked() { dismiss = Some(i); }
                });
            }
            if !allies.is_empty() && chamfer_btn(ui, "全部解散", false, Vec2::new(110.0, 30.0)).clicked() {
                let all = std::mem::take(&mut s.allies);
                if let Some(g) = s.game.as_mut() { for a in &all { g.dismiss(a); } }
                s.log(format!("已解散全部 {} 个队友", all.len()));
            }
            if let Some(i) = pull { if let Some(g) = s.game.as_ref() { g.bring_to_player(allies[i].chr); } }
            if let Some(i) = dismiss {
                let a = s.allies.remove(i);
                if let Some(g) = s.game.as_mut() { g.dismiss(&a); }
                s.log(format!("已解散「{}」", a.name));
            }
        });
        ui.add_space(10.0);
        card_tagged(ui, "RECRUIT", "策反附近的敌人 / BOSS", |ui| {
            ui.label(RichText::new("把 80 米内的敌人改成我方阵营，它会帮你打其他敌人（按距离排序）。").size(15.5).color(DIM));
            let near = s.nearby.clone();
            if near.is_empty() {
                ui.label(RichText::new(if s.game.is_some() { "附近没有可策反的敌人" } else { "未连接游戏" }).color(MUTED));
            }
            let mut pick: Option<Near> = None;
            for n in &near {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.lists.npc_name(n.npc)).size(19.0).color(TEXT));
                    ui.label(RichText::new(format!("{:.0} 米 · HP {}/{}", n.dist, n.hp, n.max_hp)).color(DIM));
                    if chamfer_btn(ui, "策反", true, Vec2::new(70.0, 28.0)).clicked() { pick = Some(n.clone()); }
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

    fn ui_about(&mut self, ui: &mut egui::Ui) {
        card_tagged(ui, "CODEX", "使用说明", |ui| {
            for t in [
                "1. 先用 HajimiMod 启动游戏，进圆桌厅后打开本程序（或点右上角「重新连接」）。",
                "2. 物品列表包含 HajimiMod（NRCombo 2.8.1）新增的武器、护符、道具、遗物和遗物词条；不开 MOD 时这些无效。",
                "3. 热键：支持点击右侧按键徽章自定义任意键盘/组合键/鼠标侧键（Esc 取消，Delete 清除），默认 F1 锁血、F2 无敌、F4 自动格挡、F5 锁蓝、F6 锁绿、F7 无限大招/技艺、F8 倒地三秒复活、F9 无限道具、F10 免疫异常、Alt+6 飞行模式、Alt+7 向上飞行、Alt+8 向下飞行（数字键兼容主键盘与小键盘）。",
                "4. 新增快捷升级（1–15 级原生属性重算）、卢恩掉落倍率、死亡不掉卢恩（细枝破露滴原生露滴与图标）、局内一键通关与物品/装备收藏。",
                "5. 自定义热键与物品收藏始终自动保存在 Jimi_killer.json；开启「记住上次状态」后还会保存开关、倍率与弹刀参数。关闭本程序会自动还原倍率、无敌、无限道具、细枝破露滴、复活状态、飞行与受击 Hook。",
                "6. 召唤 BOSS：用游戏自带的调试生成器在身边生成所选 BOSS，并改成你的阵营帮你打怪；也可以把附近的敌人 / BOSS 直接策反。默认队友无敌、离太远自动传送到身边；解散时召唤的会消失，策反的会恢复敌对。",
                "仅限离线游玩，不要用于正版联机。",
            ] { ui.label(RichText::new(t).size(16.5).color(TEXT)); }
        });
        let s = self.sh.lock().unwrap();
        if let Some(g) = s.game.as_ref() {
            ui.add_space(10.0);
            card_tagged(ui, "SIGNATURES", "特征码地址", |ui| {
                ui.label(RichText::new(format!("模块基址 0x{:X}", g.p.base)).monospace().color(ORCHID));
                let b = g.b;
                for (n, v) in [("WorldChrMan", b.world_chr_man), ("GameDataMan", b.game_data_man), ("SoloParamRepository", b.solo_param), ("CSGaitem", b.cs_gaitem), ("MapItemMan", b.map_item_man), ("TlsDefaultCtx", b.tls_ctx), ("TlsMainObj", b.tls_main_obj), ("TlsIndex", b.tls_index), ("ItemInject", b.item_inject), ("Relic1", b.relic1), ("Relic2", b.relic2), ("Relic3", b.relic3), ("AddRunes", b.soul), ("AddMurk", b.murk), ("AddSigil", b.sigil), ("GuardCheck", b.guard_check), ("AddSpEffect", b.add_sp_effect), ("RemoveSpEffect", b.remove_sp_effect), ("EventFlag", b.event_flag), ("SetEventFlag", b.set_event_flag), ("GameFlowMan", b.game_flow_man), ("SetLevel", b.set_level), ("SyncLevel", b.sync_level), ("UpdateEquip", b.update_equip), ("SyncChrStats", b.sync_chr_stats), ("PhysicsWrite", b.phys_write)] {
                    ui.label(RichText::new(format!("{n:<20} {}", if v == 0 { "未找到".to_string() } else { format!("nightreign.exe+{:X}", v - g.p.base) })).monospace().color(DIM));
                }
            });
        }
    }
}

fn item_row(
    ui: &mut egui::Ui,
    w: &Weapon,
    selected: bool,
    favs: &mut BTreeSet<i64>,
    fav_ver: &mut u64,
    fav_log: &mut Option<String>,
) -> bool {
    let mut picked = false;
    ui.horizontal(|ui| {
        let starred = favs.contains(&w.id);
        let star = egui::Button::new(RichText::new(if starred { "★" } else { "☆" }).size(19.0).color(if starred { GOLD } else { DIM }))
            .frame(false);
        if ui.add(star).on_hover_text(if starred { "取消收藏" } else { "加入收藏" }).clicked() {
            if starred {
                favs.remove(&w.id);
                *fav_log = Some(format!("☆ 已取消收藏：{}", w.name));
            } else {
                favs.insert(w.id);
                *fav_log = Some(format!("★ 已收藏：{}", w.name));
            }
            *fav_ver = fav_ver.wrapping_add(1);
        }
        let txt = format!("{}{}", w.name, if w.is_mod { "  [MOD]" } else { "" });
        if ui.selectable_label(selected, txt).clicked() {
            picked = true;
        }
    });
    picked
}

/// category list (left) → series (collapsible) → variants (right)
#[allow(clippy::too_many_arguments)]
fn browser(
    ui: &mut egui::Ui,
    salt: &str,
    ws: &[Weapon],
    cats: &[(String, usize)],
    wb: &mut WeaponBrowser,
    favs: &mut BTreeSet<i64>,
    fav_ver: &mut u64,
    fav_log: &mut Option<String>,
    title: &str,
    unit: &str,
    hint: &str,
) -> Option<(i64, String)> {
    wb.refresh(ws, favs, *fav_ver);
    let fav_cnt = ws.iter().filter(|w| favs.contains(&w.id)).count();
    ui.horizontal_top(|ui| {
        let left_bg = ui.painter().add(Shape::Noop);
        let left_resp = egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(12).show(ui, |ui| { ui.vertical(|ui| {
            ui.set_width(220.0);
            ui.label(RichText::new(title).size(18.5).strong().color(ORCHID));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt((salt, "cats")).max_height(410.0).show(ui, |ui| {
                if ui.selectable_label(wb.cat.is_none(), format!("全部  ({})", ws.len())).clicked() { wb.cat = None; }
                for (c, n) in cats {
                    let on = wb.cat.as_deref() == Some(c.as_str());
                    if ui.selectable_label(on, format!("{c}  ({n})")).clicked() { wb.cat = Some(c.clone()); }
                }
            });
        }); });
        ui.painter().set(left_bg, Shape::convex_polygon(
            chamfer_tl_br(left_resp.response.rect, 11.0),
            glass(202),
            Stroke::new(1.0, line_color(56)),
        ));

        let right_bg = ui.painter().add(Shape::Noop);
        let right_resp = egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(12).show(ui, |ui| { ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut wb.filter).hint_text(hint).desired_width(250.0));
                ui.checkbox(&mut wb.mod_only, "只看 MOD 新增");
                let prev_fav = wb.fav_only;
                let fav_lbl = RichText::new(format!("★ 只看收藏 ({fav_cnt})")).color(if wb.fav_only || fav_cnt > 0 { GOLD } else { DIM });
                ui.checkbox(&mut wb.fav_only, fav_lbl);
                if wb.fav_only && !prev_fav {
                    wb.cat = None;
                }
                let n: usize = wb.families.iter().map(|f| f.2.len()).sum();
                ui.label(RichText::new(format!("{} 组 / {} {unit}", wb.families.len(), n)).size(15.0).color(MUTED));
            });
            egui::ScrollArea::vertical().id_salt((salt, "fams")).max_height(376.0).auto_shrink([false, true]).show(ui, |ui| {
                if wb.fav_only && wb.families.is_empty() {
                    ui.label(RichText::new("当前分类暂无收藏项，取消勾选后点击物品左侧 ☆ 即可收藏。").color(MUTED));
                }
                const MAX: usize = 300;
                for (fam, name, members) in wb.families.iter().take(MAX) {
                    let any_mod = members.iter().any(|&i| ws[i].is_mod);
                    let any_fav = members.iter().any(|&i| favs.contains(&ws[i].id));
                    if members.len() == 1 {
                        let i = members[0];
                        if item_row(ui, &ws[i], wb.sel == Some(i), favs, fav_ver, fav_log) {
                            wb.sel = Some(i);
                        }
                    } else {
                        let head = RichText::new(format!(
                            "{}{name}   ·  {} 种{}",
                            if any_fav { "★ " } else { "" },
                            members.len(),
                            if any_mod { "  [含 MOD]" } else { "" }
                        )).color(if any_fav { GOLD } else { TEXT });
                        egui::CollapsingHeader::new(head).id_salt((salt, *fam, ws[members[0]].cat.as_str())).show(ui, |ui| {
                            for &i in members {
                                if item_row(ui, &ws[i], wb.sel == Some(i), favs, fav_ver, fav_log) {
                                    wb.sel = Some(i);
                                }
                            }
                        });
                    }
                }
                if wb.families.len() > MAX {
                    ui.label(RichText::new(format!("……还有 {} 组，请在左边选分类或输入关键字", wb.families.len() - MAX)).color(MUTED));
                }
            });
        }); });
        ui.painter().set(right_bg, Shape::convex_polygon(
            chamfer_tl_br(right_resp.response.rect, 11.0),
            glass(202),
            Stroke::new(1.0, line_color(56)),
        ));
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
    let font = FontId::proportional(16.5);
    let col = color.unwrap_or(if on { Color32::WHITE } else { DIM });
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), col);
    let size = Vec2::new((galley.size().x + 22.0).max(66.0), 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    let fill = if on {
        Color32::from_rgba_premultiplied(76, 32, 126, 232)
    } else if hovered {
        Color32::from_rgba_premultiplied(36, 20, 62, 224)
    } else {
        glass(198)
    };
    let stroke = if on {
        Stroke::new(1.4, ORCHID)
    } else if hovered {
        Stroke::new(1.1, ACCENT)
    } else {
        Stroke::new(1.0, line_color(48))
    };
    p.add(Shape::convex_polygon(chamfer_tl_br(rect, 6.0), fill, stroke));
    p.galley(rect.center() - galley.size() * 0.5, galley, col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn relic_browser(ui: &mut egui::Ui, rs: &[Relic], rb: &mut RelicBrowser) -> Option<usize> {
    rb.refresh(rs);
    card_tagged(ui, "RELICS", "选择遗物", |ui| {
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
