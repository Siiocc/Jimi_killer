#![windows_subsystem = "windows"]
mod asm;
mod config;
mod game;
mod input;
mod mem;
mod sound;
mod theme;
mod ui;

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

use ui::RelicBrowser;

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

/// weapon browser: category → family → variant
struct WeaponBrowser {
    cat: Option<String>,
    filter: String,
    mod_only: bool,
    fav_only: bool,
    key: String,
    families: Vec<(i64, String, Vec<usize>)>,
    sel: Option<usize>,
    /// expanded series
    open: std::collections::HashSet<i64>,
}
impl WeaponBrowser {
    fn new() -> Self { Self { cat: None, filter: String::new(), mod_only: false, fav_only: false, key: "\u{0}".into(), families: vec![], sel: None, open: Default::default() } }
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
    /// multiplier values currently written to the game
    applied: [f32; 3],
    log_open: bool,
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
            atk_on: init.atk_on, def_on: init.def_on, rune_on: init.rune_on, applied: [0.0; 3], log_open: false,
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
            Ok("item") => { app.tab = Tab::Item; app.wb.cat = Some("刀".into()); app.wb.sel = app.lists.weapons.iter().position(|w| w.cat == "刀"); if let Some(i) = app.wb.sel { app.wb.open.insert(app.lists.weapons[i].family); } }
            Ok("tal") => { app.tab = Tab::Item; app.cat = ItemCat::Talisman; }
            Ok("goods") => { app.tab = Tab::Item; app.cat = ItemCat::Goods; app.gb.cat = Some("投掷物".into()); }
            Ok("relic") => { app.tab = Tab::Relic; app.rb.sel = Some(2); }
            Ok("about") => app.tab = Tab::About,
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
            for (k, on) in [self.atk_on, self.def_on, self.rune_on].into_iter().enumerate() {
                if on { self.set_mul(k, true); }
            }
        }
    }

    /// Turn multiplier `k` (0 attack, 1 defense, 2 runes) on with its current value, or off. Returns success.
    fn set_mul(&mut self, k: usize, on: bool) -> bool {
        let m = [self.atk_mul, self.def_mul, self.rune_mul][k];
        let name = ["攻击倍率 ×", "防御倍率 ÷", "卢恩倍率 ×"][k];
        let connected = self.sh.lock().unwrap().game.is_some();
        let ok = if !on && !connected { true } else {
            let r = self.with_game(|g| match (k, on) {
                (0, true) => g.atk_scale("pc", "AtkParam_Pc", m, true).map(drop),
                (1, true) => g.atk_scale("npc", "AtkParam_Npc", 1.0 / m, false).map(drop),
                (0, false) => g.atk_restore("pc"),
                (1, false) => g.atk_restore("npc"),
                (_, on) => g.set_rune_mul(on, if on { m } else { 1.0 }),
            });
            let ok = r.is_ok();
            self.report(r, |_| if on { format!("{name}{m} 已生效") } else { format!("{}已还原", &name[..12]) });
            ok
        };
        self.applied[k] = m;
        let state = on && ok;
        match k { 0 => self.atk_on = state, 1 => self.def_on = state, _ => self.rune_on = state }
        ok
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
        self.ui_shell(ui);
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

fn main() -> eframe::Result {
    let mut vp = egui::ViewportBuilder::default().with_inner_size([1280.0, 860.0]).with_min_inner_size([1060.0, 640.0]).with_title("Jimi_killer");
    if let Ok(img) = image::load_from_memory(include_bytes!("../data/icon64.png")) {
        let img = img.to_rgba8();
        let (w, h) = img.dimensions();
        vp = vp.with_icon(Arc::new(egui::IconData { rgba: img.into_raw(), width: w, height: h }));
    }
    if let Ok(pos) = std::env::var("JIMI_TEST_POS") { // dev only: render off-screen
        let v: Vec<f32> = pos.split(',').filter_map(|x| x.parse().ok()).collect();
        if v.len() == 2 { vp = vp.with_position([v[0], v[1]]); }
    }
    if let Some(v) = std::env::var("JIMI_TEST_SIZE").ok().and_then(|v| { let (w, h) = v.split_once('x')?; Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?]) }) {
        vp = vp.with_inner_size(v); // dev only
    }
    let opts = eframe::NativeOptions { viewport: vp, ..Default::default() };
    eframe::run_native("Jimi_killer", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
