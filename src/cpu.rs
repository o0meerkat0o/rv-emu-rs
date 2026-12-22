use crate::decode;
use crate::memory::Memory;

pub struct Cpu {
    pub regs: [u32; 32],
    pub pc: u32,
}

impl Cpu {
    pub fn new() -> Cpu {
        Cpu { regs: [0; 32], pc: 0 }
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
        let shamt = b & 0x1f;

        let result: u32 = match funct3 {
            0x0 => {
                if opcode == 0x33 && alt {
                    a.wrapping_sub(b)
                } else {
                    a.wrapping_add(b)
                }
            }
            0x1 => a << shamt,
            0x2 => {
                if (a as i32) < (b as i32) {
                    1
                } else {
                    0
                }
            }
            0x3 => {
                if a < b {
                    1
                } else {
                    0
                }
            }
            0x4 => a ^ b,
            0x5 => {
                if alt {
                    ((a as i32) >> shamt) as u32
                } else {
                    a >> shamt
                }
            }
            0x6 => a | b,
            0x7 => a & b,
            _ => panic!("bad funct3 {}", funct3),
        };
        self.write_reg(rd, result);
        self.pc = self.pc.wrapping_add(4);
    }

    // Runs one LOAD (0x03) instruction. Other opcodes panic for now.
    pub fn exec_load(&mut self, inst: u32, mem: &Memory) {
        if decode::opcode(inst) != 0x03 {
            panic!("not a load: {:#x}", inst);
        }
        let rd = decode::rd(inst);
        let base: u32 = self.read_reg(decode::rs1(inst));
        let addr: u32 = base.wrapping_add(decode::imm_i(inst) as u32);

        let val: u32 = match decode::funct3(inst) {
            // lb / lh: cast to the signed type of the same width first, then
            // to i32 so the sign bit gets copied into the upper bits
            0x0 => (mem.load8(addr) as i8) as i32 as u32,
            0x1 => (mem.load16(addr) as i16) as i32 as u32,
            0x2 => mem.load32(addr),
            // lbu / lhu: plain widening casts from unsigned zero extend
            0x4 => mem.load8(addr) as u32,
            0x5 => mem.load16(addr) as u32,
            f => panic!("bad load funct3 {}", f),
        };
        self.write_reg(rd, val);
        self.pc = self.pc.wrapping_add(4);
    }

    // Runs one STORE (0x23) instruction.
    pub fn exec_store(&mut self, inst: u32, mem: &mut Memory) {
        if decode::opcode(inst) != 0x23 {
            panic!("not a store: {:#x}", inst);
        }
        let base: u32 = self.read_reg(decode::rs1(inst));
        let addr: u32 = base.wrapping_add(decode::imm_s(inst) as u32);
        let val: u32 = self.read_reg(decode::rs2(inst));

        match decode::funct3(inst) {
            0x0 => mem.store8(addr, val as u8),
            0x1 => mem.store16(addr, val as u16),
            0x2 => mem.store32(addr, val),
            f => panic!("bad store funct3 {}", f),
        }
        self.pc = self.pc.wrapping_add(4);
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
        mem.store32(8, 0x8000_0001);
        cpu.write_reg(1, 4);
        cpu.exec_load(load_inst(4, 1, 2, 5), &mem);
        assert_eq!(cpu.read_reg(5), 0x8000_0001);
        assert_eq!(cpu.pc, 4);
    }

    #[test]
    fn lb_sign_extends_lbu_zero_extends() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        mem.store8(3, 0x80);
        cpu.exec_load(load_inst(3, 0, 0, 1), &mem);
        assert_eq!(cpu.read_reg(1), 0xffff_ff80);
        cpu.exec_load(load_inst(3, 0, 4, 2), &mem);
        assert_eq!(cpu.read_reg(2), 0x80);
        // positive byte stays positive
        mem.store8(4, 0x7f);
        cpu.exec_load(load_inst(4, 0, 0, 3), &mem);
        assert_eq!(cpu.read_reg(3), 0x7f);
    }

    #[test]
    fn lh_sign_extends_lhu_zero_extends() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        mem.store16(2, 0x8001);
        cpu.exec_load(load_inst(2, 0, 1, 1), &mem);
        assert_eq!(cpu.read_reg(1), 0xffff_8001);
        cpu.exec_load(load_inst(2, 0, 5, 2), &mem);
        assert_eq!(cpu.read_reg(2), 0x8001);
    }

    #[test]
    fn load_negative_offset() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        mem.store32(4, 77);
        cpu.write_reg(1, 8);
        cpu.exec_load(load_inst(-4, 1, 2, 2), &mem);
        assert_eq!(cpu.read_reg(2), 77);
    }

    #[test]
    fn load_address_wraps_around_32_bits() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        mem.store32(0, 9);
        // base 0xffff_fffc + 4 wraps to 0
        cpu.write_reg(1, 0xffff_fffc);
        cpu.exec_load(load_inst(4, 1, 2, 2), &mem);
        assert_eq!(cpu.read_reg(2), 9);
    }

    #[test]
    fn load_into_x0_is_discarded() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(8);
        mem.store32(0, 5);
        cpu.exec_load(load_inst(0, 0, 2, 0), &mem);
        assert_eq!(cpu.read_reg(0), 0);
        assert_eq!(cpu.pc, 4);
    }

    #[test]
    fn misaligned_lw_still_works() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        mem.store32(1, 0xa1b2_c3d4);
        cpu.exec_load(load_inst(1, 0, 2, 1), &mem);
        assert_eq!(cpu.read_reg(1), 0xa1b2_c3d4);
    }

    #[test]
    fn sw_sh_sb_store_low_bits() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(32);
        cpu.write_reg(1, 0x1122_3344);
        cpu.write_reg(2, 8);
        cpu.exec_store(store_inst(0, 1, 2, 2), &mut mem);
        assert_eq!(mem.load32(8), 0x1122_3344);
        cpu.exec_store(store_inst(4, 1, 2, 1), &mut mem);
        assert_eq!(mem.load32(12), 0x3344);
        cpu.exec_store(store_inst(8, 1, 2, 0), &mut mem);
        assert_eq!(mem.load32(16), 0x44);
        assert_eq!(cpu.pc, 12);
    }

    #[test]
    fn store_negative_offset_and_split_immediate() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(64);
        cpu.write_reg(1, 0xab);
        cpu.write_reg(2, 40);
        // -20 has bits in both halves of the S-type immediate
        cpu.exec_store(store_inst(-20, 1, 2, 0), &mut mem);
        assert_eq!(mem.load8(20), 0xab);
        // 33 = 0b100001, so imm[11:5] = 1 and imm[4:0] = 1
        cpu.exec_store(store_inst(33, 1, 0, 0), &mut mem);
        assert_eq!(mem.load8(33), 0xab);
    }

    #[test]
    fn store_then_load_round_trip() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        cpu.write_reg(1, 0xdead_beef);
        cpu.exec_store(store_inst(4, 1, 0, 2), &mut mem);
        cpu.exec_load(load_inst(4, 0, 2, 2), &mem);
        assert_eq!(cpu.read_reg(2), 0xdead_beef);
        // lb of the low byte sign extends 0xef
        cpu.exec_load(load_inst(4, 0, 0, 3), &mem);
        assert_eq!(cpu.read_reg(3), 0xffff_ffef);
    }

    #[test]
    fn store_does_not_write_registers() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(16);
        cpu.write_reg(1, 5);
        cpu.exec_store(store_inst(0, 1, 0, 2), &mut mem);
        assert_eq!(cpu.read_reg(1), 5);
        assert_eq!(cpu.read_reg(0), 0);
    }

    #[test]
    #[should_panic]
    fn bad_load_funct3_panics() {
        let mut cpu = Cpu::new();
        let mem = Memory::new(8);
        cpu.exec_load(load_inst(0, 0, 3, 1), &mem);
    }

    #[test]
    #[should_panic]
    fn bad_store_funct3_panics() {
        let mut cpu = Cpu::new();
        let mut mem = Memory::new(8);
        cpu.exec_store(store_inst(0, 0, 0, 3), &mut mem);
    }

    #[test]
    #[should_panic]
    fn load_past_end_of_memory_panics() {
        let mut cpu = Cpu::new();
        let mem = Memory::new(8);
        cpu.exec_load(load_inst(8, 0, 2, 1), &mem);
    }
}
