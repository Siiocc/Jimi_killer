//! Persistent trainer state & user preferences (saved as Jimi_killer.json next to the exe, with %APPDATA% fallback).
//! Custom hotkeys and item favorites are ALWAYS persisted; cheat toggles & multipliers are restored only when `remember == true`.
use crate::input::{DEFAULT_HOTKEYS, HOTKEY_COUNT, HOTKEY_KEYS, MOD_MASK};
use crate::DeflectCfg;
use serde_json::{json, Map, Value};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct SavedState {
    pub remember: bool,
    pub lock_hp: bool,
    pub lock_fp: bool,
    pub lock_st: bool,
    pub god: bool,
    pub immune: bool,
    pub inf_skill: bool,
    pub auto_revive: bool,
    pub inf_goods: bool,
    pub twiggy_tear: bool,
    pub deflect: bool,
    pub atk_mul: f32,
    pub def_mul: f32,
    pub rune_mul: f32,
    pub atk_on: bool,
    pub def_on: bool,
    pub rune_on: bool,
    pub level_input: i32,
    pub fly_speed: f32,
    pub runes_input: i32,
    pub add_amount: [i32; 3],
    pub dcfg: DeflectCfg,
    pub hotkeys: [u16; HOTKEY_COUNT],
    pub favorites: Vec<i64>,
}

impl Default for SavedState {
    fn default() -> Self {
        Self {
            remember: false,
            lock_hp: false,
            lock_fp: false,
            lock_st: false,
            god: false,
            immune: false,
            inf_skill: false,
            auto_revive: false,
            inf_goods: false,
            twiggy_tear: false,
            deflect: false,
            atk_mul: 2.0,
            def_mul: 2.0,
            rune_mul: 2.0,
            atk_on: false,
            def_on: false,
            rune_on: false,
            level_input: 30,
            fly_speed: 12.0,
            runes_input: 999_999,
            add_amount: [100_000, 100_000, 100],
            dcfg: DeflectCfg {
                deflect_unblockable: false,
            },
            hotkeys: DEFAULT_HOTKEYS,
            favorites: vec![],
        }
    }
}

fn primary_path() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|d| d.join("Jimi_killer.json"))
}

fn fallback_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Jimi_killer").join("config.json"))
}

impl SavedState {
    /// Return a copy that keeps always-saved preferences (hotkeys & favorites) while resetting cheat toggles if `remember == false`.
    pub fn for_persistence(&self) -> Self {
        if self.remember {
            self.clone()
        } else {
            Self {
                hotkeys: self.hotkeys,
                favorites: self.favorites.clone(),
                ..Self::default()
            }
        }
    }

    pub fn to_json(&self) -> String {
        let mut hk_map = Map::new();
        for i in 0..HOTKEY_COUNT {
            hk_map.insert(HOTKEY_KEYS[i].to_string(), json!(self.hotkeys[i]));
        }
        let v = json!({
            "remember": self.remember,
            "lock_hp": self.lock_hp,
            "lock_fp": self.lock_fp,
            "lock_st": self.lock_st,
            "god": self.god,
            "immune": self.immune,
            "inf_skill": self.inf_skill,
            "auto_revive": self.auto_revive,
            "inf_goods": self.inf_goods,
            "twiggy_tear": self.twiggy_tear,
            "deflect": self.deflect,
            "atk_mul": self.atk_mul,
            "def_mul": self.def_mul,
            "rune_mul": self.rune_mul,
            "atk_on": self.atk_on,
            "def_on": self.def_on,
            "rune_on": self.rune_on,
            "level_input": self.level_input,
            "fly_speed": self.fly_speed,
            "runes_input": self.runes_input,
            "add_amount": self.add_amount,
            "dcfg": {
                "deflect_unblockable": self.dcfg.deflect_unblockable,
            },
            "hotkeys": hk_map,
            "favorites": self.favorites,
        });
        serde_json::to_string_pretty(&v).unwrap_or_default()
    }

    pub fn from_json(s: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(s).ok()?;
        let mut st = Self::default();
        let b = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
        let f = |k: &str, d: f32| v.get(k).and_then(Value::as_f64).map_or(d, |x| x as f32);
        let i = |k: &str, d: i32| v.get(k).and_then(Value::as_i64).map_or(d, |x| x as i32);
        st.remember = b("remember", false);
        st.lock_hp = b("lock_hp", false);
        st.lock_fp = b("lock_fp", false);
        st.lock_st = b("lock_st", false);
        st.god = b("god", false);
        st.immune = b("immune", false);
        st.inf_skill = b("inf_skill", false);
        st.auto_revive = b("auto_revive", false);
        st.inf_goods = b("inf_goods", false);
        st.twiggy_tear = b("twiggy_tear", false);
        st.deflect = b("deflect", false);
        st.atk_mul = f("atk_mul", 2.0).clamp(0.1, 100.0);
        st.def_mul = f("def_mul", 2.0).clamp(0.1, 100.0);
        st.rune_mul = f("rune_mul", 2.0).clamp(0.1, 100.0);
        st.atk_on = b("atk_on", false);
        st.def_on = b("def_on", false);
        st.rune_on = b("rune_on", false);
        st.level_input = i("level_input", 30).clamp(1, 99);
        st.fly_speed = f("fly_speed", 12.0).clamp(2.0, 50.0);
        st.runes_input = i("runes_input", 999_999).clamp(0, 99_999_999);
        if let Some(arr) = v.get("add_amount").and_then(Value::as_array) {
            for k in 0..3 {
                if let Some(x) = arr.get(k).and_then(Value::as_i64) {
                    st.add_amount[k] = (x as i32).clamp(-9_999_999, 9_999_999);
                }
            }
        }
        if let Some(dc) = v.get("dcfg") {
            st.dcfg.deflect_unblockable = dc.get("deflect_unblockable").and_then(Value::as_bool).unwrap_or(false);
        }
        if let Some(hk) = v.get("hotkeys").and_then(Value::as_object) {
            for idx in 0..HOTKEY_COUNT {
                if let Some(code) = hk.get(HOTKEY_KEYS[idx]).and_then(Value::as_u64) {
                    if code <= (MOD_MASK as u64 | 0xFF) {
                        st.hotkeys[idx] = code as u16;
                    }
                }
            }
        }
        if let Some(favs) = v.get("favorites").and_then(Value::as_array) {
            let mut list: Vec<i64> = favs.iter().filter_map(Value::as_i64).collect();
            list.sort_unstable();
            list.dedup();
            st.favorites = list;
        }
        Some(st)
    }

    pub fn load() -> Option<Self> {
        for p in [primary_path(), fallback_path()].into_iter().flatten() {
            if let Ok(text) = std::fs::read_to_string(&p) {
                if let Some(st) = Self::from_json(&text) {
                    return Some(st);
                }
            }
        }
        None
    }

    pub fn save(&self) -> Option<PathBuf> {
        let data = self.to_json();
        if let Some(p) = primary_path() {
            if std::fs::write(&p, &data).is_ok() {
                return Some(p);
            }
        }
        if let Some(p) = fallback_path() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if std::fs::write(&p, &data).is_ok() {
                return Some(p);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{HK_CLEAR, HK_FLY, HK_LOCK_HP, MOD_ALT};

    #[test]
    fn roundtrip_and_prefs() {
        let mut st = SavedState::default();
        st.remember = true;
        st.lock_hp = true;
        st.immune = true;
        st.inf_skill = true;
        st.auto_revive = true;
        st.inf_goods = true;
        st.twiggy_tear = true;
        st.atk_mul = 3.5;
        st.rune_mul = 5.0;
        st.atk_on = true;
        st.rune_on = true;
        st.level_input = 12;
        st.fly_speed = 18.0;
        st.dcfg.deflect_unblockable = true;
        st.hotkeys[HK_LOCK_HP] = 0x61; // Num1
        st.hotkeys[HK_CLEAR] = 0x7A;   // F11
        st.hotkeys[HK_FLY] = MOD_ALT | 0x36; // Alt+6
        st.favorites = vec![100_000, 400_002, 100_000];
        let json = st.to_json();
        let back = SavedState::from_json(&json).expect("parse");
        let mut exp = st.clone();
        exp.favorites = vec![100_000, 400_002];
        assert_eq!(back, exp);

        // When remember=false, for_persistence keeps hotkeys & favorites while resetting cheat toggles
        st.remember = false;
        let persisted = st.for_persistence();
        assert!(!persisted.lock_hp);
        assert!(!persisted.twiggy_tear);
        assert_eq!(persisted.hotkeys[HK_LOCK_HP], 0x61);
        assert_eq!(persisted.hotkeys[HK_FLY], MOD_ALT | 0x36);
        assert_eq!(persisted.favorites, st.favorites);
    }

    #[test]
    fn legacy_json_compat() {
        let legacy = r#"{"remember": true, "lock_hp": true, "atk_mul": 4.0}"#;
        let st = SavedState::from_json(legacy).expect("legacy");
        assert!(st.remember);
        assert!(st.lock_hp);
        assert!(!st.twiggy_tear);
        assert_eq!(st.hotkeys, DEFAULT_HOTKEYS);
        assert!(st.favorites.is_empty());
    }
}
