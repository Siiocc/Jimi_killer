//! Persistent trainer state (saved as Jimi_killer.json next to the exe, with %APPDATA% fallback).
use crate::input::Key;
use crate::DeflectCfg;
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct SavedState {
    pub remember: bool,
    pub lock_hp: bool,
    pub lock_fp: bool,
    pub lock_st: bool,
    pub god: bool,
    pub immune: bool,
    pub deflect: bool,
    pub atk_mul: f32,
    pub def_mul: f32,
    pub atk_on: bool,
    pub def_on: bool,
    pub runes_input: i32,
    pub add_amount: [i32; 3],
    pub dcfg: DeflectCfg,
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
            deflect: false,
            atk_mul: 2.0,
            def_mul: 2.0,
            atk_on: false,
            def_on: false,
            runes_input: 999_999,
            add_amount: [100_000, 100_000, 100],
            dcfg: DeflectCfg {
                range: 6.0,
                anim_lo: 3000,
                anim_hi: 3999,
                hold_ms: 60,
                gap_ms: 90,
                tap_mode: true,
                key: Key::MouseRight,
            },
        }
    }
}

fn key_to_str(k: Key) -> String {
    match k {
        Key::MouseRight => "MouseRight".into(),
        Key::MouseLeft => "MouseLeft".into(),
        Key::MouseMiddle => "MouseMiddle".into(),
        Key::Mouse4 => "Mouse4".into(),
        Key::Mouse5 => "Mouse5".into(),
        Key::Vk(v) => format!("Vk:{v}"),
    }
}

fn key_from_str(s: &str) -> Key {
    match s {
        "MouseRight" => Key::MouseRight,
        "MouseLeft" => Key::MouseLeft,
        "MouseMiddle" => Key::MouseMiddle,
        "Mouse4" => Key::Mouse4,
        "Mouse5" => Key::Mouse5,
        _ => s.strip_prefix("Vk:").and_then(|v| v.parse::<u16>().ok()).map_or(Key::MouseRight, Key::Vk),
    }
}

fn primary_path() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|d| d.join("Jimi_killer.json"))
}

fn fallback_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Jimi_killer").join("config.json"))
}

impl SavedState {
    pub fn to_json(&self) -> String {
        let v = json!({
            "remember": self.remember,
            "lock_hp": self.lock_hp,
            "lock_fp": self.lock_fp,
            "lock_st": self.lock_st,
            "god": self.god,
            "immune": self.immune,
            "deflect": self.deflect,
            "atk_mul": self.atk_mul,
            "def_mul": self.def_mul,
            "atk_on": self.atk_on,
            "def_on": self.def_on,
            "runes_input": self.runes_input,
            "add_amount": self.add_amount,
            "dcfg": {
                "range": self.dcfg.range,
                "anim_lo": self.dcfg.anim_lo,
                "anim_hi": self.dcfg.anim_hi,
                "hold_ms": self.dcfg.hold_ms,
                "gap_ms": self.dcfg.gap_ms,
                "tap_mode": self.dcfg.tap_mode,
                "key": key_to_str(self.dcfg.key),
            }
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
        st.deflect = b("deflect", false);
        st.atk_mul = f("atk_mul", 2.0).clamp(0.1, 100.0);
        st.def_mul = f("def_mul", 2.0).clamp(0.1, 100.0);
        st.atk_on = b("atk_on", false);
        st.def_on = b("def_on", false);
        st.runes_input = i("runes_input", 999_999).clamp(0, 99_999_999);
        if let Some(arr) = v.get("add_amount").and_then(Value::as_array) {
            for k in 0..3 {
                if let Some(x) = arr.get(k).and_then(Value::as_i64) {
                    st.add_amount[k] = (x as i32).clamp(-9_999_999, 9_999_999);
                }
            }
        }
        if let Some(dc) = v.get("dcfg") {
            st.dcfg.range = dc.get("range").and_then(Value::as_f64).map_or(6.0, |x| (x as f32).clamp(1.0, 20.0));
            st.dcfg.anim_lo = dc.get("anim_lo").and_then(Value::as_i64).map_or(3000, |x| (x as i32).clamp(0, 99999));
            st.dcfg.anim_hi = dc.get("anim_hi").and_then(Value::as_i64).map_or(3999, |x| (x as i32).clamp(0, 99999));
            st.dcfg.hold_ms = dc.get("hold_ms").and_then(Value::as_u64).map_or(60, |x| x.clamp(16, 500));
            st.dcfg.gap_ms = dc.get("gap_ms").and_then(Value::as_u64).map_or(90, |x| x.clamp(16, 500));
            st.dcfg.tap_mode = dc.get("tap_mode").and_then(Value::as_bool).unwrap_or(true);
            if let Some(ks) = dc.get("key").and_then(Value::as_str) {
                st.dcfg.key = key_from_str(ks);
            }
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
    #[test]
    fn roundtrip() {
        let mut st = SavedState::default();
        st.remember = true;
        st.lock_hp = true;
        st.immune = true;
        st.atk_mul = 3.5;
        st.atk_on = true;
        st.dcfg.key = Key::Vk(0x51);
        st.dcfg.range = 8.5;
        let json = st.to_json();
        let back = SavedState::from_json(&json).expect("parse");
        assert_eq!(back, st);
    }
}
