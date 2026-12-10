//! Tiny x64 emitter for the three remote calls the trainer makes.
pub struct Asm(pub Vec<u8>);

impl Asm {
    pub fn new() -> Asm { Asm(vec![]) }
    fn b(&mut self, bytes: &[u8]) -> &mut Self { self.0.extend_from_slice(bytes); self }
    fn d(&mut self, v: u32) -> &mut Self { self.0.extend_from_slice(&v.to_le_bytes()); self }
    fn q(&mut self, v: u64) -> &mut Self { self.0.extend_from_slice(&v.to_le_bytes()); self }
    pub fn sub_rsp(&mut self, n: u32) -> &mut Self { self.b(&[0x48, 0x81, 0xEC]).d(n) }
    pub fn add_rsp(&mut self, n: u32) -> &mut Self { self.b(&[0x48, 0x81, 0xC4]).d(n) }
    pub fn mov_rax(&mut self, v: usize) -> &mut Self { self.b(&[0x48, 0xB8]).q(v as u64) }
    pub fn mov_rcx(&mut self, v: usize) -> &mut Self { self.b(&[0x48, 0xB9]).q(v as u64) }
    pub fn mov_rdx(&mut self, v: usize) -> &mut Self { self.b(&[0x48, 0xBA]).q(v as u64) }
    pub fn mov_r8(&mut self, v: usize) -> &mut Self { self.b(&[0x49, 0xB8]).q(v as u64) }
    pub fn mov_edx_imm(&mut self, v: u32) -> &mut Self { self.b(&[0xBA]).d(v) }
    pub fn call_rax(&mut self) -> &mut Self { self.b(&[0xFF, 0xD0]) }
    pub fn ret(&mut self) -> &mut Self { self.b(&[0xC3]) }

    pub fn bytes(&self) -> Vec<u8> { self.0.clone() }

    /// TlsSetValue(*tls_index_ptr, ctx_val); MapItemMan->inject(buf, buf+0xAC, buf+0x74, buf+0x78, 0, slot)
    pub fn item_inject(tls_set: usize, tls_index: usize, ctx_val: usize, map_item_man: usize, buf: usize, slot: u32, func: usize) -> Vec<u8> {
        let mut a = Asm::new();
        a.sub_rsp(0x228)
            .mov_rax(tls_index).b(&[0x8B, 0x08])            // mov ecx,[rax]
            .mov_rdx(ctx_val)                               // mov rdx,ctx_val
            .mov_rax(tls_set).call_rax()
            .mov_rcx(map_item_man).b(&[0x48, 0x8B, 0x09])   // mov rcx,[rcx]
            .mov_rdx(buf)
            .b(&[0x4C, 0x8D, 0x4A, 0x74])                   // lea r9,[rdx+74]
            .b(&[0x4C, 0x8D, 0x82, 0xAC, 0, 0, 0])          // lea r8,[rdx+AC]
            .b(&[0x48, 0x8D, 0x42, 0x78])                   // lea rax,[rdx+78]
            .b(&[0x48, 0x89, 0x44, 0x24, 0x20])             // mov [rsp+20],rax
            .b(&[0xC6, 0x44, 0x24, 0x28, 0])                // mov byte [rsp+28],0
            .b(&[0xC7, 0x44, 0x24, 0x30]).d(slot)           // mov dword [rsp+30],slot
            .mov_rax(func).call_rax()
            .add_rsp(0x228).ret();
        a.bytes()
    }

    /// relic: f1(CSGaitem, buf, buf+20, 0); id=f2(&PGD->+1D8, buf, 1, 0, 0, 0); f3(&tmp, id)
    pub fn relic_inject(gaitem: usize, game_data_man: usize, buf: usize, f1: usize, f2: usize, f3: usize) -> Vec<u8> {
        let mut a = Asm::new();
        a.b(&[0x41, 0x56])                                  // push r14
            .sub_rsp(0x220)
            .mov_rax(gaitem).b(&[0x48, 0x8B, 0x08])         // mov rcx,[rax]
            .mov_rax(game_data_man).b(&[0x48, 0x8B, 0x00])  // mov rax,[rax]
            .b(&[0x4C, 0x8B, 0x70, 0x08])                   // mov r14,[rax+8]
            .b(&[0x45, 0x31, 0xC9])                         // xor r9d,r9d
            .mov_r8(buf + 0x20).mov_rdx(buf)
            .mov_rax(f1).call_rax()
            .b(&[0xC6, 0x44, 0x24, 0x28, 0])                // mov byte [rsp+28],0
            .b(&[0xC6, 0x44, 0x24, 0x20, 0])                // mov byte [rsp+20],0
            .b(&[0x45, 0x31, 0xC9])                         // xor r9d,r9d
            .b(&[0x41, 0xB8, 1, 0, 0, 0])                   // mov r8d,1
            .mov_rdx(buf)
            .b(&[0x49, 0x8D, 0x8E, 0xD8, 0x01, 0, 0])       // lea rcx,[r14+1D8]
            .mov_rax(f2).call_rax()
            .b(&[0x89, 0xC2])                               // mov edx,eax
            .b(&[0x48, 0x8D, 0x8C, 0x24, 0xA0, 0, 0, 0])    // lea rcx,[rsp+A0]
            .mov_rax(f3).call_rax()
            .add_rsp(0x220)
            .b(&[0x41, 0x5E])                               // pop r14
            .ret();
        a.bytes()
    }

    /// fn(PlayerGameData, amount)
    pub fn add_soul(pgd: usize, amount: i32, func: usize) -> Vec<u8> {
        let mut a = Asm::new();
        a.sub_rsp(0x28).mov_rcx(pgd).mov_edx_imm(amount as u32).mov_rax(func).call_rax().add_rsp(0x28).ret();
        a.bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dump() {
        let hex = |v: Vec<u8>| v.iter().map(|b| format!("{b:02x}")).collect::<String>();
        println!("ITEM {}", hex(Asm::item_inject(0x1111, 0x2222, 0x3333, 0x4444, 0x5555, 7, 0x6666)));
        println!("RELIC {}", hex(Asm::relic_inject(0x1111, 0x2222, 0x5000, 0xa1, 0xa2, 0xa3)));
        println!("SOUL {}", hex(Asm::add_soul(0x1111, -5, 0x2222)));
    }
}
