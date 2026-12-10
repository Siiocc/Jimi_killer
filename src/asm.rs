//! Tiny x64 emitter for remote calls and inline hook trampolines.
pub struct Asm(pub Vec<u8>);

impl Asm {
    pub fn new() -> Asm { Asm(vec![]) }
    fn b(&mut self, bytes: &[u8]) -> &mut Self { self.0.extend_from_slice(bytes); self }
    fn d(&mut self, v: u32) -> &mut Self { self.0.extend_from_slice(&v.to_le_bytes()); self }
    fn q(&mut self, v: u64) -> &mut Self { self.0.extend_from_slice(&v.to_le_bytes()); self }
    fn jcc_rel32(&mut self, op2: [u8; 2]) -> usize {
        self.b(&op2);
        let pos = self.0.len();
        self.d(0);
        pos
    }
    fn patch_rel32(&mut self, pos: usize) {
        let rel = (self.0.len() as isize - (pos as isize + 4)) as i32;
        self.0[pos..pos + 4].copy_from_slice(&rel.to_le_bytes());
    }
    fn jmp_abs(&mut self, target: usize) -> &mut Self {
        self.b(&[0xFF, 0x25, 0, 0, 0, 0]).q(target as u64)
    }
    pub fn jmp_abs_14(target: usize) -> [u8; 14] {
        let mut out = [0u8; 14];
        out[0] = 0xFF;
        out[1] = 0x25;
        out[6..14].copy_from_slice(&(target as u64).to_le_bytes());
        out
    }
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

    /// func(rcx, edx, r8d)
    pub fn call_rcx_edx_r8(rcx: usize, edx: u32, r8: u32, func: usize) -> Vec<u8> {
        let mut a = Asm::new();
        a.sub_rsp(0x28)
            .mov_rcx(rcx)
            .mov_edx_imm(edx)
            .b(&[0x41, 0xB8]).d(r8)
            .mov_rax(func).call_rax()
            .add_rsp(0x28).ret();
        a.bytes()
    }

    /// TlsSetValue(*tls_index_ptr, ctx_val); SetLevel(pgd, lv); SyncLevel(pgd); UpdateEquip(pgd); SyncChrStats(pgd)
    #[allow(clippy::too_many_arguments)]
    pub fn set_level(
        tls_set: usize,
        tls_index: usize,
        ctx_val: usize,
        pgd: usize,
        level: u32,
        f_set: usize,
        f_sync: usize,
        f_equip: usize,
        f_chr: usize,
    ) -> Vec<u8> {
        let mut a = Asm::new();
        a.b(&[0x53]) // push rbx
            .sub_rsp(0x20)
            .mov_rax(tls_index).b(&[0x8B, 0x08]) // mov ecx, [rax]
            .mov_rdx(ctx_val)
            .mov_rax(tls_set).call_rax()
            .mov_rcx(pgd)
            .b(&[0x48, 0x89, 0xCB])              // mov rbx, rcx
            .mov_edx_imm(level)
            .mov_rax(f_set).call_rax()
            .b(&[0x48, 0x89, 0xD9]).mov_rax(f_sync).call_rax()
            .b(&[0x48, 0x89, 0xD9]).mov_rax(f_equip).call_rax()
            .b(&[0x48, 0x89, 0xD9]).mov_rax(f_chr).call_rax()
            .add_rsp(0x20)
            .b(&[0x5B]) // pop rbx
            .ret();
        a.bytes()
    }

    /// Inline hook trampoline at PlayerGameData::AddRunes (0x2098c0, overwrites 16 bytes).
    /// State block at `state_addr`:
    ///   +0x00 u8  enabled
    ///   +0x01 u8  bypass (set to 1 during trainer's manual add_currency calls)
    ///   +0x04 f32 multiplier
    pub fn rune_mul_trampoline(state_addr: usize, add_runes_addr: usize) -> Vec<u8> {
        let mut a = Asm::new();
        let mut skip = Vec::with_capacity(3);
        a.mov_rax(state_addr)
            .b(&[0x80, 0x38, 0x00]);                 // cmp byte ptr [rax], 0
        skip.push(a.jcc_rel32([0x0F, 0x84]));        // je orig
        a.b(&[0x80, 0x78, 0x01, 0x00]);              // cmp byte ptr [rax+1], 0
        skip.push(a.jcc_rel32([0x0F, 0x85]));        // jne orig (bypass)
        a.b(&[0x85, 0xD2]);                          // test edx, edx
        skip.push(a.jcc_rel32([0x0F, 0x8E]));        // jle orig (don't touch spending/negative)

        // Positive rune gain: edx = clamp(round(edx * mul), 1, 999_999_999)
        a.b(&[0xF3, 0x0F, 0x2A, 0xC2])               // cvtsi2ss xmm0, edx
            .b(&[0xF3, 0x0F, 0x59, 0x40, 0x04])      // mulss xmm0, dword ptr [rax+4]
            .b(&[0xB8]).d(0x4E6E_6B28)               // mov eax, 999999999.0f (~1e9)
            .b(&[0x66, 0x0F, 0x6E, 0xC8])            // movd xmm1, eax
            .b(&[0xF3, 0x0F, 0x5D, 0xC1])            // minss xmm0, xmm1
            .b(&[0xF3, 0x0F, 0x2C, 0xD0])            // cvttss2si edx, xmm0
            .b(&[0x83, 0xFA, 0x01]);                 // cmp edx, 1
        let ok_min = a.jcc_rel32([0x0F, 0x8D]);      // jge ok_min
        a.b(&[0xBA]).d(1);                           // mov edx, 1
        a.patch_rel32(ok_min);

        for p in skip { a.patch_rel32(p); }
        // Exact 16 original bytes at AddRunes (0x2098c0):
        //   mov [rsp+8], rbx; push rdi; sub rsp, 0x20; mov edi, [rcx+0x6c]; mov rbx, rcx
        a.b(&[
            0x48, 0x89, 0x5C, 0x24, 0x08,
            0x57,
            0x48, 0x83, 0xEC, 0x20,
            0x8B, 0x79, 0x6C,
            0x48, 0x8B, 0xD9,
        ]);
        a.jmp_abs(add_runes_addr + 16);
        a.bytes()
    }

    /// Inline hook trampoline at CSChrPhysicsModule position writeback (0x470933, overwrites 16 bytes).
    /// Replaces Y (xmm7) with `*(f32*)(state_addr + 4)` ONLY for MainPlayer when `*(u8*)state_addr == 1`,
    /// keeping native WASD / sprint / camera X & Z movement completely intact.
    pub fn fly_trampoline(
        state_addr: usize,
        world_chr_man: usize,
        main_player_off: u32,
        phys_write_addr: usize,
    ) -> Vec<u8> {
        let mut a = Asm::new();
        let mut to_orig = Vec::with_capacity(5);

        // Save rcx & rax (safe scratch regs at 0x470933: rax was just overwritten at 0x470927, rcx overwritten at 0x47094a)
        a.mov_rax(state_addr).b(&[0x80, 0x38, 0x00]); // cmp byte ptr [rax], 0
        to_orig.push(a.jcc_rel32([0x0F, 0x84]));      // je orig

        // Verify rbx == *(*(*(*WorldChrMan + main_player_off) + 0x1B8) + 0x68)
        a.mov_rcx(world_chr_man).b(&[0x48, 0x8B, 0x09]).b(&[0x48, 0x85, 0xC9]);
        to_orig.push(a.jcc_rel32([0x0F, 0x84]));
        a.b(&[0x48, 0x8B, 0x89]).d(main_player_off).b(&[0x48, 0x85, 0xC9]);
        to_orig.push(a.jcc_rel32([0x0F, 0x84]));
        a.b(&[0x48, 0x8B, 0x89, 0xB8, 0x01, 0x00, 0x00]).b(&[0x48, 0x85, 0xC9]);
        to_orig.push(a.jcc_rel32([0x0F, 0x84]));
        a.b(&[0x48, 0x8B, 0x49, 0x68]).b(&[0x48, 0x39, 0xCB]); // mov rcx,[rcx+0x68]; cmp rbx, rcx
        to_orig.push(a.jcc_rel32([0x0F, 0x85]));               // jne orig

        // Active fly mode for MainPlayer: keep X (xmm6) and Z (xmm8), override Y with target_y
        a.b(&[0xF3, 0x0F, 0x10, 0x78, 0x04]); // movss xmm7, dword ptr [rax+4]

        for p in to_orig { a.patch_rel32(p); }
        // Exact 16 original bytes at 0x470933:
        //   movss [rbx+0x70], xmm6; movss [rbx+0x74], xmm7; movss [rbx+0x78], xmm8
        a.b(&[
            0xF3, 0x0F, 0x11, 0x73, 0x70,
            0xF3, 0x0F, 0x11, 0x7B, 0x74,
            0xF3, 0x44, 0x0F, 0x11, 0x43, 0x78,
        ]);
        a.jmp_abs(phys_write_addr + 16);
        a.bytes()
    }

    /// TlsSetValue(*tls_index_ptr, ctx_val); func(rcx, edx, 1) — used for AddSpEffect (r8b=1 applies locally) & RemoveSpEffect
    pub fn call_tls_rcx_edx(tls_set: usize, tls_index: usize, ctx_val: usize, rcx: usize, edx: u32, func: usize) -> Vec<u8> {
        let mut a = Asm::new();
        a.sub_rsp(0x28)
            .mov_rax(tls_index).b(&[0x8B, 0x08]) // mov ecx, [rax]
            .mov_rdx(ctx_val)
            .mov_rax(tls_set).call_rax()
            .mov_rcx(rcx)
            .mov_edx_imm(edx)
            .b(&[0x41, 0xB8, 1, 0, 0, 0])        // mov r8d, 1 (bypass net-authority skip in AddSpEffect)
            .mov_rax(func).call_rax()
            .add_rsp(0x28).ret();
        a.bytes()
    }

    /// Hitbox-triggered zero-key auto-deflect trampoline hooked at CSChrDamageModule::CalcGuardAndDamage + 0x215 (0x43a095).
    /// State block at `state_addr`:
    ///   +0x00 u8  enabled (0 = passthrough, 1 = active)
    ///   +0x01 u8  deflect_unblockable (0 = respect [r14+0x160]&1, 1 = deflect unblockables too)
    ///   +0x04 u32 deflect_count (incremented atomically on each triggered deflect)
    pub fn auto_deflect_trampoline(
        state_addr: usize,
        world_chr_man: usize,
        main_player_off: u32,
        add_sp_effect: usize,
        guard_check_addr: usize,
    ) -> Vec<u8> {
        let mut a = Asm::new();
        let mut to_orig = Vec::with_capacity(7);

        // 1. Check enabled flag
        a.mov_rax(state_addr).b(&[0x80, 0x38, 0x00]); // cmp byte ptr [rax], 0
        to_orig.push(a.jcc_rel32([0x0F, 0x84]));      // je orig_path

        // 2. Check defender ([r15 + 0x08]) == MainPlayer (*(*WorldChrMan + main_player_off))
        a.mov_rcx(world_chr_man).b(&[0x48, 0x8B, 0x09]).b(&[0x48, 0x85, 0xC9]);
        to_orig.push(a.jcc_rel32([0x0F, 0x84]));
        a.b(&[0x48, 0x8B, 0x89]).d(main_player_off).b(&[0x48, 0x85, 0xC9]);
        to_orig.push(a.jcc_rel32([0x0F, 0x84]));
        a.b(&[0x49, 0x8B, 0x57, 0x08]).b(&[0x48, 0x39, 0xD1]); // mov rdx,[r15+8]; cmp rcx,rdx
        to_orig.push(a.jcc_rel32([0x0F, 0x85]));               // jne orig_path

        // 3. Must be an attack from another character (ignore env/fall/status/self ticks)
        a.b(&[0x4D, 0x85, 0xE4]); // test r12, r12
        to_orig.push(a.jcc_rel32([0x0F, 0x84]));
        a.b(&[0x49, 0x39, 0xCC]); // cmp r12, rcx
        to_orig.push(a.jcc_rel32([0x0F, 0x84]));

        // 4. Respect unblockable/grab bit [r14+0x160]&1 unless state[1] != 0
        a.b(&[0x80, 0x78, 0x01, 0x00]); // cmp byte ptr [rax+1], 0
        let skip_unblk = a.jcc_rel32([0x0F, 0x85]);
        a.b(&[0x41, 0xF6, 0x86, 0x60, 0x01, 0x00, 0x00, 0x01]); // test byte ptr [r14+0x160], 1
        to_orig.push(a.jcc_rel32([0x0F, 0x85]));
        a.patch_rel32(skip_unblk);

        // 5. Increment deflect counter
        a.b(&[0xF0, 0xFF, 0x40, 0x04]); // lock inc dword ptr [rax+4]

        // 6. Aligned shadow stack (entry rsp % 16 == 0) + save player ptr at [rsp+0x28]
        a.b(&[0x48, 0x83, 0xEC, 0x40])          // sub rsp, 0x40
            .b(&[0x48, 0x89, 0x4C, 0x24, 0x28]); // mov [rsp+0x28], rcx

        // 7. AddSpEffect(player, 707000, 1): applies Just-Guard stateInfo 0x25E + 100% damage cut (1-frame, force local)
        a.mov_edx_imm(707_000)
            .b(&[0x41, 0xB8, 1, 0, 0, 0]) // mov r8d, 1
            .mov_rax(add_sp_effect)
            .call_rax();

        // 8. If [r14+0x274] == -1 (player wasn't holding block), resolve real guard weapon/behavior ID
        a.b(&[0x41, 0x83, 0xBE, 0x74, 0x02, 0x00, 0x00, 0xFF]); // cmp dword ptr [r14+0x274], -1
        let have_gid = a.jcc_rel32([0x0F, 0x85]);
        a.b(&[0x48, 0x8B, 0x4C, 0x24, 0x28])    // mov rcx, [rsp+0x28]
            .b(&[0x48, 0x8B, 0x01])              // mov rax, [rcx]
            .b(&[0xFF, 0x90, 0x68, 0x02, 0, 0])  // call [rax+0x268] (activeHand)
            .b(&[0x41, 0x89, 0xC0])              // mov r8d, eax
            .b(&[0x31, 0xD2])                    // xor edx, edx (guardHand=0 passes vtable[+0x320])
            .b(&[0x45, 0x31, 0xC9])              // xor r9d, r9d
            .b(&[0xC6, 0x44, 0x24, 0x20, 0x00])  // mov byte ptr [rsp+0x20], 0
            .b(&[0x48, 0x8B, 0x4C, 0x24, 0x28])  // mov rcx, [rsp+0x28]
            .b(&[0x48, 0x8B, 0x01])              // mov rax, [rcx]
            .b(&[0xFF, 0x90, 0x28, 0x03, 0, 0])  // call [rax+0x328] (GetGuardWeaponSlot)
            .b(&[0x41, 0x89, 0x86, 0x74, 0x02, 0, 0]); // mov [r14+0x274], eax
        a.patch_rel32(have_gid);

        // 9. Mark guard succeeded, compute guardLevel, zero stamina cost & guard-break flags
        a.b(&[0x41, 0xC6, 0x86, 0xB4, 0x02, 0, 0, 0x01]) // mov byte ptr [r14+0x2b4], 1
            .b(&[0x48, 0x8B, 0x4C, 0x24, 0x28])          // mov rcx, [rsp+0x28]
            .b(&[0x48, 0x8B, 0x01])                      // mov rax, [rcx]
            .b(&[0xFF, 0x90, 0xE0, 0x03, 0, 0])          // call [rax+0x3e0] (GetGuardLevel)
            .b(&[0x41, 0x89, 0x86, 0x68, 0x02, 0, 0])    // mov [r14+0x268], eax
            .b(&[0x41, 0xC7, 0x86, 0x84, 0x02, 0, 0]).d(0) // mov dword ptr [r14+0x284], 0 (0 stamina)
            .b(&[0x41, 0xC6, 0x86, 0xB5, 0x02, 0, 0, 0x00]) // mov byte ptr [r14+0x2b5], 0
            .b(&[0x41, 0xC6, 0x86, 0xB6, 0x02, 0, 0, 0x00]) // mov byte ptr [r14+0x2b6], 0
            .b(&[0x48, 0x83, 0xC4, 0x40]);               // add rsp, 0x40

        // 10. Resume at 0x43a1a3 (JustGuard 0x25E check -> [r14+0x2c2]|=4 -> Guard VFX/SFX -> 100% cut)
        a.jmp_abs(guard_check_addr + 0x10E);

        // Original path when disabled / non-player / ignored hit
        for p in to_orig { a.patch_rel32(p); }
        a.b(&[0x48, 0x8B, 0x45, 0xD0])       // mov rax, [rbp-0x30]
            .b(&[0xF6, 0x40, 0x58, 0x20]);   // test byte ptr [rax+0x58], 0x20
        let skip_guard = a.jcc_rel32([0x0F, 0x84]);
        a.jmp_abs(guard_check_addr + 0x0E);  // -> 0x43a0a3
        a.patch_rel32(skip_guard);
        a.jmp_abs(guard_check_addr + 0x132); // -> 0x43a1c7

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
        let tr = Asm::auto_deflect_trampoline(0x7ff0_0000_2000, 0x7ff7_3c5d_f0a8, 0x174E8, 0x7ff7_38d9_7fd0, 0x7ff7_38e0_a095);
        assert_eq!(tr.len(), 326);
        let rm = Asm::rune_mul_trampoline(0x7ff0_0000_2400, 0x7ff7_38bd_98c0);
        assert!(rm.len() < 0x180);
        let fl = Asm::fly_trampoline(0x7ff0_0000_2600, 0x7ff7_3c5d_f0a8, 0x174E8, 0x7ff7_38e4_0933);
        assert!(fl.len() < 0x180);
        let j = Asm::jmp_abs_14(0x7ff0_0000_2010);
        assert_eq!(&j[..6], &[0xFF, 0x25, 0, 0, 0, 0]);
        println!("DEFLECT ({}B) RUNEMUL ({}B) FLY ({}B)", tr.len(), rm.len(), fl.len());
    }
}
