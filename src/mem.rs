//! Minimal Win32 process memory helpers (own FFI, no extra crates).
#![allow(non_snake_case, clippy::upper_case_acronyms)]
use std::ffi::c_void;

type HANDLE = *mut c_void;
type BOOL = i32;

#[repr(C)]
struct PROCESSENTRY32W {
    dwSize: u32,
    cntUsage: u32,
    th32ProcessID: u32,
    th32DefaultHeapID: usize,
    th32ModuleID: u32,
    cntThreads: u32,
    th32ParentProcessID: u32,
    pcPriClassBase: i32,
    dwFlags: u32,
    szExeFile: [u16; 260],
}

#[repr(C)]
struct MODULEENTRY32W {
    dwSize: u32,
    th32ModuleID: u32,
    th32ProcessID: u32,
    GlblcntUsage: u32,
    ProccntUsage: u32,
    modBaseAddr: *mut u8,
    modBaseSize: u32,
    hModule: *mut c_void,
    szModule: [u16; 256],
    szExePath: [u16; 260],
}

#[repr(C)]
struct MEMORY_BASIC_INFORMATION {
    BaseAddress: usize,
    AllocationBase: usize,
    AllocationProtect: u32,
    __align1: u32,
    RegionSize: usize,
    State: u32,
    Protect: u32,
    Type: u32,
    __align2: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> HANDLE;
    fn Process32FirstW(h: HANDLE, e: *mut PROCESSENTRY32W) -> BOOL;
    fn Process32NextW(h: HANDLE, e: *mut PROCESSENTRY32W) -> BOOL;
    fn Module32FirstW(h: HANDLE, e: *mut MODULEENTRY32W) -> BOOL;
    fn Module32NextW(h: HANDLE, e: *mut MODULEENTRY32W) -> BOOL;
    fn CloseHandle(h: HANDLE) -> BOOL;
    fn OpenProcess(access: u32, inherit: BOOL, pid: u32) -> HANDLE;
    fn ReadProcessMemory(h: HANDLE, addr: *const c_void, buf: *mut c_void, size: usize, read: *mut usize) -> BOOL;
    fn WriteProcessMemory(h: HANDLE, addr: *mut c_void, buf: *const c_void, size: usize, written: *mut usize) -> BOOL;
    fn VirtualProtectEx(h: HANDLE, addr: *mut c_void, size: usize, new_prot: u32, old_prot: *mut u32) -> BOOL;
    fn FlushInstructionCache(h: HANDLE, addr: *const c_void, size: usize) -> BOOL;
    fn VirtualQueryEx(h: HANDLE, addr: *const c_void, buf: *mut MEMORY_BASIC_INFORMATION, len: usize) -> usize;
    fn VirtualAllocEx(h: HANDLE, addr: *mut c_void, size: usize, ty: u32, prot: u32) -> *mut c_void;
    fn VirtualFreeEx(h: HANDLE, addr: *mut c_void, size: usize, ty: u32) -> BOOL;
    fn CreateRemoteThread(h: HANDLE, attr: *mut c_void, stack: usize, start: *mut c_void, param: *mut c_void, flags: u32, tid: *mut u32) -> HANDLE;
    fn WaitForSingleObject(h: HANDLE, ms: u32) -> u32;
    fn GetExitCodeProcess(h: HANDLE, code: *mut u32) -> BOOL;
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, name: *const u8) -> *mut c_void;
}

const TH32CS_SNAPPROCESS: u32 = 0x2;
const TH32CS_SNAPMODULE: u32 = 0x8;
const TH32CS_SNAPMODULE32: u32 = 0x10;
const PROCESS_ALL_ACCESS: u32 = 0x1F_FFFF;
const INVALID: HANDLE = -1isize as HANDLE;

fn wstr(s: &[u16]) -> String {
    let n = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..n])
}

pub fn find_pid(exe: &str) -> Option<u32> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID { return None; }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                if wstr(&e.szExeFile).eq_ignore_ascii_case(exe) { found = Some(e.th32ProcessID); break; }
                if Process32NextW(snap, &mut e) == 0 { break; }
            }
        }
        CloseHandle(snap);
        found
    }
}

pub fn proc_running(exe: &str) -> bool { find_pid(exe).is_some() }

pub struct Process {
    h: HANDLE,
    pub pid: u32,
    pub base: usize,
    pub size: usize,
}
unsafe impl Send for Process {}
unsafe impl Sync for Process {}

impl Drop for Process {
    fn drop(&mut self) { unsafe { CloseHandle(self.h); } }
}

impl Process {
    pub fn open(exe: &str) -> Result<Process, String> {
        let pid = find_pid(exe).ok_or_else(|| format!("没找到 {exe}，请先用 HajimiMod 启动游戏"))?;
        unsafe {
            let h = OpenProcess(PROCESS_ALL_ACCESS, 0, pid);
            if h.is_null() { return Err("打开进程失败（试试右键以管理员身份运行）".into()); }
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid);
            if snap == INVALID { CloseHandle(h); return Err("读取模块列表失败，游戏可能还在启动，稍后再连".into()); }
            let mut m: MODULEENTRY32W = std::mem::zeroed();
            m.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
            let mut res = None;
            if Module32FirstW(snap, &mut m) != 0 {
                loop {
                    if wstr(&m.szModule).eq_ignore_ascii_case(exe) {
                        res = Some((m.modBaseAddr as usize, m.modBaseSize as usize));
                        break;
                    }
                    if Module32NextW(snap, &mut m) == 0 { break; }
                }
            }
            CloseHandle(snap);
            let Some((base, size)) = res else { CloseHandle(h); return Err("找不到主模块".into()); };
            Ok(Process { h, pid, base, size })
        }
    }

    pub fn alive(&self) -> bool {
        let mut code = 0u32;
        unsafe { GetExitCodeProcess(self.h, &mut code) != 0 && code == 259 }
    }

    pub fn read_bytes(&self, addr: usize, len: usize) -> Option<Vec<u8>> {
        if addr < 0x10000 { return None; }
        let mut buf = vec![0u8; len];
        let mut n = 0usize;
        let ok = unsafe { ReadProcessMemory(self.h, addr as _, buf.as_mut_ptr() as _, len, &mut n) };
        if ok != 0 && n == len { Some(buf) } else { None }
    }
    pub fn read_into(&self, addr: usize, buf: &mut [u8]) -> bool {
        let mut n = 0usize;
        unsafe { ReadProcessMemory(self.h, addr as _, buf.as_mut_ptr() as _, buf.len(), &mut n) != 0 && n == buf.len() }
    }
    pub fn r<T: Copy + Default>(&self, addr: usize) -> Option<T> {
        if addr < 0x10000 { return None; }
        let mut v = T::default();
        let mut n = 0usize;
        let ok = unsafe {
            ReadProcessMemory(self.h, addr as _, &mut v as *mut T as _, std::mem::size_of::<T>(), &mut n)
        };
        if ok != 0 { Some(v) } else { None }
    }
    pub fn ptr(&self, addr: usize) -> Option<usize> {
        self.r::<u64>(addr).map(|v| v as usize).filter(|&v| v >= 0x10000)
    }
    /// [[[base]+o0]+o1]... ; returns final address (last offset added, not dereferenced)
    pub fn chain(&self, base: usize, offs: &[usize]) -> Option<usize> {
        let mut a = self.ptr(base)?;
        for (i, o) in offs.iter().enumerate() {
            if i + 1 == offs.len() { return Some(a + o); }
            a = self.ptr(a + o)?;
        }
        Some(a)
    }
    pub fn write_bytes(&self, addr: usize, data: &[u8]) -> bool {
        if addr < 0x10000 { return false; }
        let mut n = 0usize;
        unsafe { WriteProcessMemory(self.h, addr as _, data.as_ptr() as _, data.len(), &mut n) != 0 && n == data.len() }
    }
    pub fn w<T: Copy>(&self, addr: usize, v: T) -> bool {
        let bytes = unsafe { std::slice::from_raw_parts(&v as *const T as *const u8, std::mem::size_of::<T>()) };
        self.write_bytes(addr, bytes)
    }
    pub fn flush_icache(&self, addr: usize, len: usize) {
        if addr >= 0x10000 && len > 0 {
            unsafe { FlushInstructionCache(self.h, addr as _, len); }
        }
    }
    /// Temporarily mark executable code RWX, write patch bytes, restore protection, and flush icache.
    pub fn patch_code(&self, addr: usize, data: &[u8]) -> bool {
        if addr < 0x10000 || data.is_empty() { return false; }
        let mut old = 0u32;
        let prot_ok = unsafe { VirtualProtectEx(self.h, addr as _, data.len(), 0x40, &mut old) != 0 };
        let ok = self.write_bytes(addr, data);
        if prot_ok {
            let mut tmp = 0u32;
            unsafe { VirtualProtectEx(self.h, addr as _, data.len(), old, &mut tmp); }
        }
        if ok { self.flush_icache(addr, data.len()); }
        ok
    }
    pub fn read_wstr(&self, addr: usize, max: usize) -> Option<String> {
        let b = self.read_bytes(addr, max * 2)?;
        let w: Vec<u16> = b.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(wstr(&w))
    }
    pub fn alloc(&self, size: usize) -> Option<usize> {
        let p = unsafe { VirtualAllocEx(self.h, std::ptr::null_mut(), size, 0x3000, 0x40) };
        if p.is_null() { None } else { Some(p as usize) }
    }
    pub fn free(&self, addr: usize) {
        unsafe { VirtualFreeEx(self.h, addr as _, 0, 0x8000); }
    }
    /// run code at `addr` on a new remote thread and wait (ms)
    pub fn run(&self, addr: usize, param: usize, wait_ms: u32) -> bool {
        unsafe {
            let t = CreateRemoteThread(self.h, std::ptr::null_mut(), 0, addr as _, param as _, 0, std::ptr::null_mut());
            if t.is_null() { return false; }
            let r = WaitForSingleObject(t, wait_ms);
            CloseHandle(t);
            r == 0
        }
    }

    /// Executable sections of the main module, read from the live process.
    /// Uses VirtualQueryEx to skip PAGE_GUARD / PAGE_NOACCESS pages (e.g. anti-tamper guard pages inside .text)
    /// without discarding the rest of the section.
    /// Read `len` bytes at `start`, skipping uncommitted / guard pages (left zeroed).
    fn read_committed(&self, start: usize, len: usize) -> (Vec<u8>, bool) {
        const MEM_COMMIT: u32 = 0x1000;
        const PAGE_NOACCESS: u32 = 0x01;
        const PAGE_GUARD: u32 = 0x100;
        let end = start + len;
        let mut buf = vec![0u8; len];
        let mut any_read = false;
        let mut addr = start;
        while addr < end {
            let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            let r = unsafe {
                VirtualQueryEx(self.h, addr as _, &mut mbi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>())
            };
            if r == 0 || mbi.RegionSize == 0 { break; }
            let reg_end = mbi.BaseAddress.saturating_add(mbi.RegionSize).min(end);
            if reg_end <= addr { break; }
            if mbi.State == MEM_COMMIT && (mbi.Protect & (PAGE_NOACCESS | PAGE_GUARD)) == 0 {
                let off = addr - start;
                let n = reg_end - addr;
                for (k, chunk) in buf[off..off + n].chunks_mut(0x10_0000).enumerate() {
                    if self.read_into(addr + k * 0x10_0000, chunk) { any_read = true; }
                }
            }
            addr = reg_end;
        }
        (buf, any_read)
    }

    /// Read a PE section of the main module by name (e.g. ".rdata"). Returns (address, bytes).
    pub fn section(&self, name: &str) -> Option<(usize, Vec<u8>)> {
        let hdr = self.read_bytes(self.base, 0x1000)?;
        let pe = u32::from_le_bytes(hdr[0x3c..0x40].try_into().ok()?) as usize;
        let nsec = u16::from_le_bytes(hdr[pe + 6..pe + 8].try_into().ok()?) as usize;
        let opt = u16::from_le_bytes(hdr[pe + 20..pe + 22].try_into().ok()?) as usize;
        for i in 0..nsec {
            let o = pe + 24 + opt + 40 * i;
            if o + 40 > hdr.len() { break; }
            let n = &hdr[o..o + 8];
            let n = std::str::from_utf8(&n[..n.iter().position(|&c| c == 0).unwrap_or(8)]).unwrap_or("");
            if n != name { continue; }
            let vsz = u32::from_le_bytes(hdr[o + 8..o + 12].try_into().ok()?) as usize;
            let va = u32::from_le_bytes(hdr[o + 12..o + 16].try_into().ok()?) as usize;
            let (buf, ok) = self.read_committed(self.base + va, vsz);
            return ok.then_some((self.base + va, buf));
        }
        None
    }

    /// Locate the MSVC vtable of `class` (e.g. "CSDebugChrCreator@CS") through RTTI.
    pub fn rtti_vtable(&self, class: &str) -> Option<usize> {
        let (db, dd) = self.section(".data")?;
        let (rb, rd) = self.section(".rdata")?;
        rtti_vtable_in(self.base, db, &dd, rb, &rd, class)
    }

    pub fn exec_sections(&self) -> Vec<(usize, Vec<u8>)> {
        let mut out = vec![];
        let Some(hdr) = self.read_bytes(self.base, 0x1000) else { return out };
        let pe = u32::from_le_bytes(hdr[0x3c..0x40].try_into().unwrap()) as usize;
        if pe + 24 > hdr.len() { return out; }
        let nsec = u16::from_le_bytes(hdr[pe + 6..pe + 8].try_into().unwrap()) as usize;
        let opt = u16::from_le_bytes(hdr[pe + 20..pe + 22].try_into().unwrap()) as usize;
        for i in 0..nsec {
            let o = pe + 24 + opt + 40 * i;
            if o + 40 > hdr.len() { break; }
            let vsz = u32::from_le_bytes(hdr[o + 8..o + 12].try_into().unwrap()) as usize;
            let va = u32::from_le_bytes(hdr[o + 12..o + 16].try_into().unwrap()) as usize;
            let ch = u32::from_le_bytes(hdr[o + 36..o + 40].try_into().unwrap());
            if ch & 0x2000_0000 == 0 || va > 0x0300_0000 || vsz == 0 { continue; } // only the main .text
            let sec_start = self.base + va;
            let (buf, any_read) = self.read_committed(sec_start, vsz);
            if any_read { out.push((sec_start, buf)); }
        }
        out
    }
}

pub fn kernel_proc(module: &str, name: &str) -> usize {
    let w: Vec<u16> = module.encode_utf16().chain(Some(0)).collect();
    let n: Vec<u8> = name.bytes().chain(Some(0)).collect();
    unsafe { GetProcAddress(GetModuleHandleW(w.as_ptr()), n.as_ptr()) as usize }
}

/// "48 8B ?? ????" style pattern
pub struct Pattern { bytes: Vec<Option<u8>> }
impl Pattern {
    pub fn new(s: &str) -> Pattern {
        let mut bytes = vec![];
        for tok in s.split_whitespace() {
            if tok.chars().all(|c| c == '?') {
                for _ in 0..(tok.len() / 2).max(1) { bytes.push(None); }
            } else {
                let t = tok.as_bytes();
                for i in (0..t.len()).step_by(2) {
                    let pair = std::str::from_utf8(&t[i..i + 2]).unwrap();
                    bytes.push(if pair.contains('?') { None } else { Some(u8::from_str_radix(pair, 16).unwrap()) });
                }
            }
        }
        Pattern { bytes }
    }
    pub fn find(&self, hay: &[u8]) -> Option<usize> {
        let (anchor_i, anchor) = self.bytes.iter().enumerate().find_map(|(i, b)| b.map(|b| (i, b)))?;
        let n = self.bytes.len();
        if hay.len() < n { return None; }
        let mut p = anchor_i;
        while p < hay.len() - (n - anchor_i) + 1 {
            match hay[p..hay.len() - (n - anchor_i - 1)].iter().position(|&b| b == anchor) {
                None => return None,
                Some(k) => {
                    let start = p + k - anchor_i;
                    if self.bytes.iter().enumerate().all(|(j, b)| b.map_or(true, |b| hay[start + j] == b)) {
                        return Some(start);
                    }
                    p = p + k + 1;
                }
            }
        }
        None
    }
}

/// RTTI lookup on raw section images: type descriptors live in .data, complete-object
/// locators and vtables in .rdata. Returns the vtable address (first virtual function slot).
pub fn rtti_vtable_in(image: usize, db: usize, dd: &[u8], rb: usize, rd: &[u8], class: &str) -> Option<usize> {
    let needle = format!(".?AV{class}@");
    let nb = needle.as_bytes();
    let pos = (0..dd.len().saturating_sub(nb.len())).find(|&i| dd[i] == nb[0] && &dd[i..i + nb.len()] == nb)?;
    let tdb = ((db + pos - 0x10 - image) as u32).to_le_bytes();
    let mut i = 12;
    while i + 4 <= rd.len() {
        if rd[i..i + 4] == tdb && rd[i - 12..i - 8] == [1, 0, 0, 0] && rd[i - 8..i - 4] == [0, 0, 0, 0] {
            let colb = ((rb + i - 12) as u64).to_le_bytes();
            if let Some(v) = rd.chunks_exact(8).position(|c| c == colb) {
                return Some(rb + v * 8 + 8);
            }
        }
        i += 4;
    }
    None
}
