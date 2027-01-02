use crate::decode;
use crate::error::EmuError;
use crate::decode::{AluOp, BranchOp, LoadOp, StoreOp};
use crate::memory::Memory;

pub struct Cpu {
    pub regs: [u32; 32],
    pub pc: u32,
    pub halted: bool,
    pub exit_code: Option<u32>,
}

impl Cpu {
    pub fn new() -> Cpu {
        Cpu {
            regs: [0; 32],
            pc: 0,
            halted: false,
            exit_code: None,
        }
    }

    pub fn read_reg(&self, i: usize) -> u32 {
        if i == 0 {
            return 0;
        }
        self.regs[i]
    }

    pub fn write_reg(&mut self, i: usize, val: u32) {
        // x0 is hardwired to zero, writes are ignored
        if i != 0 {
            self.regs[i] = val;
        }
    }

    // Runs one OP (0x33) or OP-IMM (0x13) instruction. Other opcodes panic for now.
    pub fn exec_alu(&mut self, inst: u32) {
        let opcode = decode::opcode(inst);
        let rd = decode::rd(inst);
        let funct3 = decode::funct3(inst);
        let funct7 = decode::funct7(inst);
        let a: u32 = self.read_reg(decode::rs1(inst));

        let b: u32 = match opcode {
            0x33 => self.read_reg(decode::rs2(inst)),
            0x13 => decode::imm_i(inst) as u32,
            _ => panic!("not an ALU instruction: {:#x}", inst),
        };
        // for OP, funct7 bit 5 picks sub/sra. For OP-IMM only the shifts use it.
        let alt = funct7 == 0x20;
        // addi has no sub form, so an immediate with those bits set is still add
        let sub_ok = opcode == 0x33 || funct3 == 0x5;
        let op = AluOp::from_funct3(funct3, alt && sub_ok);
        let result: u32 = op.apply(a, b);
        self.write_reg(rd, result);
        self.pc = self.pc.wrapping_add(4);
    }

    // Runs one LOAD (0x03) instruction. Other opcodes panic for now.
    pub fn exec_load(&mut self, inst: u32, mem: &Memory) -> Result<(), EmuError> {
        if decode::opcode(inst) != 0x03 {
            panic!("not a load: {:#x}", inst);
        }
        let rd = decode::rd(inst);
        let base: u32 = self.read_reg(decode::rs1(inst));
        let addr: u32 = base.wrapping_add(decode::imm_i(inst) as u32);

        let funct3 = decode::funct3(inst);
        let op = match LoadOp::from_funct3(funct3) {
            Some(op) => op,
            None => return Err(EmuError::BadFunct3 { kind: "load", funct3 }),
        };
        let val: u32 = match op {
            // lb / lh: cast to the signed type of the same width first, then
            // to i32 so the sign bit gets copied into the upper bits
            LoadOp::Lb => (mem.load8(addr)? as i8) as i32 as u32,
            LoadOp::Lh => (mem.load16(addr)? as i16) as i32 as u32,
            LoadOp::Lw => mem.load32(addr)?,
            // lbu / lhu: plain widening casts from unsigned zero extend
            LoadOp::Lbu => mem.load8(addr)? as u32,
            LoadOp::Lhu => mem.load16(addr)? as u32,
        };
        self.write_reg(rd, val);
        self.pc = self.pc.wrapping_add(4);
        Ok(())
    }

    // Runs one STORE (0x23) instruction.
    pub fn exec_store(&mut self, inst: u32, mem: &mut Memory) -> Result<(), EmuError> {
        if decode::opcode(inst) != 0x23 {
            panic!("not a store: {:#x}", inst);
        }
        let base: u32 = self.read_reg(decode::rs1(inst));
        let addr: u32 = base.wrapping_add(decode::imm_s(inst) as u32);
        let val: u32 = self.read_reg(decode::rs2(inst));

        let funct3 = decode::funct3(inst);
        let op = match StoreOp::from_funct3(funct3) {
            Some(op) => op,
            None => return Err(EmuError::BadFunct3 { kind: "store", funct3 }),
        };
        match op {
            StoreOp::Sb => mem.store8(addr, val as u8)?,
            StoreOp::Sh => mem.store16(addr, val as u16)?,
            StoreOp::Sw => mem.store32(addr, val)?,
        }
        self.pc = self.pc.wrapping_add(4);
        Ok(())
    }

    // Runs one BRANCH (0x63) instruction. The target is pc + imm_b, taken or not.
    pub fn exec_branch(&mut self, inst: u32) -> Result<(), EmuError> {
        if decode::opcode(inst) != 0x63 {
            panic!("not a branch: {:#x}", inst);
        }
        let a: u32 = self.read_reg(decode::rs1(inst));
        let b: u32 = self.read_reg(decode::rs2(inst));

        let funct3 = decode::funct3(inst);
        let op = match BranchOp::from_funct3(funct3) {
            Some(op) => op,
            None => return Err(EmuError::BadFunct3 { kind: "branch", funct3 }),
        };
        let taken: bool = op.taken(a, b);
        if taken {
            self.pc = self.pc.wrapping_add(decode::imm_b(inst) as u32);
        } else {
            self.pc = self.pc.wrapping_add(4);
        }
        Ok(())
    }

    // jal: rd gets the address of the next instruction, then pc jumps by imm_j.
    pub fn exec_jal(&mut self, inst: u32) {
        if decode::opcode(inst) != 0x6f {
            panic!("not a jal: {:#x}", inst);
        }
        let link: u32 = self.pc.wrapping_add(4);
        let target: u32 = self.pc.wrapping_add(decode::imm_j(inst) as u32);
        self.write_reg(decode::rd(inst), link);
        self.pc = target;
    }

    // jalr: read rs1 before writing rd, since they can be the same register.
    // The lowest bit of the target is cleared.
    pub fn exec_jalr(&mut self, inst: u32) {
        if decode::opcode(inst) != 0x67 {
            panic!("not a jalr: {:#x}", inst);
        }
        let base: u32 = self.read_reg(decode::rs1(inst));
        let target: u32 = base.wrapping_add(decode::imm_i(inst) as u32) & !1;
        let link: u32 = self.pc.wrapping_add(4);
        self.write_reg(decode::rd(inst), link);
        self.pc = target;
    }

    // lui (0x37) and auipc (0x17)
    pub fn exec_upper(&mut self, inst: u32) {
        let imm: u32 = decode::imm_u(inst) as u32;
        let val: u32 = match decode::opcode(inst) {
            0x37 => imm,
            0x17 => self.pc.wrapping_add(imm),
            _ => panic!("not lui or auipc: {:#x}", inst),
        };
        self.write_reg(decode::rd(inst), val);
        self.pc = self.pc.wrapping_add(4);
    }

    // Fetches the word at pc and runs it. A misaligned pc or an opcode with
    // no exec_ function gives an Err, and so do the load/store/branch/system execs.
    // alu, jal, jalr and upper still panic. A fetch or load/store outside memory
    // is an Err too.
    pub fn step(&mut self, mem: &mut Memory) -> Result<(), EmuError> {
        if self.pc % 4 != 0 {
            return Err(EmuError::MisalignedPc(self.pc));
        }
        let inst: u32 = mem.load32(self.pc)?;
        match decode::opcode(inst) {
            0x33 | 0x13 => self.exec_alu(inst),
            0x03 => self.exec_load(inst, mem)?,
            0x23 => self.exec_store(inst, mem)?,
            0x63 => self.exec_branch(inst)?,
            0x6f => self.exec_jal(inst),
            0x67 => self.exec_jalr(inst),
            0x37 | 0x17 => self.exec_upper(inst),
            0x73 => self.exec_system(inst)?,
            0x0f => self.pc = self.pc.wrapping_add(4), // fence does nothing here
            op => return Err(EmuError::UnknownOpcode { opcode: op, pc: self.pc }),
        }
        Ok(())
    }

    // Steps until the cpu halts or max_steps instructions have run.
    // Returns how many instructions ran.
    pub fn run(&mut self, mem: &mut Memory, max_steps: u64) -> Result<u64, EmuError> {
        let mut steps: u64 = 0;
        while !self.halted && steps < max_steps {
            self.step(mem)?;
            steps += 1;
        }
        Ok(steps)
    }

    // ecall and ebreak (opcode 0x73). Only the two exact words are accepted.
    // ecall with a7 == 93 halts and keeps a0 as the exit code, ebreak halts
    // with no exit code. pc stays on the instruction that halted.
    pub fn exec_system(&mut self, inst: u32) -> Result<(), EmuError> {
        if self.halted {
            return Err(EmuError::AlreadyHalted);
        }
        match inst {
            0x0000_0073 => {
                let num: u32 = self.read_reg(17);
                if num != 93 {
                    return Err(EmuError::UnsupportedEcall(num));
                }
                self.exit_code = Some(self.read_reg(10));
                self.halted = true;
            }
            0x0010_0073 => {
                self.exit_code = None;
                self.halted = true;
            }
            _ => return Err(EmuError::NotEcallOrEbreak(inst)),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_zeroed() {
        let cpu = Cpu::new();
        assert_eq!(cpu.pc, 0);
        for i in 0..32 {
            assert_eq!(cpu.read_reg(i), 0);
        }
    }

    #[test]
    fn write_then_read() {
        let mut cpu = Cpu::new();
        cpu.write_reg(5, 0xdead_beef);
        assert_eq!(cpu.read_reg(5), 0xdead_beef);
    }

    #[test]
    fn x0_ignores_writes() {
        let mut cpu = Cpu::new();
        cpu.write_reg(0, 123);
        assert_eq!(cpu.read_reg(0), 0);
    }

    #[test]
    fn x31_is_last_register() {
        let mut cpu = Cpu::new();
        cpu.write_reg(31, u32::MAX);
        assert_eq!(cpu.read_reg(31), u32::MAX);
        assert_eq!(cpu.read_reg(30), 0);
    }

    #[test]
    #[should_panic]
    fn reg_index_out_of_range_panics() {
        let cpu = Cpu::new();
        cpu.read_reg(32);
    }

    // encoders so the tests don't need hand-assembled hex
    fn r_type(f7: u32, rs2: u32, rs1: u32, f3: u32, rd: u32) -> u32 {
        (f7 << 25) | (rs2 << 20) | (rs1 << 15) | (f3 << 12) | (rd << 7) | 0x33
    }

    fn i_type(imm: i32, rs1: u32, f3: u32, rd: u32) -> u32 {
        (((imm as u32) & 0xfff) << 20) | (rs1 << 15) | (f3 << 12) | (rd << 7) | 0x13
    }

    fn run_r(f7: u32, f3: u32, a: u32, b: u32) -> u32 {
        let mut cpu = Cpu::new();
        cpu.write_reg(1, a);
        cpu.write_reg(2, b);
        cpu.exec_alu(r_type(f7, 2, 1, f3, 3));
        cpu.read_reg(3)
    }

    fn run_i(imm: i32, f3: u32, a: u32) -> u32 {
        let mut cpu = Cpu::new();
        cpu.write_reg(1, a);
        cpu.exec_alu(i_type(imm, 1, f3, 3));
        cpu.read_reg(3)
    }

    #[test]
    fn add_wraps() {
        assert_eq!(run_r(0, 0, u32::MAX, 1), 0);
        assert_eq!(run_r(0, 0, 0x7fff_ffff, 1), 0x8000_0000);
    }

    #[test]
    fn sub_wraps() {
        assert_eq!(run_r(0x20, 0, 0, 1), 0xffff_ffff);
        assert_eq!(run_r(0x20, 0, 10, 3), 7);
    }

    #[test]
    fn logic_ops() {
        assert_eq!(run_r(0, 4, 0b1100, 0b1010), 0b0110);
        assert_eq!(run_r(0, 6, 0b1100, 0b1010), 0b1110);
        assert_eq!(run_r(0, 7, 0b1100, 0b1010), 0b1000);
    }

    #[test]
    fn sll_masks_shift_amount() {
        assert_eq!(run_r(0, 1, 1, 4), 16);
        // 33 & 0x1f == 1
        assert_eq!(run_r(0, 1, 1, 33), 2);
    }

    #[test]
    fn srl_vs_sra() {
        assert_eq!(run_r(0, 5, 0x8000_0000, 31), 1);
        assert_eq!(run_r(0x20, 5, 0x8000_0000, 31), 0xffff_ffff);
        assert_eq!(run_r(0x20, 5, 0x4000_0000, 30), 1);
        assert_eq!(run_r(0, 5, 0x8000_0000, 32), 0x8000_0000);
    }

    #[test]
    fn slt_signed_sltu_unsigned() {
        // -1 < 1 signed, but 0xffffffff > 1 unsigned
        assert_eq!(run_r(0, 2, 0xffff_ffff, 1), 1);
        assert_eq!(run_r(0, 3, 0xffff_ffff, 1), 0);
        assert_eq!(run_r(0, 3, 1, 0xffff_ffff), 1);
        assert_eq!(run_r(0, 2, 5, 5), 0);
    }

    #[test]
    fn addi_sign_extends_immediate() {
        assert_eq!(run_i(-1, 0, 0), 0xffff_ffff);
        assert_eq!(run_i(-1, 0, 1), 0);
        assert_eq!(run_i(2047, 0, 1), 2048);
    }

    #[test]
    fn addi_with_funct7_bit_pattern_is_still_add() {
        // imm 0x400 puts 0x20 in the funct7 field, but addi has no sub form
        assert_eq!(run_i(0x400, 0, 5), 0x405);
    }

    #[test]
    fn slti_and_sltiu() {
        assert_eq!(run_i(0, 2, 0xffff_ffff), 1);
        assert_eq!(run_i(-1, 2, 0), 0);
        // sltiu sign extends the immediate, then compares unsigned
        assert_eq!(run_i(-1, 3, 5), 1);
        assert_eq!(run_i(1, 3, 0), 1);
        // sltiu rd, rs, 1 is the seqz idiom
        assert_eq!(run_i(1, 3, 7), 0);
    }

    #[test]
    fn immediate_logic_ops() {
        assert_eq!(run_i(-1, 4, 0xf0f0_f0f0), 0x0f0f_0f0f);
        assert_eq!(run_i(0xff, 6, 0x100), 0x1ff);
        assert_eq!(run_i(-1, 7, 0x1234), 0x1234);
    }

    #[test]
    fn immediate_shifts() {
        assert_eq!(run_i(3, 1, 1), 8);
        assert_eq!(run_i(4, 5, 0x100), 0x10);
        // srai: funct7 0x20 is in the top bits of the immediate
        assert_eq!(run_i((0x20 << 5) | 4, 5, 0x8000_0000), 0xf800_0000);
    }

    #[test]
    fn writing_x0_does_nothing() {
        let mut cpu = Cpu::new();
        cpu.write_reg(1, 5);
        cpu.exec_alu(i_type(10, 1, 0, 0));
        assert_eq!(cpu.read_reg(0), 0);
    }

    #[test]
    fn alu_advances_pc() {
        let mut cpu = Cpu::new();
        cpu.pc = 0xffff_fffc;
        cpu.exec_alu(i_type(1, 0, 0, 1));
        assert_eq!(cpu.pc, 0);
    }

    #[test]
    fn rd_can_equal_rs1() {
        let mut cpu = Cpu::new();
        cpu.write_reg(4, 10);
        cpu.exec_alu(r_type(0, 4, 4, 0, 4));
        assert_eq!(cpu.read_reg(4), 20);
    }

    #[test]
    #[should_panic]
    fn non_alu_opcode_panics() {
        let mut cpu = Cpu::new();
        cpu.exec_alu(0x0000_0003);
    }

    fn load_inst(imm: i32, rs1: u32, f3: u32, rd: u32) -> u32 {
        (((imm as u32) & 0xfff) << 20) | (rs1 << 15) | (f3 << 12) | (rd << 7) | 0x03
    }

    fn store_inst(imm: i32, rs2: u32, rs1: u32, f3: u32) -> u32 {
        let imm = imm as u32;
        (((imm >> 5) & 0x7f) << 25)
            | (rs2 << 20)
            | (rs1 << 15)
            | (f3 << 12)
            | ((imm & 0x1f) << 7)
            | 0x23
    }

    #[test]
    fn lw_loads_word() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(32);
        mem.store32(8, 0x8000_0001).unwrap();
        cpu.write_reg(1, 4);
        cpu.exec_load(load_inst(4, 1, 2, 5), &mem).unwrap();
        assert_eq!(cpu.read_reg(5), 0x8000_0001);
        assert_eq!(cpu.pc, 4);
    }

    #[test]
    fn lb_sign_extends_lbu_zero_extends() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        mem.store8(3, 0x80).unwrap();
        cpu.exec_load(load_inst(3, 0, 0, 1), &mem).unwrap();
        assert_eq!(cpu.read_reg(1), 0xffff_ff80);
        cpu.exec_load(load_inst(3, 0, 4, 2), &mem).unwrap();
        assert_eq!(cpu.read_reg(2), 0x80);
        // positive byte stays positive
        mem.store8(4, 0x7f).unwrap();
        cpu.exec_load(load_inst(4, 0, 0, 3), &mem).unwrap();
        assert_eq!(cpu.read_reg(3), 0x7f);
    }

    #[test]
    fn lh_sign_extends_lhu_zero_extends() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        mem.store16(2, 0x8001).unwrap();
        cpu.exec_load(load_inst(2, 0, 1, 1), &mem).unwrap();
        assert_eq!(cpu.read_reg(1), 0xffff_8001);
        cpu.exec_load(load_inst(2, 0, 5, 2), &mem).unwrap();
        assert_eq!(cpu.read_reg(2), 0x8001);
    }

    #[test]
    fn load_negative_offset() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        mem.store32(4, 77).unwrap();
        cpu.write_reg(1, 8);
        cpu.exec_load(load_inst(-4, 1, 2, 2), &mem).unwrap();
        assert_eq!(cpu.read_reg(2), 77);
    }

    #[test]
    fn load_address_wraps_around_32_bits() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        mem.store32(0, 9).unwrap();
        // base 0xffff_fffc + 4 wraps to 0
        cpu.write_reg(1, 0xffff_fffc);
        cpu.exec_load(load_inst(4, 1, 2, 2), &mem).unwrap();
        assert_eq!(cpu.read_reg(2), 9);
    }

    #[test]
    fn load_into_x0_is_discarded() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(8);
        mem.store32(0, 5).unwrap();
        cpu.exec_load(load_inst(0, 0, 2, 0), &mem).unwrap();
        assert_eq!(cpu.read_reg(0), 0);
        assert_eq!(cpu.pc, 4);
    }

    #[test]
    fn misaligned_lw_still_works() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        mem.store32(1, 0xa1b2_c3d4).unwrap();
        cpu.exec_load(load_inst(1, 0, 2, 1), &mem).unwrap();
        assert_eq!(cpu.read_reg(1), 0xa1b2_c3d4);
    }

    #[test]
    fn sw_sh_sb_store_low_bits() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(32);
        cpu.write_reg(1, 0x1122_3344);
        cpu.write_reg(2, 8);
        cpu.exec_store(store_inst(0, 1, 2, 2), &mut mem).unwrap();
        assert_eq!(mem.load32(8).unwrap(), 0x1122_3344);
        cpu.exec_store(store_inst(4, 1, 2, 1), &mut mem).unwrap();
        assert_eq!(mem.load32(12).unwrap(), 0x3344);
        cpu.exec_store(store_inst(8, 1, 2, 0), &mut mem).unwrap();
        assert_eq!(mem.load32(16).unwrap(), 0x44);
        assert_eq!(cpu.pc, 12);
    }

    #[test]
    fn store_negative_offset_and_split_immediate() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(64);
        cpu.write_reg(1, 0xab);
        cpu.write_reg(2, 40);
        // -20 has bits in both halves of the S-type immediate
        cpu.exec_store(store_inst(-20, 1, 2, 0), &mut mem).unwrap();
        assert_eq!(mem.load8(20).unwrap(), 0xab);
        // 33 = 0b100001, so imm[11:5] = 1 and imm[4:0] = 1
        cpu.exec_store(store_inst(33, 1, 0, 0), &mut mem).unwrap();
        assert_eq!(mem.load8(33).unwrap(), 0xab);
    }

    #[test]
    fn store_then_load_round_trip() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        cpu.write_reg(1, 0xdead_beef);
        cpu.exec_store(store_inst(4, 1, 0, 2), &mut mem).unwrap();
        cpu.exec_load(load_inst(4, 0, 2, 2), &mem).unwrap();
        assert_eq!(cpu.read_reg(2), 0xdead_beef);
        // lb of the low byte sign extends 0xef
        cpu.exec_load(load_inst(4, 0, 0, 3), &mem).unwrap();
        assert_eq!(cpu.read_reg(3), 0xffff_ffef);
    }

    #[test]
    fn store_does_not_write_registers() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        cpu.write_reg(1, 5);
        cpu.exec_store(store_inst(0, 1, 0, 2), &mut mem).unwrap();
        assert_eq!(cpu.read_reg(1), 5);
        assert_eq!(cpu.read_reg(0), 0);
    }

    #[test]
    fn bad_load_funct3_is_an_error() {
        let mut cpu = Cpu::new();
        let mem = Memory::new(8);
        let err = cpu.exec_load(load_inst(0, 0, 3, 1), &mem);
        assert_eq!(err, Err(EmuError::BadFunct3 { kind: "load", funct3: 3 }));
        // nothing changed
        assert_eq!(cpu.pc, 0);
    }

    #[test]
    fn bad_store_funct3_is_an_error() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(8);
        let err = cpu.exec_store(store_inst(0, 0, 0, 3), &mut mem);
        assert_eq!(err, Err(EmuError::BadFunct3 { kind: "store", funct3: 3 }));
        assert_eq!(cpu.pc, 0);
    }

    #[test]
    #[should_panic]
    fn load_past_end_of_memory_panics() {
        let mut cpu = Cpu::new();
        let mem = Memory::new(8);
        cpu.exec_load(load_inst(8, 0, 2, 1), &mem).unwrap();
    }

    fn b_inst(imm: i32, rs2: u32, rs1: u32, f3: u32) -> u32 {
        let imm = imm as u32;
        (((imm >> 12) & 1) << 31)
            | (((imm >> 5) & 0x3f) << 25)
            | (rs2 << 20)
            | (rs1 << 15)
            | (f3 << 12)
            | (((imm >> 1) & 0xf) << 8)
            | (((imm >> 11) & 1) << 7)
            | 0x63
    }

    fn j_inst(imm: i32, rd: u32) -> u32 {
        let imm = imm as u32;
        (((imm >> 20) & 1) << 31)
            | (((imm >> 1) & 0x3ff) << 21)
            | (((imm >> 11) & 1) << 20)
            | (((imm >> 12) & 0xff) << 12)
            | (rd << 7)
            | 0x6f
    }

    // runs a branch with x1 = a, x2 = b starting at pc 100, returns the new pc
    fn run_branch(f3: u32, a: u32, b: u32, imm: i32) -> u32 {
        let mut cpu = Cpu::new();
        cpu.pc = 100;
        cpu.write_reg(1, a);
        cpu.write_reg(2, b);
        cpu.exec_branch(b_inst(imm, 2, 1, f3)).unwrap();
        cpu.pc
    }

    #[test]
    fn beq_and_bne() {
        assert_eq!(run_branch(0, 5, 5, 16), 116);
        assert_eq!(run_branch(0, 5, 6, 16), 104);
        assert_eq!(run_branch(1, 5, 6, 16), 116);
        assert_eq!(run_branch(1, 5, 5, 16), 104);
    }

    #[test]
    fn blt_bge_are_signed() {
        // -1 < 1 signed
        assert_eq!(run_branch(4, 0xffff_ffff, 1, 8), 108);
        assert_eq!(run_branch(5, 0xffff_ffff, 1, 8), 104);
        assert_eq!(run_branch(5, 1, 1, 8), 108);
        assert_eq!(run_branch(4, 1, 1, 8), 104);
    }

    #[test]
    fn bltu_bgeu_are_unsigned() {
        // 0xffffffff is the biggest unsigned value
        assert_eq!(run_branch(6, 0xffff_ffff, 1, 8), 104);
        assert_eq!(run_branch(6, 1, 0xffff_ffff, 8), 108);
        assert_eq!(run_branch(7, 0xffff_ffff, 1, 8), 108);
        assert_eq!(run_branch(7, 1, 1, 8), 108);
    }

    #[test]
    fn branch_backwards() {
        assert_eq!(run_branch(0, 0, 0, -20), 80);
        assert_eq!(run_branch(0, 0, 0, -4096), 100u32.wrapping_sub(4096));
    }

    #[test]
    fn branch_wraps_pc() {
        let mut cpu = Cpu::new();
        cpu.pc = 0xffff_fffc;
        cpu.exec_branch(b_inst(8, 0, 0, 0)).unwrap();
        assert_eq!(cpu.pc, 4);
    }

    #[test]
    fn bad_branch_funct3_is_an_error() {
        let mut cpu = Cpu::new();
        let err = cpu.exec_branch(b_inst(8, 0, 0, 2));
        assert_eq!(err, Err(EmuError::BadFunct3 { kind: "branch", funct3: 2 }));
        assert_eq!(cpu.pc, 0);
        let err = cpu.exec_branch(b_inst(8, 0, 0, 3));
        assert_eq!(err, Err(EmuError::BadFunct3 { kind: "branch", funct3: 3 }));
    }

    #[test]
    fn jal_links_and_jumps() {
        let mut cpu = Cpu::new();
        cpu.pc = 0x100;
        cpu.exec_jal(j_inst(0x40, 1));
        assert_eq!(cpu.read_reg(1), 0x104);
        assert_eq!(cpu.pc, 0x140);
    }

    #[test]
    fn jal_backwards_and_x0() {
        let mut cpu = Cpu::new();
        cpu.pc = 0x100;
        // j -8, no link kept
        cpu.exec_jal(j_inst(-8, 0));
        assert_eq!(cpu.read_reg(0), 0);
        assert_eq!(cpu.pc, 0xf8);
    }

    #[test]
    fn jal_largest_offsets() {
        let mut cpu = Cpu::new();
        cpu.pc = 0x0020_0000;
        cpu.exec_jal(j_inst(-(1 << 20), 1));
        assert_eq!(cpu.pc, 0x0010_0000);
    }

    #[test]
    fn jalr_clears_low_bit() {
        let mut cpu = Cpu::new();
        cpu.pc = 0x20;
        cpu.write_reg(5, 0x1001);
        cpu.exec_jalr(load_inst(2, 5, 0, 1) & !0x7f | 0x67);
        assert_eq!(cpu.pc, 0x1002);
        assert_eq!(cpu.read_reg(1), 0x24);
    }

    #[test]
    fn jalr_same_register_for_rd_and_rs1() {
        let mut cpu = Cpu::new();
        cpu.pc = 0x20;
        cpu.write_reg(1, 0x500);
        // jalr x1, 0(x1): target must use the old x1
        cpu.exec_jalr(load_inst(0, 1, 0, 1) & !0x7f | 0x67);
        assert_eq!(cpu.pc, 0x500);
        assert_eq!(cpu.read_reg(1), 0x24);
    }

    #[test]
    fn jalr_negative_offset_wraps() {
        let mut cpu = Cpu::new();
        cpu.write_reg(5, 0);
        // ret-like jump to -4 wraps to the top of the address space
        cpu.exec_jalr(load_inst(-4, 5, 0, 0) & !0x7f | 0x67);
        assert_eq!(cpu.pc, 0xffff_fffc);
    }

    #[test]
    fn lui_loads_upper_bits() {
        let mut cpu = Cpu::new();
        cpu.pc = 8;
        cpu.exec_upper(0x1234_50b7); // lui x1, 0x12345
        assert_eq!(cpu.read_reg(1), 0x1234_5000);
        assert_eq!(cpu.pc, 12);
        cpu.exec_upper(0xfffff137); // lui x2, 0xfffff
        assert_eq!(cpu.read_reg(2), 0xffff_f000);
    }

    #[test]
    fn auipc_adds_to_pc() {
        let mut cpu = Cpu::new();
        cpu.pc = 0x100;
        cpu.exec_upper(0x0000_1117); // auipc x2, 1
        assert_eq!(cpu.read_reg(2), 0x1100);
        // wraps past 2^32
        cpu.pc = 0x2000;
        cpu.exec_upper(0xfffff197); // auipc x3, 0xfffff
        assert_eq!(cpu.read_reg(3), 0x1000);
    }

    #[test]
    fn lui_to_x0_is_ignored() {
        let mut cpu = Cpu::new();
        cpu.exec_upper(0x0000_1037); // lui x0, 1
        assert_eq!(cpu.read_reg(0), 0);
    }

    #[test]
    #[should_panic]
    fn exec_upper_wrong_opcode_panics() {
        let mut cpu = Cpu::new();
        cpu.exec_upper(0x0000_0013);
    }

    #[test]
    fn ecall_exit_halts_with_a0() {
        let mut cpu = Cpu::new();
        cpu.pc = 0x40;
        cpu.write_reg(17, 93);
        cpu.write_reg(10, 7);
        cpu.exec_system(0x0000_0073).unwrap();
        assert!(cpu.halted);
        assert_eq!(cpu.exit_code, Some(7));
        assert_eq!(cpu.pc, 0x40);
    }

    #[test]
    fn ecall_keeps_full_32_bit_exit_code() {
        let mut cpu = Cpu::new();
        cpu.write_reg(17, 93);
        cpu.write_reg(10, 0xffff_ffff);
        cpu.exec_system(0x0000_0073).unwrap();
        assert_eq!(cpu.exit_code, Some(0xffff_ffff));
    }

    #[test]
    fn ebreak_halts_without_exit_code() {
        let mut cpu = Cpu::new();
        cpu.pc = 8;
        cpu.write_reg(10, 5);
        cpu.exec_system(0x0010_0073).unwrap();
        assert!(cpu.halted);
        assert_eq!(cpu.exit_code, None);
        assert_eq!(cpu.pc, 8);
    }

    #[test]
    fn new_cpu_is_not_halted() {
        let cpu = Cpu::new();
        assert!(!cpu.halted);
        assert_eq!(cpu.exit_code, None);
    }

    #[test]
    fn ecall_with_other_syscall_number_is_an_error() {
        let mut cpu = Cpu::new();
        cpu.write_reg(17, 64);
        assert_eq!(
            cpu.exec_system(0x0000_0073),
            Err(EmuError::UnsupportedEcall(64))
        );
        assert!(!cpu.halted);
    }

    #[test]
    fn ecall_with_a7_zero_is_an_error() {
        let mut cpu = Cpu::new();
        assert_eq!(
            cpu.exec_system(0x0000_0073),
            Err(EmuError::UnsupportedEcall(0))
        );
    }

    #[test]
    fn system_with_nonzero_rd_is_an_error() {
        let mut cpu = Cpu::new();
        cpu.write_reg(17, 93);
        // ecall with rd = x1
        assert_eq!(
            cpu.exec_system(0x0000_00f3),
            Err(EmuError::NotEcallOrEbreak(0x0000_00f3))
        );
        assert!(!cpu.halted);
    }

    #[test]
    fn csr_instruction_is_an_error() {
        let mut cpu = Cpu::new();
        assert_eq!(
            cpu.exec_system(0x3400_2573),
            Err(EmuError::NotEcallOrEbreak(0x3400_2573))
        );
    }

    #[test]
    fn running_system_instruction_when_halted_is_an_error() {
        let mut cpu = Cpu::new();
        cpu.exec_system(0x0010_0073).unwrap();
        assert_eq!(cpu.exec_system(0x0010_0073), Err(EmuError::AlreadyHalted));
        // ecall is refused too, and a0 / exit code are left alone
        assert_eq!(cpu.exec_system(0x0000_0073), Err(EmuError::AlreadyHalted));
        assert_eq!(cpu.exit_code, None);
    }

    #[test]
    fn step_passes_ecall_error_up() {
        let mut cpu = Cpu::new();
        let mut mem = program(&[0x0000_0073]); // a7 is 0
        assert_eq!(cpu.step(&mut mem), Err(EmuError::UnsupportedEcall(0)));
        assert_eq!(cpu.pc, 0);
    }

    fn program(words: &[u32]) -> Memory {
        let mut mem = Memory::new(256);
        let mut bytes: Vec<u8> = Vec::new();
        for w in words {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        mem.load_bytes(0, &bytes);
        mem
    }

    #[test]
    fn run_counts_down_and_exits() {
        // addi a0, x0, 3 ; addi a0, a0, -1 ; bne a0, x0, -4 ; addi a7, x0, 93 ; ecall
        let mut mem = program(&[0x00300513, 0xfff50513, 0xfe051ee3, 0x05d00893, 0x00000073]);
        let mut cpu = Cpu::new();
        let steps = cpu.run(&mut mem, 100).unwrap();
        assert!(cpu.halted);
        assert_eq!(cpu.exit_code, Some(0));
        assert_eq!(steps, 1 + 3 * 2 + 2);
        assert_eq!(cpu.pc, 16);
    }

    #[test]
    fn run_stops_at_max_steps() {
        // jal x0, 0 loops forever
        let mut mem = program(&[0x0000006f]);
        let mut cpu = Cpu::new();
        assert_eq!(cpu.run(&mut mem, 10), Ok(10));
        assert!(!cpu.halted);
    }

    #[test]
    fn step_handles_fence_and_x0_write() {
        // fence ; addi x0, x0, 5
        let mut mem = program(&[0x0ff0000f, 0x00500013]);
        let mut cpu = Cpu::new();
        cpu.step(&mut mem).unwrap();
        assert_eq!(cpu.pc, 4);
        cpu.step(&mut mem).unwrap();
        assert_eq!(cpu.pc, 8);
        assert_eq!(cpu.read_reg(0), 0);
    }

    #[test]
    fn step_runs_store_then_load() {
        // addi x1, x0, -2 ; sw x1, 100(x0) ; lw x2, 100(x0)
        let mut mem = program(&[0xffe00093, 0x06102223, 0x06402103]);
        let mut cpu = Cpu::new();
        cpu.run(&mut mem, 3).unwrap();
        assert_eq!(cpu.read_reg(2), 0xffff_fffe);
    }

    #[test]
    fn step_misaligned_pc_is_an_error() {
        let mut mem = program(&[0x00000013, 0x00000013]);
        let mut cpu = Cpu::new();
        cpu.pc = 2;
        assert_eq!(cpu.step(&mut mem), Err(EmuError::MisalignedPc(2)));
        assert_eq!(cpu.pc, 2);
    }

    #[test]
    fn step_unknown_opcode_is_an_error() {
        let mut mem = program(&[0x0000007f]);
        let mut cpu = Cpu::new();
        let err = cpu.step(&mut mem);
        assert_eq!(err, Err(EmuError::UnknownOpcode { opcode: 0x7f, pc: 0 }));
    }

    #[test]
    fn run_passes_the_error_up() {
        // addi x1, x0, 1 ; then a word with opcode 0x7f
        let mut mem = program(&[0x00100093, 0x0000007f]);
        let mut cpu = Cpu::new();
        let err = cpu.run(&mut mem, 10);
        assert_eq!(err, Err(EmuError::UnknownOpcode { opcode: 0x7f, pc: 4 }));
        // the first instruction did run
        assert_eq!(cpu.read_reg(1), 1);
    }

    #[test]
    fn error_messages_read_like_the_old_panics() {
        assert_eq!(EmuError::MisalignedPc(2).to_string(), "misaligned pc 0x2");
        let e = EmuError::BadFunct3 { kind: "load", funct3: 3 };
        assert_eq!(e.to_string(), "bad load funct3 3");
    }

    #[test]
    fn load_outside_memory_is_an_error() {
        let mut cpu = Cpu::new();
        let mem = Memory::new(16);
        cpu.write_reg(1, 14);
        // lw at 14 runs off the end, lh at 14 fits
        let err = cpu.exec_load(load_inst(0, 1, 2, 5), &mem);
        assert_eq!(err, Err(EmuError::OutOfBounds(14)));
        assert_eq!(cpu.pc, 0);
        assert_eq!(cpu.read_reg(5), 0);
        cpu.exec_load(load_inst(0, 1, 1, 5), &mem).unwrap();
        assert_eq!(cpu.pc, 4);
    }

    #[test]
    fn load_address_wraps_then_fails_the_bounds_check() {
        let mut cpu = Cpu::new();
        let mem = Memory::new(16);
        // x1 = 0, imm = -1 -> address 0xffff_ffff
        let err = cpu.exec_load(load_inst(-1, 0, 0, 5), &mem);
        assert_eq!(err, Err(EmuError::OutOfBounds(0xffff_ffff)));
    }

    #[test]
    fn store_outside_memory_is_an_error() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        cpu.write_reg(1, 16);
        cpu.write_reg(2, 0xdead_beef);
        let err = cpu.exec_store(store_inst(0, 2, 1, 0), &mut mem);
        assert_eq!(err, Err(EmuError::OutOfBounds(16)));
        assert_eq!(cpu.pc, 0);
        // sw with the last byte hanging over the end writes nothing
        cpu.write_reg(1, 13);
        let err = cpu.exec_store(store_inst(0, 2, 1, 2), &mut mem);
        assert_eq!(err, Err(EmuError::OutOfBounds(13)));
        assert_eq!(mem.load32(12).unwrap(), 0);
    }

    #[test]
    fn step_fetch_outside_memory_is_an_error() {
        let mut mem = Memory::new(8);
        let mut cpu = Cpu::new();
        cpu.pc = 8;
        assert_eq!(cpu.step(&mut mem), Err(EmuError::OutOfBounds(8)));
        assert_eq!(cpu.pc, 8);
    }

    #[test]
    fn out_of_bounds_message() {
        assert_eq!(
            EmuError::OutOfBounds(0x100000).to_string(),
            "address 0x100000 is outside memory"
        );
    }
}
