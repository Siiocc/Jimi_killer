//! SendInput, global hotkey polling and foreground check.
#![allow(non_snake_case)]
use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct MOUSEINPUT { dx: i32, dy: i32, mouseData: u32, dwFlags: u32, time: u32, dwExtraInfo: usize }
#[repr(C)]
#[derive(Clone, Copy)]
struct KEYBDINPUT { wVk: u16, wScan: u16, dwFlags: u32, time: u32, dwExtraInfo: usize }
#[repr(C)]
union INPUT_U { mi: MOUSEINPUT, ki: KEYBDINPUT }
#[repr(C)]
struct INPUT { ty: u32, u: INPUT_U }

#[link(name = "user32")]
extern "system" {
    fn SendInput(n: u32, inputs: *const INPUT, size: i32) -> u32;
    fn GetAsyncKeyState(vk: i32) -> i16;
    fn GetForegroundWindow() -> *mut c_void;
    fn GetWindowThreadProcessId(h: *mut c_void, pid: *mut u32) -> u32;
    fn MapVirtualKeyW(code: u32, map: u32) -> u32;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key { MouseRight, MouseLeft, MouseMiddle, Mouse4, Mouse5, Vk(u16) }

impl Key {
    pub const ALL: [Key; 10] = [Key::MouseRight, Key::MouseLeft, Key::MouseMiddle, Key::Mouse4, Key::Mouse5,
        Key::Vk(0x51), Key::Vk(0x45), Key::Vk(0x10), Key::Vk(0x11), Key::Vk(0x46)];
    pub fn name(&self) -> String {
        match self {
            Key::MouseRight => "鼠标右键".into(),
            Key::MouseLeft => "鼠标左键".into(),
            Key::MouseMiddle => "鼠标中键".into(),
            Key::Mouse4 => "鼠标侧键4".into(),
            Key::Mouse5 => "鼠标侧键5".into(),
            Key::Vk(0x10) => "Shift".into(),
            Key::Vk(0x11) => "Ctrl".into(),
            Key::Vk(v) => format!("键盘 {}", *v as u8 as char),
        }
    }
}

pub fn send(k: Key, down: bool) {
    let mut inp = INPUT { ty: 0, u: INPUT_U { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: 0, time: 0, dwExtraInfo: 0 } } };
    match k {
        Key::Vk(vk) => {
            let scan = unsafe { MapVirtualKeyW(vk as u32, 0) } as u16;
            inp.ty = 1;
            inp.u.ki = KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: 0x8 | if down { 0 } else { 0x2 }, time: 0, dwExtraInfo: 0 };
        }
        _ => {
            let (flags, data) = match (k, down) {
                (Key::MouseRight, true) => (0x8, 0), (Key::MouseRight, false) => (0x10, 0),
                (Key::MouseLeft, true) => (0x2, 0), (Key::MouseLeft, false) => (0x4, 0),
                (Key::MouseMiddle, true) => (0x20, 0), (Key::MouseMiddle, false) => (0x40, 0),
                (Key::Mouse4, true) => (0x80, 1), (Key::Mouse4, false) => (0x100, 1),
                (Key::Mouse5, true) => (0x80, 2), (Key::Mouse5, false) => (0x100, 2),
                _ => (0, 0),
            };
            inp.u.mi = MOUSEINPUT { dx: 0, dy: 0, mouseData: data, dwFlags: flags, time: 0, dwExtraInfo: 0 };
        }
    }
    unsafe { SendInput(1, &inp, std::mem::size_of::<INPUT>() as i32); }
}

pub fn is_foreground(pid: u32) -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_null() { return false; }
        let mut p = 0u32;
        GetWindowThreadProcessId(h, &mut p);
        p == pid
    }
}

/// Global hotkey rising edges: [0]=F1, [1]=F2, [2]=F10, [3]=F4, [4]=F5, [5]=F6
const HOTKEY_VKS: [i32; 6] = [0x70, 0x71, 0x79, 0x73, 0x74, 0x75];

#[derive(Default)]
pub struct HotkeyEdges { prev: [bool; 6] }
impl HotkeyEdges {
    pub fn poll(&mut self) -> [bool; 6] {
        let mut out = [false; 6];
        for (i, &vk) in HOTKEY_VKS.iter().enumerate() {
            let down = unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 != 0;
            out[i] = down && !self.prev[i];
            self.prev[i] = down;
        }
        out
    }
}
