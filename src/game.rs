//! Nightreign 1.03.3 (+HajimiMod) addresses and features. Offsets mirror the adapted Hexinton CT.
use crate::asm::Asm;
use crate::mem::{kernel_proc, Pattern, Process};
use std::collections::HashMap;

pub const EXE: &str = "nightreign.exe";
const MAIN_PLAYER: usize = 0x174E8;
const CHRSET_COUNT: usize = 0x16438;
const CHRSET_ARRAY: usize = 0x16440;
const DEFLECT_STATE_OFF: usize = 0x2000;
const DEFLECT_CODE_OFF: usize = 0x2010;
const RUNE_STATE_OFF: usize = 0x2400;
const RUNE_CODE_OFF: usize = 0x2410;
const FLY_STATE_OFF: usize = 0x2600;
const FLY_CODE_OFF: usize = 0x2610;
/// Canonical 14 bytes at CSChrDamageModule::CalcGuardAndDamage + 0x215 (RVA 0x43a095):
///   mov rax, [rbp-0x30]; test byte ptr [rax+0x58], 0x20; je +0x124
const ORIG_GUARD_CHECK_BYTES: [u8; 14] = [
    0x48, 0x8B, 0x45, 0xD0,
    0xF6, 0x40, 0x58, 0x20,
    0x0F, 0x84, 0x24, 0x01, 0x00, 0x00,
];
/// Canonical 16 bytes at PlayerGameData::AddRunes (RVA 0x2098c0)
const ORIG_ADD_RUNES_BYTES: [u8; 16] = [
    0x48, 0x89, 0x5C, 0x24, 0x08, 0x57, 0x48, 0x83,
    0xEC, 0x20, 0x8B, 0x79, 0x6C, 0x48, 0x8B, 0xD9,
];
/// Canonical 16 bytes at CSChrPhysicsModule position writeback (RVA 0x470933)
const ORIG_PHYS_WRITE_BYTES: [u8; 16] = [
    0xF3, 0x0F, 0x11, 0x73, 0x70,
    0xF3, 0x0F, 0x11, 0x7B, 0x74,
    0xF3, 0x44, 0x0F, 0x11, 0x43, 0x78,
];
/// CSDebugChrCreator (WorldChrMan-owned debug spawner). Layout verified against nightreign.exe 1.03.3:
/// STEP_Idle/STEP_Load/STEP_LoadWait stepper, WorldChrMan::CreateDebugChr(init = creator+0xB0),
/// creator+0x1B0 = last created ChrIns. Same layout as Elden Ring.
const DCC_STEP_REQ: usize = 0x44;
const DCC_POS: usize = 0xB0;
const DCC_NPC: usize = 0xF0;
const DCC_THINK: usize = 0xF4;
const DCC_EVENT: usize = 0xF8;
const DCC_TALK: usize = 0xFC;
const DCC_NAME: usize = 0x100;
const DCC_COUNT: usize = 0x19C;
const DCC_LAST: usize = 0x1B0;
/// NpcParam.teamType (Smithbox NR paramdef)
const NPCPARAM_TEAM: usize = 0x133;
/// Native Nightreign Twiggy Cracked Tear (细枝破露滴) SpEffect ID — prevents rune/level loss on death with genuine HUD icon.
pub const TWIGGY_TEAR_SPEFFECT: i32 = 511_019;

#[derive(Default, Clone, Copy)]
pub struct Bases {
    pub world_chr_man: usize,
    pub game_data_man: usize,
    pub solo_param: usize,
    pub cs_gaitem: usize,
    pub map_item_man: usize,
    pub tls_ctx: usize,
    pub tls_main_obj: usize,
    pub tls_index: usize,
    pub item_inject: usize,
    pub relic1: usize,
    pub relic2: usize,
    pub relic3: usize,
    pub soul: usize,
    pub murk: usize,
    pub sigil: usize,
    pub guard_check: usize,
    pub add_sp_effect: usize,
    pub remove_sp_effect: usize,
    pub event_flag: usize,
    pub set_event_flag: usize,
    pub game_flow_man: usize,
    pub set_level: usize,
    pub sync_level: usize,
    pub update_equip: usize,
    pub sync_chr_stats: usize,
    pub phys_write: usize,
}

pub struct Game {
    pub p: Process,
    pub b: Bases,
    pub missing: Vec<&'static str>,
    /// 0x4000 bytes RWX in the game:
    /// [0..0x800) item/soul/relic stubs, 0x800 SpEffect stub, 0x900 EventFlag/SetLevel stub,
    /// 0x1000 item buf, 0x1400 relic buf,
    /// 0x2000 auto-deflect, 0x2400 rune-mul hook, 0x2600 fly-mode hook
    pub scratch: usize,
    level_cap_cache: Option<(std::time::Instant, Option<i32>)>,
    tls_set: usize,
    atk_backup: HashMap<&'static str, Vec<AtkRow>>,
    deflect_hooked: bool,
    rune_hooked: bool,
    fly_hooked: bool,
    twiggy_active: bool,
    revive_added_102120: bool,
    revive_armed: bool,
    dcc_vtable: Option<usize>,
    dcc_slot: Option<usize>,
    team_off: Option<usize>,
}

/// A character recruited as an ally (spawned by us or converted from an enemy).
#[derive(Clone, Debug)]
pub struct Ally {
    pub chr: usize,
    pub npc: i32,
    pub name: String,
    pub old_team: u8,
    pub spawned: bool,
}

/// (name, pattern, add to match, Some((disp offset, instruction length)) for rip-relative globals)
pub const SIGS: &[(&str, &str, isize, Option<(usize, usize)>)] = &[
    ("WorldChrMan", "48 8B 05 ???????? 0F 28 F1 48 85 C0", 0, Some((3, 7))),
    ("GameDataMan", "48 8B 0D ???????? F3 48 0F 2C C0", 0, Some((3, 7))),
    ("SoloParamRepository", "48 8B ? ? ? ? ? 48 85 ? 75 ? 48 8D ? ? ? ? ? E8 ? ? ? ? 4C 8B ? 4C 8D ? ? ? ? ? BA ? ? ? ? 48 8D ? ? ? ? ? E8 ? ? ? ? 48 8B ? ? ? ? ? 45 33 ? 41 8D ? ? E8 ? ? ? ? 48 85 ? 0F 84 ? ? ? ? 48 8B ? ? ? ? ? 48 8B ? ? ? ? ? 48 8D ? ? ? ? ? 48 89 ? ? 48 89", 0, Some((3, 7))),
    ("CSGaitem", "48 8D 44 24 40 48 89 44 24 50 8B 02 89 44 24 40 48 8B 0D ?? ?? ?? ?? 48 85 C9", 0x10, Some((3, 7))),
    ("MapItemMan", "48 8b c8 e8 ?? ?? ?? ?? 0f 28 00 66 0f 7f 44 24 50", 0x11, Some((3, 7))),
    ("TlsDefaultCtx", "8B 13 48 85 C0 48 0F 44 05 ?? ?? ?? ?? 48 8B 48 58", 5, Some((4, 8))),
    ("TlsMainObj", "48 8b d8 48 8d 0d ?? ?? ?? ?? 48 89 4c 24 48 4c 8d 48 08 33 c0 48 85 db 4c 0f 44 c8", 3, Some((3, 7))),
    ("TlsIndex", "8D 41 0F 03 C2 83 E0 F0 41 89 00 8B 0D", 0xB, Some((2, 6))),
    ("ItemInject", "40 55 53 56 57 41 54 41 55 41 56 41 57 48 8d 6c 24 f9 48 81 ec e8 00 00 00 48 8b 05 ?? ?? ?? ?? 48 33 c4 48 89 45 ef 4c 89 4c 24 60", 0, None),
    ("Relic1", "45 0F B6 E1 4D 8B F0 48 8B DA 48 8B F1 33 FF", -0x1E, None),
    ("Relic2", "45 0F B6 F1 45 8B F8 4C 8B E2 48 8B D9 33 F6", -0x24, None),
    ("Relic3", "48 89 5C 24 18 48 89 74 24 20 55 57 41 56 48 8D AC 24 ?? ?? ?? ?? 48 81 EC ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? 48 33 C4 48 89 85 ?? ?? ?? ?? 8B F2 48 8B F9 48 89 4C 24 ?? 33 DB", 0, None),
    ("AddRunes", "44 8d 04 17 33 d2 45 85 c0 79 05 44 8b c2 eb 0c b8 ff c9 9a 3b", -0x10, None),
    ("AddMurk", "3b c1 0f 4f c1 45 33 c9 85 c0 41 8b d1 0f 49 d0 41 89 92 d0 00 00 00", -0x13, None),
    ("AddSigil", "3b c1 0f 4f c1 45 33 c9 85 c0 41 8b d1 0f 49 d0 41 89 52 5c", -0x10, None),
    ("GuardCheck", "F6 80 5C 02 00 00 01 0F 85 17 01 00 00 41 F6 86 60 01 00 00 01 0F 85 09 01 00 00", -0x0E, None),
    ("AddSpEffect", "8B B9 E0 02 00 00 EB 05 BF FF FF FF FF 49 8B CE E8 ? ? ? ? 48 8B C8 45 33 C0 8B D7 E8 ? ? ? ? 49 8B CE", 0x1D, Some((1, 5))),
    ("RemoveSpEffect", "48 83 EC 28 8B C2 48 8B 51 08 48 85 D2 74 0F 90 39 42 08 74 10 48 8B 52 38 48 85 D2 75 F2 32 C0", 0, None),
    ("EventFlag", "48 8B 1D ? ? ? ? 49 8B F0 48 8B F9", 0, Some((3, 7))),
    ("SetEventFlag", "48 89 5C 24 08 44 8B 49 1C 44", 0, None),
    ("GameFlowMan", "48 8B 05 ? ? ? ? C6 80 F1 0A 00 00 01 C3", 0, Some((3, 7))),
    ("SetLevel", "44 3B F3 74 2E 8B D3 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ?", 0x0A, Some((1, 5))),
    ("SyncLevel", "44 3B F3 74 2E 8B D3 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ?", 0x12, Some((1, 5))),
    ("UpdateEquip", "44 3B F3 74 2E 8B D3 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ?", 0x1A, Some((1, 5))),
    ("SyncChrStats", "44 3B F3 74 2E 8B D3 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ? 48 8B CE E8 ? ? ? ?", 0x22, Some((1, 5))),
    ("PhysicsWrite", "F3 0F 11 73 70 F3 0F 11 7B 74 F3 44 0F 11 43 78", 0, None),
];

pub fn resolve(scan: impl Fn(&str) -> Option<usize>, read_i32: impl Fn(usize) -> Option<i32>) -> (Bases, Vec<&'static str>) {
    let mut b = Bases::default();
    let mut missing = vec![];
    for (name, pat, add, rip) in SIGS {
        let v = scan(pat).map(|a| (a as isize + add) as usize).and_then(|a| match rip {
            None => Some(a),
            Some((d, len)) => read_i32(a + d).map(|disp| (a as i64 + *len as i64 + disp as i64) as usize),
        });
        let Some(v) = v else { missing.push(*name); continue };
        let slot = match *name {
            "WorldChrMan" => &mut b.world_chr_man, "GameDataMan" => &mut b.game_data_man,
            "SoloParamRepository" => &mut b.solo_param, "CSGaitem" => &mut b.cs_gaitem,
            "MapItemMan" => &mut b.map_item_man, "TlsDefaultCtx" => &mut b.tls_ctx, "TlsMainObj" => &mut b.tls_main_obj, "TlsIndex" => &mut b.tls_index,
            "ItemInject" => &mut b.item_inject, "Relic1" => &mut b.relic1, "Relic2" => &mut b.relic2,
            "Relic3" => &mut b.relic3, "AddRunes" => &mut b.soul, "AddMurk" => &mut b.murk,
            "AddSigil" => &mut b.sigil, "GuardCheck" => &mut b.guard_check,
            "AddSpEffect" => &mut b.add_sp_effect, "RemoveSpEffect" => &mut b.remove_sp_effect,
            "EventFlag" => &mut b.event_flag, "SetEventFlag" => &mut b.set_event_flag,
            "GameFlowMan" => &mut b.game_flow_man, "SetLevel" => &mut b.set_level,
            "SyncLevel" => &mut b.sync_level, "UpdateEquip" => &mut b.update_equip,
            "SyncChrStats" => &mut b.sync_chr_stats, _ => &mut b.phys_write,
        };
        *slot = v;
    }
    (b, missing)
}

/// Original bytes of one AtkParam row: (row address, +0x3E..+0x5A, +0x186..+0x18A)
type AtkRow = (usize, [u8; 0x1C], [u8; 4]);
/// Bytes of an AtkParam row we need (row stride is 0x1D0).
const ATK_ROW_LEN: usize = 0x18A;

/// Read all rows as ONE block. Never write AtkParam row by row: WriteProcessMemory queries the whole
/// memory region on every call, so the cost per call grows with the region (~0.5 ms at 256 MB, ~9 ms at 1 GB)
/// and 16k+ rows freeze the trainer for minutes. One bulk write takes milliseconds.
fn read_rows_image(p: &Process, rows: &[usize]) -> Result<(usize, Vec<u8>), String> {
    let (Some(&lo), Some(&hi)) = (rows.iter().min(), rows.iter().max()) else { return Err("参数表是空的（进入游戏后再试）".into()) };
    let len = hi - lo + ATK_ROW_LEN;
    if len > 64 << 20 { return Err("参数表布局异常，已取消修改".into()); }
    let img = p.read_bytes(lo, len).ok_or("读取参数表失败")?;
    Ok((lo, img))
}

fn scale_rows(start: usize, img: &mut [u8], rows: &[usize], factor: f32, corrections: bool) -> Vec<AtkRow> {
    // rows may share data: scale each address once
    let mut rows = rows.to_vec();
    rows.sort_unstable();
    rows.dedup();
    rows.into_iter().map(|addr| {
        let r = &mut img[addr - start..addr - start + ATK_ROW_LEN];
        let old = (addr, r[0x3E..0x5A].try_into().unwrap(), r[0x186..0x18A].try_into().unwrap());
        let mut set = |o: usize| {
            let v = u16::from_le_bytes([r[o], r[o + 1]]);
            if v > 0 {
                let n = (v as f32 * factor).round().clamp(1.0, 65535.0) as u16;
                r[o..o + 2].copy_from_slice(&n.to_le_bytes());
            }
        };
        if corrections { for o in [0x3E, 0x40, 0x42, 0x44, 0x186] { set(o); } }
        for o in [0x50, 0x52, 0x54, 0x56, 0x188] { set(o); }
        old
    }).collect()
}

fn unscale_rows(start: usize, img: &mut [u8], bk: &[AtkRow]) {
    for (addr, a, d) in bk {
        let o = addr - start;
        img[o + 0x3E..o + 0x5A].copy_from_slice(a);
        img[o + 0x186..o + 0x18A].copy_from_slice(d);
    }
}

/// Level cap = highest HeroStatusParam breakpoint (vanilla 15, HajimiMod 30). None if the data looks wrong.
fn hero_level_cap(levels: &[u16]) -> Option<i32> {
    let max = *levels.iter().max()?;
    let sane = levels.contains(&1) && levels.contains(&15) && !levels.contains(&0) && max <= 99;
    sane.then_some(max as i32)
}

impl Game {
    pub fn attach() -> Result<Game, String> {
        let p = Process::open(EXE)?;
        let secs = p.exec_sections();
        if secs.is_empty() { return Err("读取游戏代码段失败".into()); }
        let scan = |pat: &str| -> Option<usize> {
            let pt = Pattern::new(pat);
            secs.iter().find_map(|(base, buf)| pt.find(buf).map(|o| base + o))
        };
        let (b, missing) = resolve(|pat| scan(pat), |a| p.r::<i32>(a));
        let scratch = p.alloc(0x4000).ok_or("在游戏里分配内存失败")?;
        Ok(Game {
            p, b, missing, scratch,
            level_cap_cache: None,
            tls_set: kernel_proc("kernel32.dll", "TlsSetValue"),
            atk_backup: HashMap::new(),
            deflect_hooked: false,
            rune_hooked: false,
            fly_hooked: false,
            twiggy_active: false,
            revive_added_102120: false,
            revive_armed: false,
            dcc_vtable: None,
            dcc_slot: None,
            team_off: None,
        })
    }

    pub fn has(&self, names: &[&str]) -> bool { names.iter().all(|n| !self.missing.contains(n)) }

    // ---------- player ----------
    pub fn player(&self) -> Option<usize> { self.p.ptr(self.b.world_chr_man).and_then(|w| self.p.ptr(w + MAIN_PLAYER)) }
    fn module(&self, chr: usize, idx_off: usize) -> Option<usize> { self.p.ptr(chr + 0x1B8).and_then(|m| self.p.ptr(m + idx_off)) }
    pub fn data_mod(&self) -> Option<usize> { self.module(self.player()?, 0) }
    pub fn hp(&self) -> Option<(i32, i32)> {
        let d = self.data_mod()?;
        Some((self.p.r(d + 0x140)?, self.p.r(d + 0x144)?))
    }
    pub fn set_hp(&self, v: i32) { if let Some(d) = self.data_mod() { self.p.w(d + 0x140, v); } }
    /// FP (+150/154) and stamina (+15C/160): keep current = max
    pub fn fill_fp(&self) { self.fill_pair(0x150, 0x154); }
    pub fn fill_stamina(&self) { self.fill_pair(0x15C, 0x160); }
    fn fill_pair(&self, cur: usize, max: usize) {
        if let Some(d) = self.data_mod() {
            if let (Some(c), Some(m)) = (self.p.r::<i32>(d + cur), self.p.r::<i32>(d + max)) {
                if m > 0 && c != m { self.p.w(d + cur, m); }
            }
        }
    }
    pub fn fp_st(&self) -> Option<(i32, i32, i32, i32)> {
        let d = self.data_mod()?;
        Some((self.p.r(d + 0x150)?, self.p.r(d + 0x154)?, self.p.r(d + 0x15C)?, self.p.r(d + 0x160)?))
    }
    pub fn fill_hp(&self) { if let Some((_, m)) = self.hp() { if m > 0 { self.set_hp(m); } } }
    pub fn set_flag_bit(&self, off: usize, bit: u8, on: bool) {
        if let Some(d) = self.data_mod() {
            if let Some(v) = self.p.r::<u8>(d + off) {
                let nv = if on { v | (1 << bit) } else { v & !(1 << bit) };
                if nv != v { self.p.w(d + off, nv); }
            }
        }
    }
    /// God mode = no hitbox (Hexinton CT "No Hitbox" + "Disable Hitbox Flag"): attacks pass through
    /// the player (no hit, no stagger, no status buildup). NoDamage / NoDead flags stay on as a
    /// backstop for non-hitbox damage (fall, night-tide fire walls).
    pub fn no_damage(&self, on: bool) {
        self.set_flag_bit(0x189, 3, on); // NoDamage
        self.set_flag_bit(0x189, 2, on); // NoDead
        let Some(pl) = self.player() else { return };
        if let Some(v) = self.p.r::<u8>(pl + 0x550) {
            let nv = if on { v | 0x08 } else { v & !0x08 }; // Disable Hitbox flag
            if nv != v { self.p.w(pl + 0x550, nv); }
        }
        if let Some(ctrl) = self.p.ptr(pl + 0x60) {
            if self.p.r::<u8>(ctrl + 0xF8) != Some(on as u8) { self.p.w(ctrl + 0xF8, on as u8); }
        }
    }

    /// Native engine NoGoodsConsumption flag on PlayerIns + 0x551 bit 7 (0x80).
    /// Covers consumables, throwables, buffs, flasks, and Wending Grace without mutating param tables.
    pub fn no_goods_consume(&self, on: bool) {
        if let Some(pl) = self.player() {
            if let Some(v) = self.p.r::<u8>(pl + 0x551) {
                let nv = if on { v | 0x80 } else { v & !0x80 };
                if nv != v { self.p.w(pl + 0x551, nv); }
            }
        }
    }

    /// Infinite Ultimate Art & Character Skill (CSChrSkillModule at [modules + 0x148]):
    /// keeps Ult gauge (+0x14 = +0x18), Skill cooldown (+0x28 = +0x2C), and Skill charges (+0x20 = +0x22) full.
    pub fn inf_skill_tick(&self) {
        let Some(pl) = self.player() else { return };
        let Some(sm) = self.module(pl, 0x148) else { return };
        if let (Some(uc), Some(um)) = (self.p.r::<f32>(sm + 0x14), self.p.r::<f32>(sm + 0x18)) {
            if um > 0.0 && uc < um { self.p.w(sm + 0x14, um); }
        }
        if let (Some(sc), Some(smx)) = (self.p.r::<f32>(sm + 0x28), self.p.r::<f32>(sm + 0x2C)) {
            if smx > 0.0 && sc < smx { self.p.w(sm + 0x28, smx); }
        }
        if let (Some(cc), Some(cm)) = (self.p.r::<u8>(sm + 0x20), self.p.r::<u8>(sm + 0x22)) {
            if cm > 0 && cc < cm { self.p.w(sm + 0x20, cm); }
        }
    }

    // ---------- SpEffect helpers & 3-second auto-revive ----------
    fn tls_ctx_val(&self) -> usize {
        self.p.ptr(self.b.tls_ctx)
            .or_else(|| (self.b.tls_main_obj != 0).then_some(self.b.tls_main_obj + 0x98))
            .unwrap_or(0)
    }

    /// Walk active SpecialEffect list ([player + 0x190] -> +0x08 head, next +0x38, id +0x08, flags +0x68).
    pub fn has_sp_effect(&self, id: i32) -> bool {
        let Some(pl) = self.player() else { return false };
        let Some(se) = self.p.ptr(pl + 0x190) else { return false };
        let mut node = self.p.ptr(se + 8).unwrap_or(0);
        for _ in 0..256 {
            if node < 0x10000 { break; }
            let flags: u32 = self.p.r(node + 0x68).unwrap_or(0x8000_0000);
            if (flags & 0x800C_0003) == 0 && self.p.r::<i32>(node + 8) == Some(id) {
                return true;
            }
            node = self.p.ptr(node + 0x38).unwrap_or(0);
        }
        false
    }

    pub fn add_sp_effect(&self, id: i32) -> bool {
        if self.b.add_sp_effect == 0 || self.b.tls_index == 0 { return false; }
        let Some(pl) = self.player() else { return false };
        let stub = self.scratch + 0x800;
        let code = Asm::call_tls_rcx_edx(self.tls_set, self.b.tls_index, self.tls_ctx_val(), pl, id as u32, self.b.add_sp_effect);
        if !self.p.write_bytes(stub, &code) { return false; }
        self.p.flush_icache(stub, code.len());
        self.p.run(stub, 0, 3000)
    }

    pub fn remove_sp_effect(&self, id: i32) -> bool {
        if self.b.remove_sp_effect == 0 || self.b.tls_index == 0 { return false; }
        let Some(pl) = self.player() else { return false };
        let Some(se) = self.p.ptr(pl + 0x190) else { return false };
        let stub = self.scratch + 0x800;
        let code = Asm::call_tls_rcx_edx(self.tls_set, self.b.tls_index, self.tls_ctx_val(), se, id as u32, self.b.remove_sp_effect);
        if !self.p.write_bytes(stub, &code) { return false; }
        self.p.flush_icache(stub, code.len());
        self.p.run(stub, 0, 3000)
    }

    /// Keep SpEffect 8970061 armed while alive so solo play enters NearDeath (倒地) instead of instant death;
    /// once downed, hold NearDeath for 3s (with temporary 102120 if needed), then trigger W_NearDeathRevival.
    pub fn arm_auto_revive(&mut self) {
        if self.revive_added_102120 {
            self.remove_sp_effect(102_120);
            self.revive_added_102120 = false;
        }
        if !self.has_sp_effect(8_970_061) {
            if self.add_sp_effect(8_970_061) {
                self.revive_armed = true;
            }
        } else {
            self.revive_armed = true;
        }
    }

    pub fn on_downed_start(&mut self) {
        if !self.has_sp_effect(102_120) {
            if self.add_sp_effect(102_120) {
                self.revive_added_102120 = true;
            }
        }
        if self.has_sp_effect(8_970_061) { self.remove_sp_effect(8_970_061); }
        if self.has_sp_effect(8_970_066) { self.remove_sp_effect(8_970_066); }
    }

    pub fn trigger_revive(&mut self) {
        // 6999505: Solo Auto-Revive (golden burst VFX + 5s post-revive regen/aura 6999506)
        // 705020:  Immortal March revive trigger (persistent until W_NearDeathRevival runs; auto-cleared on next down by 705021)
        self.add_sp_effect(6_999_505);
        self.add_sp_effect(705_020);
        self.fill_hp();
    }

    pub fn disarm_auto_revive(&mut self) {
        if self.revive_armed || self.has_sp_effect(8_970_061) {
            self.remove_sp_effect(8_970_061);
            self.remove_sp_effect(8_970_066);
            self.revive_armed = false;
        }
        if self.revive_added_102120 {
            self.remove_sp_effect(102_120);
            self.revive_added_102120 = false;
        }
    }

    /// Maintain genuine Twiggy Cracked Tear (细枝破露滴, SpEffect 511019) buff with its native HUD icon.
    pub fn maintain_twiggy_tear(&mut self, on: bool) {
        if on {
            if !self.has_sp_effect(TWIGGY_TEAR_SPEFFECT) {
                if self.add_sp_effect(TWIGGY_TEAR_SPEFFECT) {
                    self.twiggy_active = true;
                }
            } else {
                self.twiggy_active = true;
            }
        } else if self.twiggy_active || self.has_sp_effect(TWIGGY_TEAR_SPEFFECT) {
            self.remove_sp_effect(TWIGGY_TEAR_SPEFFECT);
            self.twiggy_active = false;
        }
    }

    // ---------- level & currency ----------
    fn pgd(&self) -> Option<usize> { self.p.ptr(self.b.game_data_man).and_then(|g| self.p.ptr(g + 8)) }
    pub fn level(&self) -> Option<i32> { self.p.r(self.pgd()? + 0x68) }
    /// None while the params are not loaded yet (retried every 2 s).
    pub fn level_cap(&mut self) -> Option<i32> {
        if let Some((at, cap)) = self.level_cap_cache {
            if cap.is_some() || at.elapsed().as_secs() < 2 { return cap; }
        }
        let cap = self.param_table("HeroStatusParam").and_then(|table| {
            let levels = self.param_rows(table).into_iter()
                .map(|(_, row)| self.p.r::<u16>(row.checked_add(4)?))
                .collect::<Option<Vec<_>>>()?;
            hero_level_cap(&levels)
        });
        self.level_cap_cache = Some((std::time::Instant::now(), cap));
        cap
    }

    pub fn set_level(&mut self, target: i32) -> Result<i32, String> {
        if !self.has(&["SetLevel", "SyncLevel", "UpdateEquip", "SyncChrStats", "TlsIndex", "TlsDefaultCtx"]) {
            return Err("修改等级所需特征码缺失".into());
        }
        let pgd = self.pgd().ok_or("还没进入游戏（读不到角色数据）")?;
        if self.player().is_none() { return Err("还没进入地图".into()); }
        let lv = target.clamp(1, self.level_cap().unwrap_or(15));
        let stub = self.scratch + 0x900;
        let code = Asm::set_level(
            self.tls_set,
            self.b.tls_index,
            self.tls_ctx_val(),
            pgd,
            lv as u32,
            self.b.set_level,
            self.b.sync_level,
            self.b.update_equip,
            self.b.sync_chr_stats,
        );
        if !self.p.write_bytes(stub, &code) { return Err("写入升级调用代码失败".into()); }
        self.p.flush_icache(stub, code.len());
        if !self.p.run(stub, 0, 3000) { return Err("远程调用修改等级失败".into()); }
        // Clear level-down penalty flag & top up newly scaled HP/FP/Stamina
        if let Some(flags) = self.p.r::<u8>(pgd + 0xDB) {
            if flags & 1 != 0 { self.p.w(pgd + 0xDB, flags & !1); }
        }
        self.fill_hp();
        self.fill_fp();
        self.fill_stamina();
        Ok(lv)
    }

    pub fn runes(&self) -> Option<i32> { self.p.r(self.pgd()? + 0x6C) }
    pub fn set_runes(&self, v: i32) -> bool { self.pgd().map_or(false, |g| self.p.w(g + 0x6C, v)) }
    pub fn add_currency(&self, which: usize, amount: i32) -> Result<(), String> {
        let f = [self.b.soul, self.b.murk, self.b.sigil][which];
        if f == 0 { return Err("该功能的特征码没找到".into()); }
        let pgd = self.pgd().ok_or("还没进入游戏（读不到角色数据）")?;
        // Bypass rune drop multiplier during trainer's own manual rune grant
        if which == 0 && self.rune_hooked {
            self.p.w(self.scratch + RUNE_STATE_OFF + 1, 1u8);
        }
        let code = Asm::add_soul(pgd, amount, f);
        self.p.write_bytes(self.scratch, &code);
        self.p.flush_icache(self.scratch, code.len());
        let ok = self.p.run(self.scratch, 0, 3000);
        if which == 0 && self.rune_hooked {
            self.p.w(self.scratch + RUNE_STATE_OFF + 1, 0u8);
        }
        if ok { Ok(()) } else { Err("远程调用失败".into()) }
    }

    // ---------- rune drop multiplier hook (AddRunes 0x2098c0) ----------
    pub fn set_rune_mul(&mut self, on: bool, mul: f32) -> Result<(), String> {
        let state = self.scratch + RUNE_STATE_OFF;
        if on {
            if !self.has(&["AddRunes"]) {
                return Err("卢恩掉落倍率所需特征码缺失（AddRunes）".into());
            }
            let mul = mul.clamp(0.1, 100.0);
            if !self.rune_hooked {
                let code_addr = self.scratch + RUNE_CODE_OFF;
                let mut init = [0u8; 8];
                init[0] = 1;
                init[4..8].copy_from_slice(&mul.to_le_bytes());
                if !self.p.write_bytes(state, &init) { return Err("写入卢恩倍率状态失败".into()); }
                let tr = Asm::rune_mul_trampoline(state, self.b.soul);
                if !self.p.write_bytes(code_addr, &tr) { return Err("写入卢恩倍率跳板失败".into()); }
                self.p.flush_icache(code_addr, tr.len());
                let mut patch = [0x90u8; 16];
                patch[..14].copy_from_slice(&Asm::jmp_abs_14(code_addr));
                if !self.p.patch_code(self.b.soul, &patch) { return Err("注入卢恩倍率 Hook 失败".into()); }
                self.rune_hooked = true;
            } else {
                self.p.w(state + 4, mul);
                self.p.w(state, 1u8);
            }
        } else {
            let _ = self.p.w(state, 0u8);
            if self.rune_hooked && self.b.soul != 0 {
                if self.p.patch_code(self.b.soul, &ORIG_ADD_RUNES_BYTES) {
                    self.rune_hooked = false;
                } else {
                    return Err("还原卢恩倍率 Hook 失败".into());
                }
            }
        }
        Ok(())
    }

    // ---------- fly mode hook (PhysicsWrite 0x470933 + NoGravity + zero inAirTimer) ----------
    pub fn set_no_gravity(&self, on: bool) {
        let Some(pl) = self.player() else { return };
        if let Some(v) = self.p.r::<u8>(pl + 0x1F2) {
            let nv = if on { v | 0x20 } else { v & !0x20 };
            if nv != v { self.p.w(pl + 0x1F2, nv); }
        }
        if let Some(ph) = self.module(pl, 0x68) {
            self.p.w(ph + 0x1E6, on as u8);
        }
    }

    pub fn zero_in_air_timer(&self) {
        let Some(pl) = self.player() else { return };
        if let Some(fm) = self.module(pl, 0x70) {
            self.p.w(fm + 0x18, 0.0f32);
        }
    }

    pub fn set_fly_mode(&mut self, on: bool, target_y: f32) -> Result<(), String> {
        let state = self.scratch + FLY_STATE_OFF;
        if on {
            if !self.has(&["PhysicsWrite", "WorldChrMan"]) {
                return Err("飞行模式所需特征码缺失（PhysicsWrite / WorldChrMan）".into());
            }
            if !self.fly_hooked {
                let code_addr = self.scratch + FLY_CODE_OFF;
                let mut init = [0u8; 8];
                init[0] = 1;
                init[4..8].copy_from_slice(&target_y.to_le_bytes());
                if !self.p.write_bytes(state, &init) { return Err("写入飞行状态失败".into()); }
                let tr = Asm::fly_trampoline(state, self.b.world_chr_man, MAIN_PLAYER as u32, self.b.phys_write);
                if !self.p.write_bytes(code_addr, &tr) { return Err("写入飞行跳板失败".into()); }
                self.p.flush_icache(code_addr, tr.len());
                let mut patch = [0x90u8; 16];
                patch[..14].copy_from_slice(&Asm::jmp_abs_14(code_addr));
                if !self.p.patch_code(self.b.phys_write, &patch) { return Err("注入飞行模式 Hook 失败".into()); }
                self.fly_hooked = true;
            } else {
                self.p.w(state + 4, target_y);
                self.p.w(state, 1u8);
            }
            self.set_no_gravity(true);
            self.zero_in_air_timer();
        } else {
            let _ = self.p.w(state, 0u8);
            self.set_no_gravity(false);
            self.zero_in_air_timer();
            if self.fly_hooked && self.b.phys_write != 0 {
                if self.p.patch_code(self.b.phys_write, &ORIG_PHYS_WRITE_BYTES) {
                    self.fly_hooked = false;
                } else {
                    return Err("还原飞行模式 Hook 失败".into());
                }
            }
        }
        Ok(())
    }

    pub fn update_fly_y(&self, target_y: f32) {
        if self.fly_hooked {
            self.p.w(self.scratch + FLY_STATE_OFF + 4, target_y);
        }
    }

    // ---------- expedition clear (EventFlag + MoveMapStep RequestGameClear) ----------
    /// GameDataMan + 0xD8: 1 = Roundtable Hold, 2 = Expedition, 3 = Tutorial, 4 = Title.
    pub fn game_mode(&self) -> Option<u8> {
        let gdm = self.p.ptr(self.b.game_data_man)?;
        self.p.r::<u8>(gdm + 0xD8)
    }

    pub fn set_event_flag(&self, flag_id: u32, on: bool) -> Result<(), String> {
        if !self.has(&["EventFlag", "SetEventFlag"]) {
            return Err("EventFlag / SetEventFlag 特征码缺失".into());
        }
        let ef = self.p.ptr(self.b.event_flag).ok_or("EventFlag 尚未初始化")?;
        let stub = self.scratch + 0x900;
        let code = Asm::call_rcx_edx_r8(ef, flag_id, on as u32, self.b.set_event_flag);
        if !self.p.write_bytes(stub, &code) {
            return Err("写入 EventFlag 调用代码失败".into());
        }
        self.p.flush_icache(stub, code.len());
        if self.p.run(stub, 0, 3000) { Ok(()) } else { Err(format!("设置事件标志 {flag_id} 失败")) }
    }

    /// Trigger immediate expedition victory inside an active match (Day 1 / Day 2 / Day 3).
    /// Sets Nightlord-defeated flag 7512 so common.emevd / phase queries register Day 3 Victory,
    /// then sets ClearEventFlag 7000 and GameFlowMan+0xAF1 (RequestGameClear) so MoveMapStep
    /// runs GameClearOrOver(isClear=true) -> OnGameClear() -> ResultDialog -> Roundtable Hold.
    pub fn instant_clear(&self) -> Result<String, String> {
        if !self.has(&["GameDataMan", "EventFlag", "SetEventFlag", "GameFlowMan"]) {
            return Err("一键通关所需特征码缺失".into());
        }
        if self.player().is_none() {
            return Err("还没进入地图（读不到角色指针）".into());
        }
        match self.game_mode() {
            Some(2) => {}
            Some(1) => return Err("当前在圆桌厅堂，请进入出击局内后再点「局内一键通关」".into()),
            Some(m) => return Err(format!("当前不在出击局内（GameMode={m}），仅限出击局内使用")),
            None => return Err("读不到当前游戏模式".into()),
        }
        let gf = self.p.ptr(self.b.game_flow_man).ok_or("读不到局内流程管理器")?;
        self.fill_hp();
        // 1. Mark Nightlord Defeated (7512) so unlock/remembrance scripts & victory phase register.
        self.set_event_flag(7512, true)?;
        std::thread::sleep(std::time::Duration::from_millis(60));
        // 2. Signal ClearEventFlag (7000) and GameFlowMan::RequestGameClear (+0xAF1 = 1).
        let _ = self.set_event_flag(7000, true);
        self.p.w(gf + 0xAF2, 0u8);
        if !self.p.w(gf + 0xAF1, 1u8) {
            return Err("写入通关请求标志失败".into());
        }
        Ok("已触发局内通关，正在进入胜利结算界面…".into())
    }

    // ---------- status immunity ----------
    /// Keep current resist (+0x10..+0x28) equal to max resist (+0x2C..+0x44) without ever
    /// modifying max resist — avoids triggering Elden Ring / Nightreign's "rainbow bar" HUD popup.
    pub fn immune_tick(&self) {
        let Some(pl) = self.player() else { return };
        let Some(m) = self.module(pl, 0x20) else { return };
        let Some(raw) = self.p.read_bytes(m + 0x10, 56) else { return };
        for i in 0..7 {
            let cur = i32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap());
            let max = i32::from_le_bytes(raw[28 + i * 4..32 + i * 4].try_into().unwrap());
            if max > 0 && cur != max {
                self.p.w(m + 0x10 + i * 4, max);
            }
        }
    }

    // ---------- params ----------
    pub fn param_table(&self, name: &str) -> Option<usize> {
        let base = self.p.ptr(self.b.solo_param)?;
        for i in 0..300usize {
            let Some(hdr) = self.p.ptr(base + i * 72 + 0x88) else { continue };
            let Some(np) = self.p.ptr(hdr + 24) else { continue };
            if self.p.read_wstr(np, 64).as_deref() == Some(name) {
                return self.p.ptr(hdr + 0x80).and_then(|x| self.p.ptr(x + 0x80));
            }
        }
        None
    }
    pub fn param_rows(&self, table: usize) -> Vec<(i32, usize)> {
        let n: u16 = self.p.r(table + 10).unwrap_or(0);
        let raw = self.p.read_bytes(table + 64, n as usize * 24).unwrap_or_default();
        raw.chunks(24).map(|c| {
            let id = i32::from_le_bytes(c[0..4].try_into().unwrap());
            let off = i64::from_le_bytes(c[8..16].try_into().unwrap());
            (id, (table as i64 + off) as usize)
        }).collect()
    }
    pub fn param_row(&self, name: &str, id: i32) -> Option<usize> {
        let t = self.param_table(name)?;
        self.param_rows(t).into_iter().find(|r| r.0 == id).map(|r| r.1)
    }

    /// pc: multiply player attacks (corrections + flat); npc: scale enemy flat attack
    pub fn atk_scale(&mut self, tag: &'static str, param: &str, factor: f32, corrections: bool) -> Result<usize, String> {
        self.atk_restore(tag)?;
        let t = self.param_table(param).ok_or(format!("找不到参数表 {param}（进入游戏后再试）"))?;
        let rows: Vec<usize> = self.param_rows(t).into_iter().map(|r| r.1).collect();
        let (start, mut img) = read_rows_image(&self.p, &rows)?;
        let bk = scale_rows(start, &mut img, &rows, factor, corrections);
        let n = bk.len();
        let ok = self.p.write_bytes(start, &img);
        // keep the backup even on failure: part of the table may already be modified
        self.atk_backup.insert(tag, bk);
        if !ok {
            let _ = self.atk_restore(tag);
            return Err(format!("写入参数表 {param} 失败"));
        }
        Ok(n)
    }
    pub fn atk_restore(&mut self, tag: &str) -> Result<(), String> {
        let Some(bk) = self.atk_backup.get(tag) else { return Ok(()) };
        let rows: Vec<usize> = bk.iter().map(|r| r.0).collect();
        let (start, mut img) = read_rows_image(&self.p, &rows)?;
        unscale_rows(start, &mut img, bk);
        if !self.p.write_bytes(start, &img) { return Err("还原参数表失败".into()); }
        self.atk_backup.remove(tag);
        Ok(())
    }
    // ---------- hitbox-triggered zero-key auto-deflect ----------
    pub fn set_auto_deflect(&mut self, on: bool, deflect_unblockable: bool) -> Result<(), String> {
        let state = self.scratch + DEFLECT_STATE_OFF;
        if on {
            if !self.has(&["GuardCheck", "AddSpEffect", "WorldChrMan"]) {
                return Err("自动格挡所需特征码缺失（GuardCheck / AddSpEffect / WorldChrMan）".into());
            }
            if !self.deflect_hooked {
                let code_addr = self.scratch + DEFLECT_CODE_OFF;
                let init_state = [1u8, deflect_unblockable as u8, 0, 0, 0, 0, 0, 0];
                if !self.p.write_bytes(state, &init_state) {
                    return Err("写入自动格挡状态失败".into());
                }
                let tr = Asm::auto_deflect_trampoline(
                    state,
                    self.b.world_chr_man,
                    MAIN_PLAYER as u32,
                    self.b.add_sp_effect,
                    self.b.guard_check,
                );
                if !self.p.write_bytes(code_addr, &tr) {
                    return Err("写入自动格挡跳板代码失败".into());
                }
                self.p.flush_icache(code_addr, tr.len());
                let jmp = Asm::jmp_abs_14(code_addr);
                if !self.p.patch_code(self.b.guard_check, &jmp) {
                    return Err("注入受击判定 Hook 失败".into());
                }
                self.deflect_hooked = true;
            } else {
                let flags = [1u8, deflect_unblockable as u8];
                self.p.write_bytes(state, &flags);
            }
        } else {
            let _ = self.p.write_bytes(state, &[0u8, 0u8]);
            if self.deflect_hooked && self.b.guard_check != 0 {
                if self.p.patch_code(self.b.guard_check, &ORIG_GUARD_CHECK_BYTES) {
                    self.deflect_hooked = false;
                } else {
                    return Err("还原受击判定代码失败".into());
                }
            }
        }
        Ok(())
    }

    pub fn deflect_hooked(&self) -> bool { self.deflect_hooked }
    pub fn deflect_count(&self) -> u32 { self.p.r::<u32>(self.scratch + DEFLECT_STATE_OFF + 4).unwrap_or(0) }
    pub fn reset_deflect_count(&self) { let _ = self.p.w(self.scratch + DEFLECT_STATE_OFF + 4, 0u32); }

    pub fn restore_all(&mut self) {
        let any_hook = self.deflect_hooked || self.rune_hooked || self.fly_hooked;
        let _ = self.set_auto_deflect(false, false);
        let _ = self.set_rune_mul(false, 1.0);
        let _ = self.set_fly_mode(false, 0.0);
        if any_hook {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        self.maintain_twiggy_tear(false);
        self.disarm_auto_revive();
        self.no_goods_consume(false);
        let _ = self.atk_restore("pc");
        let _ = self.atk_restore("npc");
        self.no_damage(false);
    }

    // ---------- item / relic injection ----------
    pub fn inject_item(&self, req: &ItemReq) -> Result<String, String> {
        if !self.has(&["ItemInject", "TlsDefaultCtx", "TlsIndex", "MapItemMan"]) { return Err("物品注入所需特征码缺失".into()); }
        if self.player().is_none() { return Err("还没进入游戏".into()); }
        let mut id = req.id as u32;
        let kind = id >> 28;
        let (mut eff, mut art, mut m1, mut m2, mut qty, mut slot) = (req.effects, req.art, req.magic1, req.magic2, req.qty.max(1), req.slot);
        let pgd = self.pgd().ok_or("读不到角色数据")?;
        match kind {
            0 => {
                // staffs/seals keep spells, others keep weapon art
                let row = self.param_row("EquipParamWeapon", id as i32);
                let casting = row.and_then(|r| self.p.r::<i32>(r + 4)).map_or(false, |v| v == 3300 || v == 3400);
                if (4000..=8001).contains(&m1) || (4000..=8001).contains(&m2) {
                    if casting { art = -1 } else { m1 = -1; m2 = -1 }
                }
                for e in eff.iter_mut() {
                    if *e > 0 {
                        let cap = effect_cap(*e);
                        let tier = match cap { None => 0, Some(c) => req.effect_tier.min(c) };
                        *e += tier as i32;
                    }
                }
                let mut up = req.upgrade.min(3);
                if let Some(base) = row.and_then(|r| self.p.r::<u32>(r + 0x5C)) {
                    if base == 0xFFFF_FFFF { up = 0 } else {
                        let base = base / 100;
                        if base == 2 && up > 1 { up = 1 } else if base == 1 && up == 3 { up = 2 }
                    }
                }
                id += up;
                qty = 1;
                if slot == AUTO_SLOT {
                    slot = 1;
                    for i in 0..6 {
                        if self.p.r::<i32>(pgd + 0x30C + i * 4) == Some(110000) { slot = i as u32; break; }
                    }
                }
            }
            2 | 4 => {
                eff = [-1; 3]; art = -1; m1 = -1; m2 = -1;
                if kind == 4 { qty = qty.clamp(1, 8); slot = 0xFFFF_FFFF; } else {
                    qty = 1;
                    if slot == AUTO_SLOT {
                        slot = 21;
                        for i in 0..2 {
                            if self.p.r::<u32>(pgd + 0x360 + i * 4) == Some(0xFFFF_FFFF) { slot = 21 + i as u32; break; }
                        }
                    }
                }
            }
            _ => return Err(format!("不支持的物品 ID 0x{id:08X}")),
        }
        let buf = self.scratch + 0x1000;
        let mut tpl: Vec<u8> = vec![0; 0x120];
        // 1.03.3 ItemBuf: [0]=count(1), [4]=0, [8..58]=0x50-byte entry (BaseItemSpec 0x48 + qty/durability 0x08)
        let init: [u32; 22] = [
            1, 0,                   // +0x00 count, +0x04 pad
            !0, !0, !0, !0, !0,     // +0x08 id, +0x0C art, +0x10..+0x18 effects[0..3]
            !0, !0,                 // +0x1C magic1, +0x20 magic2
            0xFF00_0000,            // +0x24 (+0x1C..+0x1F of BaseItemSpec: u16 0, u8 0, u8 0xFF)
            0, 0,                   // +0x28, +0x2C
            !0, !0, !0, !0, !0, !0, // +0x30..+0x44 (+0x28..+0x3F of BaseItemSpec)
            0, 0,                   // +0x48, +0x4C (+0x40..+0x47 of BaseItemSpec)
            0xFFFF_0001, 0,         // +0x50 qty(u16) | durability(i16=-1), +0x54 pad
        ];
        for (i, v) in init.iter().enumerate() { tpl[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes()); }
        let put = |t: &mut Vec<u8>, o: usize, v: i32| t[o..o + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut tpl, 0x8, id as i32);
        put(&mut tpl, 0xC, art);
        put(&mut tpl, 0x10, eff[0]);
        put(&mut tpl, 0x14, eff[1]);
        put(&mut tpl, 0x18, eff[2]);
        put(&mut tpl, 0x1C, m1);
        put(&mut tpl, 0x20, m2);
        tpl[0x50..0x52].copy_from_slice(&(qty as u16).to_le_bytes());
        self.p.write_bytes(buf, &tpl);
        let ctx_val = self.p.ptr(self.b.tls_ctx)
            .or_else(|| (self.b.tls_main_obj != 0).then_some(self.b.tls_main_obj + 0x98))
            .unwrap_or(0);
        let code = Asm::item_inject(self.tls_set, self.b.tls_index, ctx_val, self.b.map_item_man, buf, slot, self.b.item_inject);
        self.p.write_bytes(self.scratch, &code);
        if self.p.run(self.scratch, 0, 5000) { Ok(format!("已注入 0x{id:08X}")) } else { Err("远程调用超时/失败".into()) }
    }

    pub fn inject_relic(&self, relic: i32, attrs: [i32; 3], debuffs: [i32; 3]) -> Result<String, String> {
        if !self.has(&["Relic1", "Relic2", "Relic3", "CSGaitem", "GameDataMan"]) { return Err("遗物注入所需特征码缺失".into()); }
        if self.player().is_none() { return Err("还没进入游戏".into()); }
        if relic < 0 { return Err("请选择遗物种类".into()); }
        let buf = self.scratch + 0x1400;
        let mut t = vec![0u8; 0x118];
        let put = |t: &mut Vec<u8>, o: usize, v: u32| t[o..o + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut t, 0x20, 0x8000_0000u32.wrapping_add(relic as u32));
        for o in (0x24..=0x38).step_by(4) { put(&mut t, o, !0); }
        t[0x3F] = 0xFF;
        for o in (0x48..=0x5C).step_by(4) { put(&mut t, o, !0); }
        put(&mut t, 0x28, attrs[0] as u32);
        put(&mut t, 0x2C, attrs[1] as u32);
        put(&mut t, 0x30, attrs[2] as u32);
        put(&mut t, 0x50, debuffs[0] as u32);
        put(&mut t, 0x54, debuffs[1] as u32);
        put(&mut t, 0x58, debuffs[2] as u32);
        self.p.write_bytes(buf, &t);
        let code = Asm::relic_inject(self.b.cs_gaitem, self.b.game_data_man, buf, self.b.relic1, self.b.relic2, self.b.relic3);
        self.p.write_bytes(self.scratch + 0x400, &code);
        if self.p.run(self.scratch + 0x400, 0, 5000) { Ok(format!("已注入遗物 {relic}")) } else { Err("远程调用超时/失败".into()) }
    }

    // ---------- boss summon / recruit ----------
    /// Find WorldChrMan's CSDebugChrCreator (pointer slot located by RTTI vtable, cached).
    pub fn debug_creator(&mut self) -> Result<usize, String> {
        let w = self.p.ptr(self.b.world_chr_man).ok_or("WorldChrMan 为空（先进入游戏）")?;
        if let Some(off) = self.dcc_slot {
            if let (Some(c), Some(vt)) = (self.p.ptr(w + off), self.dcc_vtable) {
                if self.p.ptr(c) == Some(vt) { return Ok(c); }
            }
        }
        if self.dcc_vtable.is_none() {
            self.dcc_vtable = self.p.rtti_vtable("CSDebugChrCreator@CS");
        }
        let vt = self.dcc_vtable.ok_or("找不到 CSDebugChrCreator 的虚表（RTTI）")?;
        let raw = self.p.read_bytes(w + 0x10000, 0x10000).ok_or("读取 WorldChrMan 失败")?;
        for (i, c) in raw.chunks_exact(8).enumerate() {
            let p = u64::from_le_bytes(c.try_into().unwrap()) as usize;
            if p > 0x10000 && p & 7 == 0 && self.p.ptr(p) == Some(vt) {
                self.dcc_slot = Some(0x10000 + i * 8);
                return Ok(p);
            }
        }
        Err("WorldChrMan 里没有调试生成器（游戏版本不符？）".into())
    }

    /// Ask the game's debug creator to spawn `c{model}` with the given NpcParam / NpcThinkParam
    /// at `pos`. The game loads resources and creates the character on its own thread;
    /// poll [`Game::spawn_result`] afterwards.
    pub fn request_spawn(&mut self, npc: i32, think: i32, pos: [f32; 3]) -> Result<(), String> {
        let c = self.debug_creator()?;
        let model = npc / 10000;
        if !(1..=9999).contains(&model) { return Err(format!("NpcParam {npc} 推不出模型编号")); }
        let mut name = [0u16; 0x20];
        for (i, ch) in format!("c{model:04}").encode_utf16().enumerate() { name[i] = ch; }
        let name_b: Vec<u8> = name.iter().flat_map(|c| c.to_le_bytes()).collect();
        let mut posb = [0u8; 16];
        for i in 0..3 { posb[i * 4..i * 4 + 4].copy_from_slice(&pos[i].to_le_bytes()); }
        let ok = self.p.write_bytes(c + DCC_POS, &posb)
            && self.p.w(c + DCC_NPC, npc)
            && self.p.w(c + DCC_THINK, think)
            && self.p.w(c + DCC_EVENT, 0i32)
            && self.p.w(c + DCC_TALK, 0i32)
            && self.p.write_bytes(c + DCC_NAME, &name_b)
            && self.p.w(c + DCC_COUNT, 1i32)
            && self.p.w(c + DCC_LAST, 0u64)
            && self.p.w(c + DCC_STEP_REQ, 1u8);
        if ok { Ok(()) } else { Err("写入生成请求失败".into()) }
    }

    /// The character created by the last request (None while loading).
    pub fn spawn_result(&mut self) -> Option<usize> {
        let c = self.debug_creator().ok()?;
        self.p.ptr(c + DCC_LAST).filter(|&p| p > 0x10000)
    }

    /// ChrIns field offsets in NR differ from ER, so find npc_param_id by matching live enemies
    /// against NpcParam: [o] = row id, [o+4] = id/10000 (model), [o+0xC] = NpcParam.teamType.
    pub fn team_offset(&mut self) -> Option<usize> {
        if self.team_off.is_some() { return self.team_off; }
        let t = self.param_table("NpcParam")?;
        let rows: HashMap<i32, usize> = self.param_rows(t).into_iter().collect();
        let pl = self.player();
        let mut votes: HashMap<usize, u32> = HashMap::new();
        for chr in self.all_chrs() {
            if Some(chr) == pl { continue; }
            let Some(raw) = self.p.read_bytes(chr, 0x140) else { continue };
            let i32at = |o: usize| i32::from_le_bytes(raw[o..o + 4].try_into().unwrap());
            for o in (0x40..0x120).step_by(4) {
                let id = i32at(o);
                if id < 10000 || i32at(o + 4) != id / 10000 { continue; }
                let Some(&row) = rows.get(&id) else { continue };
                if self.p.r::<u8>(row + NPCPARAM_TEAM) == Some(raw[o + 0xC]) {
                    *votes.entry(o).or_default() += 1;
                }
            }
        }
        let (o, n) = votes.into_iter().max_by_key(|v| v.1)?;
        if n < 2 { return None; }
        self.team_off = Some(o + 0xC);
        self.team_off
    }
    pub fn chr_npc(&mut self, chr: usize) -> Option<i32> { let o = self.team_offset()?; self.p.r(chr + o - 0xC) }
    pub fn chr_team(&mut self, chr: usize) -> Option<u8> { let o = self.team_offset()?; self.p.r(chr + o) }
    pub fn set_chr_team(&mut self, chr: usize, team: u8) -> bool {
        match self.team_offset() { Some(o) => self.p.w(chr + o, team), None => false }
    }
    /// Team the ally should join: the player's own team.
    pub fn player_team(&mut self) -> Option<u8> { let pl = self.player()?; self.chr_team(pl) }

    pub fn recruit(&mut self, chr: usize, name: String, spawned: bool) -> Result<Ally, String> {
        self.team_offset().ok_or("还没定位到阵营字段（附近需要有至少两个敌人）")?;
        let team = self.player_team().filter(|&t| t != 0).ok_or("读取玩家阵营失败")?;
        let old_team = self.chr_team(chr).ok_or("读取目标阵营失败")?;
        let npc = self.chr_npc(chr).unwrap_or(0);
        if !self.set_chr_team(chr, team) { return Err("写入阵营失败".into()); }
        Ok(Ally { chr, npc, name, old_team, spawned })
    }
    pub fn dismiss(&mut self, a: &Ally) {
        if !self.all_chrs().contains(&a.chr) { return; }
        if a.spawned {
            self.chr_no_damage(a.chr, false);
            if let Some(d) = self.module(a.chr, 0) { self.p.w(d + 0x140, 0i32); }
        } else {
            self.chr_no_damage(a.chr, false);
            self.set_chr_team(a.chr, a.old_team);
        }
    }
    pub fn chr_no_damage(&self, chr: usize, on: bool) {
        if let Some(d) = self.module(chr, 0) {
            if let Some(v) = self.p.r::<u8>(d + 0x189) {
                let nv = if on { v | 8 } else { v & !8 };
                if nv != v { self.p.w(d + 0x189, nv); }
            }
        }
    }
    pub fn chr_max_hp(&self, chr: usize) -> Option<i32> { self.p.r(self.module(chr, 0)? + 0x144) }
    /// Teleport `chr` next to the player (physics position).
    pub fn bring_to_player(&self, chr: usize) {
        let (Some(pl), Some(ph)) = (self.player(), self.module(chr, 0x68)) else { return };
        let Some(p) = self.chr_pos(pl) else { return };
        self.p.w(ph + 0x70, p[0] + 1.5);
        self.p.w(ph + 0x74, p[1] + 0.3);
        self.p.w(ph + 0x78, p[2] + 1.5);
    }

    // ---------- characters (diagnostic / tests) ----------
    #[allow(dead_code)]
    pub fn chr_pos(&self, chr: usize) -> Option<[f32; 3]> {
        let ph = self.module(chr, 0x68)?;
        Some([self.p.r(ph + 0x70)?, self.p.r(ph + 0x74)?, self.p.r(ph + 0x78)?])
    }
    #[allow(dead_code)]
    pub fn chr_anim(&self, chr: usize) -> Option<i32> { self.p.r(self.module(chr, 0x80)? + 0x98) }
    #[allow(dead_code)]
    pub fn chr_hp(&self, chr: usize) -> Option<i32> { self.p.r(self.module(chr, 0)? + 0x140) }
    #[allow(dead_code)]
    pub fn all_chrs(&self) -> Vec<usize> {
        let mut out = vec![];
        let Some(w) = self.p.ptr(self.b.world_chr_man) else { return out };
        let n: i32 = self.p.r(w + CHRSET_COUNT).unwrap_or(0);
        for s in 0..n.clamp(0, 64) as usize {
            let Some(set) = self.p.ptr(w + CHRSET_ARRAY + s * 0x18) else { continue };
            let cnt: i32 = self.p.r(set + 0x10).unwrap_or(0);
            let Some(arr) = self.p.ptr(set + 0x18) else { continue };
            let cnt = cnt.clamp(0, 4096) as usize;
            let Some(raw) = self.p.read_bytes(arr, cnt * 16) else { continue };
            for c in raw.chunks(16) {
                let p = u64::from_le_bytes(c[0..8].try_into().unwrap()) as usize;
                if p >= 0x10000 { out.push(p); }
            }
        }
        out
    }
}

pub const AUTO_SLOT: u32 = 10000;

pub struct ItemReq {
    pub id: i64,
    pub upgrade: u32,
    pub effects: [i32; 3],
    pub effect_tier: u32,
    pub art: i32,
    pub magic1: i32,
    pub magic2: i32,
    pub qty: u32,
    pub slot: u32,
}

fn effect_cap(id: i32) -> Option<u32> {
    const C0: &[i32] = &[8883100, 8370000, 8610600, 8881200, 8650000, 8460200, 8884000, 8885000, 8883000, 8884100, 8884200, 8885100, 8885200, 8884300, 8520001, 8330500, 8330700, 8460500, 8530000, 8530100, 8610500, 8610000, 8610100, 8620010, 8610300, 8610400, 8350400, 8360000, 8330900, 8610700, 8620100, 8652000, 8320400, 8450000, 8450100, 8460100, 8410100, 8420100, 8420200, 8430000, 8440200, 8600300, 8620000, 8640000, 8640100, 8460300, 8460400, 8500000, 8530200, 8880200, 8880300, 8880400, 8881000, 8881100, 8650100, 8652100, 8660200, 8880000, 8880100, 8882100, 8882200, 8882300, 8882400, 8882500, 8881300, 8881400, 8881500, 8881600, 8882000];
    const C1: &[i32] = &[8000000, 8010000, 8010100, 8020000, 8100000, 8100100, 8100200, 8100300, 8100400, 8330400, 8200000, 8200100, 8200200, 8200300, 8200400, 8200500, 8020100, 8020200, 8120000, 8230000];
    const C2: &[i32] = &[8300000, 8350000, 8320300, 8320100, 8420000, 8670000, 8110000, 8110300, 8110600, 8111000, 8310000, 8600100, 8600200, 8130000, 8330600, 8330000, 8330200, 8320000, 8660000, 8110900, 8110800, 8330100, 8330300, 8340000, 8340100, 8510000, 8140000, 8110200, 8110700, 8660100, 8670100, 8210000, 8210100, 8210200, 8210300, 8110500, 8210400, 8210500, 8210600, 8110100, 8110400];
    if C2.contains(&id) { Some(2) } else if C1.contains(&id) { Some(1) } else if C0.contains(&id) { Some(0) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_level_breakpoints() {
        assert_eq!(hero_level_cap(&[1, 2, 12, 15]), Some(15));
        assert_eq!(hero_level_cap(&[1, 2, 12, 15, 26, 30, 1, 12]), Some(30));
        for levels in [&[][..], &[30], &[1, 2, 12], &[0, 1, 15, 30], &[1, 2, 12, 15, 26, 30, u16::MAX]] {
            assert_eq!(hero_level_cap(levels), None);
        }
    }

    /// Enemy-attack scaling through the real Process API, on a table inside a 256 MB region
    /// (the old row-by-row writes needed ~18 s here).
    #[test]
    fn atk_scale_bulk_is_fast_and_reversible() {
        const N: usize = 16687;
        const STRIDE: usize = 0x1D0;
        let exe = std::env::current_exe().unwrap();
        let p = Process::open(exe.file_name().unwrap().to_str().unwrap()).unwrap();
        let mem = p.alloc(256 << 20).unwrap();
        assert!(p.write_bytes(mem, &vec![1u8; 256 << 20])); // commit every page
        let orig: Vec<u8> = (0..N * STRIDE).map(|i| (i * 31 % 251) as u8).collect();
        assert!(p.write_bytes(mem, &orig));
        let rows: Vec<usize> = (0..N).rev().map(|i| mem + i * STRIDE).chain([mem]).collect(); // unordered + one duplicate

        let t = std::time::Instant::now();
        let (start, mut img) = read_rows_image(&p, &rows).unwrap();
        let bk = scale_rows(start, &mut img, &rows, 0.5, false);
        assert!(p.write_bytes(start, &img));
        let took = t.elapsed();
        println!("apply {took:?}");
        assert!(took.as_secs_f32() < 1.0);
        assert_eq!(bk.len(), N);

        let now = p.read_bytes(mem, orig.len()).unwrap();
        let scaled = [0x50, 0x52, 0x54, 0x56, 0x188];
        for i in 0..N * STRIDE {
            let f = i % STRIDE & !1;
            if !scaled.contains(&f) { assert_eq!(now[i], orig[i], "touched +{f:#x}"); continue; }
            let o = i & !1;
            let (w, g) = (u16::from_le_bytes([orig[o], orig[o + 1]]), u16::from_le_bytes([now[o], now[o + 1]]));
            assert_eq!(g, if w == 0 { 0 } else { (w as f32 * 0.5).round().max(1.0) as u16 });
        }
        let (start, mut img) = read_rows_image(&p, &rows).unwrap();
        unscale_rows(start, &mut img, &bk);
        assert!(p.write_bytes(start, &img));
        assert!(p.read_bytes(mem, orig.len()).unwrap() == orig);
        p.free(mem);
    }
    /// RTTI lookup used by the boss summon must find CSDebugChrCreator's vtable (RVA 0x2C1CBE0 in 1.03.3).
    #[test]
    fn debug_creator_vtable_on_disk_exe() {
        let path = "D:/SteamLibrary/steamapps/common/ELDEN RING NIGHTREIGN/Game/nightreign.exe";
        let Ok(d) = std::fs::read(path) else { return };
        let u32at = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) as usize;
        let pe = u32at(0x3c);
        let nsec = u16::from_le_bytes(d[pe + 6..pe + 8].try_into().unwrap()) as usize;
        let opt = u16::from_le_bytes(d[pe + 20..pe + 22].try_into().unwrap()) as usize;
        let image = 0x1_4000_0000usize;
        let mut sec = HashMap::new();
        for i in 0..nsec {
            let o = pe + 24 + opt + 40 * i;
            let name = String::from_utf8_lossy(&d[o..o + 8]).trim_end_matches('\0').to_string();
            let (va, rsz, rptr) = (u32at(o + 12), u32at(o + 16), u32at(o + 20));
            sec.entry(name).or_insert((image + va, d[rptr..rptr + rsz].to_vec()));
        }
        let (db, dd) = &sec[".data"];
        let (rb, rd) = &sec[".rdata"];
        let vt = crate::mem::rtti_vtable_in(image, *db, dd, *rb, rd, "CSDebugChrCreator@CS");
        assert_eq!(vt.map(|v| v - image), Some(0x2C1CBE0));
    }
    /// Run the exact signature table against the on-disk exe (file offsets mapped to RVAs).
    #[test]
    fn sigs_resolve_on_disk_exe() {
        let path = "D:/SteamLibrary/steamapps/common/ELDEN RING NIGHTREIGN/Game/nightreign.exe";
        let Ok(d) = std::fs::read(path) else { return };
        let u32at = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) as usize;
        let pe = u32at(0x3c);
        let nsec = u16::from_le_bytes(d[pe + 6..pe + 8].try_into().unwrap()) as usize;
        let opt = u16::from_le_bytes(d[pe + 20..pe + 22].try_into().unwrap()) as usize;
        let mut secs = vec![];
        for i in 0..nsec {
            let o = pe + 24 + opt + 40 * i;
            secs.push((u32at(o + 12), u32at(o + 16), u32at(o + 20), u32at(o + 36)));
        }
        let text: Vec<(usize, &[u8])> = secs.iter().filter(|s| s.3 & 0x2000_0000 != 0 && s.0 < 0x0300_0000)
            .map(|&(va, rs, rp, _)| (va, &d[rp..rp + rs])).collect();
        let scan = |pat: &str| { let p = Pattern::new(pat); text.iter().find_map(|(va, buf)| p.find(buf).map(|o| va + o)) };
        let read = |rva: usize| secs.iter().find(|s| s.0 <= rva && rva < s.0 + s.1).map(|s| i32::from_le_bytes(d[s.2 + rva - s.0..s.2 + rva - s.0 + 4].try_into().unwrap()));
        let (b, missing) = resolve(scan, read);
        println!("missing {missing:?}");
        let want = [(b.world_chr_man, 0x3c0f0a8), (b.game_data_man, 0x3c078d0), (b.solo_param, 0x3c28880), (b.cs_gaitem, 0x3c131c8),
            (b.map_item_man, 0x3c10b68), (b.tls_ctx, 0x4683528), (b.tls_main_obj, 0x3c1f880), (b.tls_index, 0x4683530), (b.item_inject, 0x57ca60),
            (b.relic1, 0x69fed0), (b.relic2, 0x1f0160), (b.relic3, 0x8b9bc0), (b.soul, 0x2098c0), (b.murk, 0x209730), (b.sigil, 0x209970),
            (b.guard_check, 0x43a095), (b.add_sp_effect, 0x3c7fd0), (b.remove_sp_effect, 0x504e80),
            (b.event_flag, 0x3c115a8), (b.set_event_flag, 0x60d330), (b.game_flow_man, 0x3c13258),
            (b.set_level, 0x209e20), (b.sync_level, 0x209ef0), (b.update_equip, 0x20e170),
            (b.sync_chr_stats, 0x20dcd0), (b.phys_write, 0x470933)];
        for (got, exp) in want { assert_eq!(got, exp, "got {got:#x} want {exp:#x}"); }
        assert!(missing.is_empty());
    }

    /// If nightreign.exe is currently running, verify live attach resolves all 18 signatures
    /// and reads valid player / param / ChrSet data (read-only).
    #[test]
    fn live_attach_if_running() {
        let Ok(g) = Game::attach() else { return };
        let base = g.p.base;
        let missing = g.missing.clone();
        let b = g.b;
        let hp = g.hp();
        let fp_st = g.fp_st();
        let runes = g.runes();
        let pc_tbl = g.param_table("AtkParam_Pc");
        let npc_tbl = g.param_table("AtkParam_Npc");
        let chrs = g.all_chrs();
        g.p.free(g.scratch);
        println!("live pid={} base={base:#x} missing={missing:?}", g.p.pid);
        println!("live hp={hp:?} fp_st={fp_st:?} runes={runes:?} pc_tbl={pc_tbl:?} npc_tbl={npc_tbl:?} chrs={}", chrs.len());
        assert!(missing.is_empty(), "live missing sigs: {missing:?}");
        let want = [(b.world_chr_man - base, 0x3c0f0a8), (b.game_data_man - base, 0x3c078d0), (b.solo_param - base, 0x3c28880),
            (b.cs_gaitem - base, 0x3c131c8), (b.map_item_man - base, 0x3c10b68), (b.tls_ctx - base, 0x4683528),
            (b.tls_main_obj - base, 0x3c1f880), (b.tls_index - base, 0x4683530), (b.item_inject - base, 0x57ca60),
            (b.relic1 - base, 0x69fed0), (b.relic2 - base, 0x1f0160), (b.relic3 - base, 0x8b9bc0), (b.soul - base, 0x2098c0),
            (b.murk - base, 0x209730), (b.sigil - base, 0x209970), (b.guard_check - base, 0x43a095),
            (b.add_sp_effect - base, 0x3c7fd0), (b.remove_sp_effect - base, 0x504e80),
            (b.event_flag - base, 0x3c115a8), (b.set_event_flag - base, 0x60d330), (b.game_flow_man - base, 0x3c13258),
            (b.set_level - base, 0x209e20), (b.sync_level - base, 0x209ef0), (b.update_equip - base, 0x20e170),
            (b.sync_chr_stats - base, 0x20dcd0), (b.phys_write - base, 0x470933)];
        for (got, exp) in want { assert_eq!(got, exp, "live RVA got {got:#x} want {exp:#x}"); }
    }

    #[test]
    #[ignore]
    fn live_speffect_roundtrip() {
        let Ok(g) = Game::attach() else { return };
        for id in [705_020i32, 6_999_500, 8_970_061] {
            let before = g.has_sp_effect(id);
            let added = g.add_sp_effect(id);
            std::thread::sleep(std::time::Duration::from_millis(50));
            let during = g.has_sp_effect(id);
            // Also scan raw nodes ignoring flags
            let mut raw_flags = None;
            if let Some(pl) = g.player() {
                if let Some(se) = g.p.ptr(pl + 0x190) {
                    let mut node = g.p.ptr(se + 8).unwrap_or(0);
                    for _ in 0..256 {
                        if node < 0x10000 { break; }
                        if g.p.r::<i32>(node + 8) == Some(id) { raw_flags = g.p.r::<u32>(node + 0x68); break; }
                        node = g.p.ptr(node + 0x38).unwrap_or(0);
                    }
                }
            }
            let removed = g.remove_sp_effect(id);
            let after = g.has_sp_effect(id);
            println!("roundtrip {id}: before={before} added={added} during={during} raw_flags={raw_flags:?} removed={removed} after={after}");
        }
        g.p.free(g.scratch);
    }
}
