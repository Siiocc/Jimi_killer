//! Global hotkey polling (with Alt/Ctrl/Shift combo support) and interactive key-binding capture.
//! Zero key/mouse injection — auto-deflect, rune multiplier, and fly mode use native hooks.
#![allow(non_snake_case)]

#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(vk: i32) -> i16;
}

/// Packed hotkey format (100% backward-compatible with plain u8 VK codes):
///   low byte  (0x00FF): Windows VK code (0 = unbound)
///   high byte (0x0700): modifier bitmask (MOD_ALT | MOD_CTRL | MOD_SHIFT)
pub const MOD_ALT: u16 = 0x0100;
pub const MOD_CTRL: u16 = 0x0200;
pub const MOD_SHIFT: u16 = 0x0400;
pub const MOD_MASK: u16 = MOD_ALT | MOD_CTRL | MOD_SHIFT;

pub const HK_LOCK_HP: usize = 0;
pub const HK_GOD: usize = 1;
pub const HK_LOCK_FP: usize = 2;
pub const HK_LOCK_ST: usize = 3;
pub const HK_INF_SKILL: usize = 4;
pub const HK_REVIVE: usize = 5;
pub const HK_INF_GOODS: usize = 6;
pub const HK_IMMUNE: usize = 7;
pub const HK_DEFLECT: usize = 8;
pub const HK_CLEAR: usize = 9;
pub const HK_TWIGGY: usize = 10;
pub const HK_FLY: usize = 11;
pub const HK_FLY_UP: usize = 12;
pub const HK_FLY_DOWN: usize = 13;
pub const HOTKEY_COUNT: usize = 14;

pub const DEFAULT_HOTKEYS: [u16; HOTKEY_COUNT] = [
    0x70,           // F1      锁血
    0x71,           // F2      无敌
    0x74,           // F5      锁蓝
    0x75,           // F6      锁绿
    0x76,           // F7      无限大招/技艺
    0x77,           // F8      倒地三秒复活
    0x78,           // F9      无限道具
    0x79,           // F10     免疫异常
    0x73,           // F4      自动格挡
    0x00,           // 未绑定   局内一键通关
    0x00,           // 未绑定   死亡不掉卢恩（细枝破露滴）
    MOD_ALT | 0x36, // Alt+6   激活飞行模式（兼容主键盘 6 与小键盘 Num6）
    MOD_ALT | 0x37, // Alt+7   向上飞行（兼容主键盘 7 与小键盘 Num7）
    MOD_ALT | 0x38, // Alt+8   向下飞行（兼容主键盘 8 与小键盘 Num8）
];

pub const HOTKEY_KEYS: [&str; HOTKEY_COUNT] = [
    "lock_hp",
    "god",
    "lock_fp",
    "lock_st",
    "inf_skill",
    "auto_revive",
    "inf_goods",
    "immune",
    "deflect",
    "instant_clear",
    "twiggy_tear",
    "fly_mode",
    "fly_up",
    "fly_down",
];

pub const HOTKEY_NAMES: [&str; HOTKEY_COUNT] = [
    "锁血",
    "无敌",
    "锁蓝",
    "锁绿",
    "无限大招 / 技艺",
    "倒地三秒复活",
    "无限道具",
    "免疫异常",
    "自动格挡",
    "局内一键通关",
    "死亡不掉卢恩（细枝破露滴）",
    "激活飞行模式",
    "向上飞行",
    "向下飞行",
];

#[inline]
fn raw_down(vk: u16) -> bool {
    vk != 0 && (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0)
}

#[inline]
fn current_mods() -> u16 {
    let mut m = 0u16;
    if raw_down(0x12) || raw_down(0xA4) || raw_down(0xA5) { m |= MOD_ALT; }
    if raw_down(0x11) || raw_down(0xA2) || raw_down(0xA3) { m |= MOD_CTRL; }
    if raw_down(0x10) || raw_down(0xA0) || raw_down(0xA1) { m |= MOD_SHIFT; }
    m
}

/// Check whether a packed hotkey combo (modifier mask + VK) is currently held down.
/// For modifier + top-row digit combos (e.g. Alt+6/7/8), accepts BOTH top-row 0-9 and Numpad Num0-Num9.
pub fn is_combo_down(code: u16) -> bool {
    let vk = code & 0xFF;
    if vk == 0 { return false; }
    let want_mods = code & MOD_MASK;
    let key_hit = if want_mods != 0 && (0x30..=0x39).contains(&vk) {
        raw_down(vk) || raw_down(0x60 + (vk - 0x30))
    } else {
        raw_down(vk)
    };
    if !key_hit { return false; }
    // Standalone modifier key bound directly (rare, e.g. LShift)
    if (0xA0..=0xA5).contains(&vk) && want_mods == 0 {
        return true;
    }
    let cur = current_mods();
    if want_mods != 0 {
        (cur & want_mods) == want_mods
    } else {
        // Plain key without modifiers should not fire when Alt or Ctrl is held
        (cur & (MOD_ALT | MOD_CTRL)) == 0
    }
}

pub struct HotkeyEdges {
    prev: [bool; HOTKEY_COUNT],
    prev_vks: [u16; HOTKEY_COUNT],
}

impl Default for HotkeyEdges {
    fn default() -> Self {
        Self {
            prev: [false; HOTKEY_COUNT],
            prev_vks: [0; HOTKEY_COUNT],
        }
    }
}

impl HotkeyEdges {
    /// Poll rising edges for configurable hotkeys (supports both bare keys and Alt/Ctrl/Shift combos).
    pub fn poll(&mut self, vks: &[u16; HOTKEY_COUNT], paused: bool) -> [bool; HOTKEY_COUNT] {
        let mut out = [false; HOTKEY_COUNT];
        for i in 0..HOTKEY_COUNT {
            let code = vks[i];
            if (code & 0xFF) == 0 {
                self.prev[i] = false;
                self.prev_vks[i] = 0;
                continue;
            }
            let down = is_combo_down(code);
            let changed = code != self.prev_vks[i];
            if !paused && !changed && down && !self.prev[i] {
                out[i] = true;
            }
            self.prev[i] = down;
            self.prev_vks[i] = code;
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureEvent {
    Cancel,
    Clear,
    Key(u16),
}

/// Captures the next newly-pressed key (optionally combined with held Alt/Ctrl/Shift) for hotkey rebinding.
pub struct KeyCapture {
    was_down: [bool; 256],
}

impl KeyCapture {
    pub fn begin() -> Self {
        let mut was_down = [false; 256];
        for vk in 1u16..255 {
            was_down[vk as usize] = raw_down(vk);
        }
        Self { was_down }
    }

    pub fn poll(&mut self) -> Option<CaptureEvent> {
        let mut ev = None;
        let mods = current_mods();
        for vk in 1u16..255 {
            let down = raw_down(vk);
            let rising = down && !self.was_down[vk as usize];
            self.was_down[vk as usize] = down;
            if rising && ev.is_none() {
                if vk == 0x1B {
                    ev = Some(CaptureEvent::Cancel);
                } else if vk == 0x2E || vk == 0x08 {
                    ev = Some(CaptureEvent::Clear);
                } else if is_primary_bindable_vk(vk) {
                    ev = Some(CaptureEvent::Key(mods | vk));
                }
            }
        }
        ev
    }
}

/// Non-modifier keys that finalize a hotkey capture (can be combined with Alt/Ctrl/Shift).
pub fn is_primary_bindable_vk(vk: u16) -> bool {
    match vk {
        0x04..=0x06 => true,
        0x09 | 0x0D | 0x13 | 0x14 | 0x20 | 0x21..=0x28 | 0x2D => true,
        0x30..=0x39 | 0x41..=0x5A => true,
        0x60..=0x6F => true,
        0x70..=0x87 => true,
        0x90 | 0x91 => true,
        0xBA..=0xC0 | 0xDB..=0xDF => true,
        _ => false,
    }
}

fn base_vk_name(vk: u16) -> String {
    match vk {
        0 => "未绑定".into(),
        0x04 => "MouseMid".into(),
        0x05 => "Mouse4".into(),
        0x06 => "Mouse5".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x13 => "Pause".into(),
        0x14 => "CapsLock".into(),
        0x20 => "Space".into(),
        0x21 => "PgUp".into(),
        0x22 => "PgDn".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2D => "Insert".into(),
        0x30..=0x39 => format!("{}", (vk as u8) as char),
        0x41..=0x5A => format!("{}", (vk as u8) as char),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x6A => "Num*".into(),
        0x6B => "Num+".into(),
        0x6D => "Num-".into(),
        0x6E => "Num.".into(),
        0x6F => "Num/".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x90 => "NumLock".into(),
        0x91 => "ScrLock".into(),
        0xA0 => "LShift".into(),
        0xA1 => "RShift".into(),
        0xA2 => "LCtrl".into(),
        0xA3 => "RCtrl".into(),
        0xA4 => "LAlt".into(),
        0xA5 => "RAlt".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        _ => format!("VK_{vk:02X}"),
    }
}

pub fn vk_name(code: u16) -> String {
    let vk = code & 0xFF;
    if vk == 0 {
        return "未绑定".into();
    }
    let mut parts: Vec<&str> = Vec::with_capacity(4);
    if code & MOD_CTRL != 0 { parts.push("Ctrl"); }
    if code & MOD_ALT != 0 { parts.push("Alt"); }
    if code & MOD_SHIFT != 0 { parts.push("Shift"); }
    let base = base_vk_name(vk);
    if parts.is_empty() {
        base
    } else {
        format!("{}+{base}", parts.join("+"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_defaults() {
        assert_eq!(vk_name(0), "未绑定");
        assert_eq!(vk_name(0x70), "F1");
        assert_eq!(vk_name(0x79), "F10");
        assert_eq!(vk_name(0x61), "Num1");
        assert_eq!(vk_name(0x05), "Mouse4");
        assert_eq!(vk_name(0x47), "G");
        assert_eq!(vk_name(MOD_ALT | 0x36), "Alt+6");
        assert_eq!(vk_name(MOD_ALT | 0x37), "Alt+7");
        assert_eq!(vk_name(MOD_ALT | 0x38), "Alt+8");
        assert_eq!(vk_name(MOD_CTRL | MOD_ALT | 0x46), "Ctrl+Alt+F");
        assert!(is_primary_bindable_vk(0x70));
        assert!(is_primary_bindable_vk(0x36));
        assert!(!is_primary_bindable_vk(0x01)); // LMB never bindable
        assert!(!is_primary_bindable_vk(0x1B)); // Esc reserved for cancel
        assert!(!is_primary_bindable_vk(0xA4)); // LAlt waits for primary key
    }
}
