//! Global hotkey polling and interactive key-binding capture
//! (zero key/mouse injection — auto-deflect hooks hitbox collision directly).
#![allow(non_snake_case)]

#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(vk: i32) -> i16;
}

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
pub const HOTKEY_COUNT: usize = 10;

pub const DEFAULT_HOTKEYS: [u16; HOTKEY_COUNT] = [
    0x70, // F1  锁血
    0x71, // F2  无敌
    0x74, // F5  锁蓝
    0x75, // F6  锁绿
    0x76, // F7  无限大招/技艺
    0x77, // F8  倒地三秒复活
    0x78, // F9  无限道具
    0x79, // F10 免疫异常
    0x73, // F4  自动格挡
    0x00, // 未绑定 局内一键通关（可自行绑定）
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
];

#[inline]
fn is_down(vk: u16) -> bool {
    vk != 0 && (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0)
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
    /// Poll rising edges for configurable VKs.
    /// When `paused` is true (e.g. while rebinding a hotkey) or when a slot's VK just changed,
    /// suppresses triggering while syncing key-down state so releasing a freshly bound key never fires.
    pub fn poll(&mut self, vks: &[u16; HOTKEY_COUNT], paused: bool) -> [bool; HOTKEY_COUNT] {
        let mut out = [false; HOTKEY_COUNT];
        for i in 0..HOTKEY_COUNT {
            let vk = vks[i];
            if vk == 0 {
                self.prev[i] = false;
                self.prev_vks[i] = 0;
                continue;
            }
            let down = is_down(vk);
            let changed = vk != self.prev_vks[i];
            if !paused && !changed && down && !self.prev[i] {
                out[i] = true;
            }
            self.prev[i] = down;
            self.prev_vks[i] = vk;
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

/// Captures the next newly-pressed keyboard / extra-mouse key for hotkey rebinding.
pub struct KeyCapture {
    was_down: [bool; 256],
}

impl KeyCapture {
    pub fn begin() -> Self {
        let mut was_down = [false; 256];
        for vk in 1u16..255 {
            was_down[vk as usize] = is_down(vk);
        }
        Self { was_down }
    }

    pub fn poll(&mut self) -> Option<CaptureEvent> {
        let mut ev = None;
        for vk in 1u16..255 {
            let down = is_down(vk);
            let rising = down && !self.was_down[vk as usize];
            self.was_down[vk as usize] = down;
            if rising && ev.is_none() {
                if vk == 0x1B {
                    ev = Some(CaptureEvent::Cancel);
                } else if vk == 0x2E || vk == 0x08 {
                    ev = Some(CaptureEvent::Clear);
                } else if is_bindable_vk(vk) {
                    ev = Some(CaptureEvent::Key(vk));
                }
            }
        }
        ev
    }
}

pub fn is_bindable_vk(vk: u16) -> bool {
    match vk {
        // Middle / X1 / X2 mouse buttons (never LMB/RMB so UI clicking stays safe)
        0x04..=0x06 => true,
        // Tab, Enter, Pause, CapsLock, Space, PageUp..Down, Arrows, Insert
        0x09 | 0x0D | 0x13 | 0x14 | 0x20 | 0x21..=0x28 | 0x2D => true,
        // 0-9, A-Z
        0x30..=0x39 | 0x41..=0x5A => true,
        // Numpad 0-9, * + - . /
        0x60..=0x6F => true,
        // F1-F24
        0x70..=0x87 => true,
        // NumLock, ScrollLock
        0x90 | 0x91 => true,
        // Left/Right Shift, Ctrl, Alt (skip generic 0x10..=0x12 to avoid duplicate firing)
        0xA0..=0xA5 => true,
        // OEM punctuation keys (; = , - . / ` [ \ ] ')
        0xBA..=0xC0 | 0xDB..=0xDF => true,
        _ => false,
    }
}

pub fn vk_name(vk: u16) -> String {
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
        assert!(is_bindable_vk(0x70));
        assert!(!is_bindable_vk(0x01)); // LMB never bindable
        assert!(!is_bindable_vk(0x1B)); // Esc reserved for cancel
    }
}
