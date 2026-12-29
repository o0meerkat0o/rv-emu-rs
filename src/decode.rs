pub fn opcode(inst: u32) -> u32 {
    inst & 0x7f
}

pub fn rd(inst: u32) -> usize {
    ((inst >> 7) & 0x1f) as usize
}

pub fn funct3(inst: u32) -> u32 {
    (inst >> 12) & 0x7
}

pub fn rs1(inst: u32) -> usize {
    ((inst >> 15) & 0x1f) as usize
}

pub fn rs2(inst: u32) -> usize {
    ((inst >> 20) & 0x1f) as usize
}

pub fn funct7(inst: u32) -> u32 {
    inst >> 25
}

// Immediates are returned as i32 so the sign extension is already done.
// Casting the u32 to i32 first makes `>>` an arithmetic shift.

pub fn imm_i(inst: u32) -> i32 {
    (inst as i32) >> 20
}

pub fn imm_s(inst: u32) -> i32 {
    let high = (inst as i32) >> 25;
    let low = ((inst >> 7) & 0x1f) as i32;
    (high << 5) | low
}

pub fn imm_b(inst: u32) -> i32 {
    // bit 31 is imm[12], so shifting it down 19 keeps the sign
    let bit12 = (inst as i32) >> 31;
    let bit11 = ((inst >> 7) & 0x1) as i32;
    let bits10_5 = ((inst >> 25) & 0x3f) as i32;
    let bits4_1 = ((inst >> 8) & 0xf) as i32;
    (bit12 << 12) | (bit11 << 11) | (bits10_5 << 5) | (bits4_1 << 1)
}

pub fn imm_u(inst: u32) -> i32 {
    (inst & 0xffff_f000) as i32
}

pub fn imm_j(inst: u32) -> i32 {
    let bit20 = (inst as i32) >> 31;
    let bits19_12 = ((inst >> 12) & 0xff) as i32;
    let bit11 = ((inst >> 20) & 0x1) as i32;
    let bits10_1 = ((inst >> 21) & 0x3ff) as i32;
    (bit20 << 20) | (bits19_12 << 12) | (bit11 << 11) | (bits10_1 << 1)
}

// Load and store kinds as enums instead of raw funct3 numbers. The funct3
// values that RISC-V leaves unassigned give None.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum LoadOp {
    Lb,
    Lh,
    Lw,
    Lbu,
    Lhu,
}

impl LoadOp {
    pub fn from_funct3(f3: u32) -> Option<LoadOp> {
        match f3 {
            0x0 => Some(LoadOp::Lb),
            0x1 => Some(LoadOp::Lh),
            0x2 => Some(LoadOp::Lw),
            0x4 => Some(LoadOp::Lbu),
            0x5 => Some(LoadOp::Lhu),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum StoreOp {
    Sb,
    Sh,
    Sw,
}

impl StoreOp {
    pub fn from_funct3(f3: u32) -> Option<StoreOp> {
        match f3 {
            0x0 => Some(StoreOp::Sb),
            0x1 => Some(StoreOp::Sh),
            0x2 => Some(StoreOp::Sw),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum BranchOp {
    Beq,
    Bne,
    Blt,
    Bge,
    Bltu,
    Bgeu,
}

impl BranchOp {
    pub fn from_funct3(f3: u32) -> Option<BranchOp> {
        match f3 {
            0x0 => Some(BranchOp::Beq),
            0x1 => Some(BranchOp::Bne),
            0x4 => Some(BranchOp::Blt),
            0x5 => Some(BranchOp::Bge),
            0x6 => Some(BranchOp::Bltu),
            0x7 => Some(BranchOp::Bgeu),
            _ => None,
        }
    }

    // a and b are the raw register values; the signed ones cast to i32.
    pub fn taken(self, a: u32, b: u32) -> bool {
        match self {
            BranchOp::Beq => a == b,
            BranchOp::Bne => a != b,
            BranchOp::Blt => (a as i32) < (b as i32),
            BranchOp::Bge => (a as i32) >= (b as i32),
            BranchOp::Bltu => a < b,
            BranchOp::Bgeu => a >= b,
        }
    }
}

// The eight ALU operations. The same enum covers OP and OP-IMM; the caller
// says whether funct7 had the "alternate" bit (sub / sra).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum AluOp {
    Add,
    Sub,
    Sll,
    Slt,
    Sltu,
    Xor,
    Srl,
    Sra,
    Or,
    And,
}

impl AluOp {
    pub fn from_funct3(f3: u32, alt: bool) -> AluOp {
        match f3 {
            0x0 => {
                if alt {
                    AluOp::Sub
                } else {
                    AluOp::Add
                }
            }
            0x1 => AluOp::Sll,
            0x2 => AluOp::Slt,
            0x3 => AluOp::Sltu,
            0x4 => AluOp::Xor,
            0x5 => {
                if alt {
                    AluOp::Sra
                } else {
                    AluOp::Srl
                }
            }
            0x6 => AluOp::Or,
            0x7 => AluOp::And,
            _ => panic!("bad funct3 {}", f3),
        }
    }

    // b is the second operand (register or sign extended immediate).
    // Shift amounts only use the low 5 bits of b.
    pub fn apply(self, a: u32, b: u32) -> u32 {
        let shamt = b & 0x1f;
        match self {
            AluOp::Add => a.wrapping_add(b),
            AluOp::Sub => a.wrapping_sub(b),
            AluOp::Sll => a << shamt,
            AluOp::Slt => ((a as i32) < (b as i32)) as u32,
            AluOp::Sltu => (a < b) as u32,
            AluOp::Xor => a ^ b,
            AluOp::Srl => a >> shamt,
            AluOp::Sra => ((a as i32) >> shamt) as u32,
            AluOp::Or => a | b,
            AluOp::And => a & b,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // add x3, x1, x2
    const ADD: u32 = 0x002081b3;
    // sub x5, x6, x7
    const SUB: u32 = 0x407302b3;
    // addi x1, x0, -1
    const ADDI_NEG: u32 = 0xfff00093;
    // lw x10, 8(x2)
    const LW: u32 = 0x00812503;
    // sw x5, 12(x2)
    const SW: u32 = 0x00512623;

    #[test]
    fn add_fields() {
        assert_eq!(opcode(ADD), 0b0110011);
        assert_eq!(rd(ADD), 3);
        assert_eq!(funct3(ADD), 0);
        assert_eq!(rs1(ADD), 1);
        assert_eq!(rs2(ADD), 2);
        assert_eq!(funct7(ADD), 0);
    }

    #[test]
    fn sub_has_funct7_0x20() {
        assert_eq!(funct7(SUB), 0x20);
        assert_eq!(rd(SUB), 5);
        assert_eq!(rs1(SUB), 6);
        assert_eq!(rs2(SUB), 7);
    }

    #[test]
    fn addi_with_negative_immediate_still_decodes_fields() {
        assert_eq!(opcode(ADDI_NEG), 0b0010011);
        assert_eq!(rd(ADDI_NEG), 1);
        assert_eq!(rs1(ADDI_NEG), 0);
        assert_eq!(funct3(ADDI_NEG), 0);
    }

    #[test]
    fn load_fields() {
        assert_eq!(opcode(LW), 0b0000011);
        assert_eq!(rd(LW), 10);
        assert_eq!(funct3(LW), 0b010);
        assert_eq!(rs1(LW), 2);
    }

    #[test]
    fn store_fields() {
        assert_eq!(opcode(SW), 0b0100011);
        assert_eq!(funct3(SW), 0b010);
        assert_eq!(rs1(SW), 2);
        assert_eq!(rs2(SW), 5);
    }

    #[test]
    fn funct7_uses_top_bit() {
        // the top bit must not be lost to a signed shift
        assert_eq!(funct7(0xffff_ffff), 0x7f);
        assert_eq!(rs2(0xffff_ffff), 31);
        assert_eq!(rd(0xffff_ffff), 31);
        assert_eq!(opcode(0xffff_ffff), 0x7f);
    }

    #[test]
    fn zero_word_decodes_to_all_zero() {
        assert_eq!(opcode(0), 0);
        assert_eq!(rd(0), 0);
        assert_eq!(rs1(0), 0);
        assert_eq!(rs2(0), 0);
        assert_eq!(funct3(0), 0);
        assert_eq!(funct7(0), 0);
    }

    #[test]
    fn imm_i_sign_extends() {
        assert_eq!(imm_i(ADDI_NEG), -1);
        assert_eq!(imm_i(0x7ff00093), 2047);
        assert_eq!(imm_i(0x80000093), -2048);
        assert_eq!(imm_i(LW), 8);
    }

    #[test]
    fn imm_s_joins_two_pieces() {
        assert_eq!(imm_s(SW), 12);
        // sw x5, -4(x2)
        assert_eq!(imm_s(0xfe512e23), -4);
        // only the low piece set: imm = 31
        assert_eq!(imm_s(0x00000f80), 31);
        // only the high piece set: imm = 0x7e0 = 2016
        assert_eq!(imm_s(0x7e000000), 2016);
    }

    #[test]
    fn imm_b_positive_and_negative() {
        // beq x1, x2, +8
        assert_eq!(imm_b(0x00208463), 8);
        // beq x0, x0, -4
        assert_eq!(imm_b(0xfe000ee3), -4);
        // largest forward offset
        assert_eq!(imm_b(0x7e000fe3), 4094);
        // smallest offset: only the sign bit is set
        assert_eq!(imm_b(0x80000063), -4096);
    }

    #[test]
    fn imm_b_is_always_even() {
        // bit 0 of the offset is never encoded
        assert_eq!(imm_b(0xffff_ffff) & 1, 0);
        assert_eq!(imm_b(0x0000_0000), 0);
    }

    #[test]
    fn imm_u_keeps_upper_bits_only() {
        // lui x1, 0x12345
        assert_eq!(imm_u(0x123450b7), 0x12345000);
        // lui x1, 0xfffff is negative as an i32
        assert_eq!(imm_u(0xfffff0b7), -4096);
        assert_eq!(imm_u(0x000000b7), 0);
    }

    #[test]
    fn imm_j_positive_and_negative() {
        // jal x1, 8
        assert_eq!(imm_j(0x008000ef), 8);
        // jal x0, -4
        assert_eq!(imm_j(0xffdff06f), -4);
        // bit 11 of the offset lives in bit 20 of the word
        assert_eq!(imm_j(0x0010006f), 2048);
        // bits 19:12 stay in place
        assert_eq!(imm_j(0x000ff06f), 0xff000);
        // only the sign bit set: -1048576
        assert_eq!(imm_j(0x8000006f), -1048576);
    }

    #[test]
    fn load_op_from_funct3() {
        assert_eq!(LoadOp::from_funct3(0), Some(LoadOp::Lb));
        assert_eq!(LoadOp::from_funct3(1), Some(LoadOp::Lh));
        assert_eq!(LoadOp::from_funct3(2), Some(LoadOp::Lw));
        assert_eq!(LoadOp::from_funct3(4), Some(LoadOp::Lbu));
        assert_eq!(LoadOp::from_funct3(5), Some(LoadOp::Lhu));
    }

    #[test]
    fn load_op_rejects_unassigned_funct3() {
        assert_eq!(LoadOp::from_funct3(3), None);
        assert_eq!(LoadOp::from_funct3(6), None);
        assert_eq!(LoadOp::from_funct3(7), None);
    }

    #[test]
    fn store_op_from_funct3() {
        assert_eq!(StoreOp::from_funct3(0), Some(StoreOp::Sb));
        assert_eq!(StoreOp::from_funct3(1), Some(StoreOp::Sh));
        assert_eq!(StoreOp::from_funct3(2), Some(StoreOp::Sw));
        assert_eq!(StoreOp::from_funct3(3), None);
        assert_eq!(StoreOp::from_funct3(7), None);
    }

    #[test]
    fn load_op_from_a_real_word() {
        // lw x10, 8(x2) has funct3 = 2
        assert_eq!(LoadOp::from_funct3(funct3(LW)), Some(LoadOp::Lw));
        // sw x5, 12(x2)
        assert_eq!(StoreOp::from_funct3(funct3(SW)), Some(StoreOp::Sw));
    }

    #[test]
    fn branch_op_from_funct3() {
        assert_eq!(BranchOp::from_funct3(0), Some(BranchOp::Beq));
        assert_eq!(BranchOp::from_funct3(1), Some(BranchOp::Bne));
        assert_eq!(BranchOp::from_funct3(4), Some(BranchOp::Blt));
        assert_eq!(BranchOp::from_funct3(5), Some(BranchOp::Bge));
        assert_eq!(BranchOp::from_funct3(6), Some(BranchOp::Bltu));
        assert_eq!(BranchOp::from_funct3(7), Some(BranchOp::Bgeu));
    }

    #[test]
    fn branch_op_rejects_funct3_2_and_3() {
        assert_eq!(BranchOp::from_funct3(2), None);
        assert_eq!(BranchOp::from_funct3(3), None);
    }

    #[test]
    fn branch_taken_signed_vs_unsigned() {
        let minus_one = 0xFFFF_FFFFu32;
        assert!(BranchOp::Blt.taken(minus_one, 1));
        assert!(!BranchOp::Bltu.taken(minus_one, 1));
        assert!(BranchOp::Bgeu.taken(minus_one, 1));
        assert!(!BranchOp::Bge.taken(minus_one, 1));
        assert!(BranchOp::Bge.taken(5, 5));
        assert!(BranchOp::Beq.taken(7, 7));
        assert!(BranchOp::Bne.taken(7, 8));
    }

    #[test]
    fn alu_op_from_funct3() {
        assert_eq!(AluOp::from_funct3(0, false), AluOp::Add);
        assert_eq!(AluOp::from_funct3(0, true), AluOp::Sub);
        assert_eq!(AluOp::from_funct3(1, false), AluOp::Sll);
        assert_eq!(AluOp::from_funct3(2, false), AluOp::Slt);
        assert_eq!(AluOp::from_funct3(3, false), AluOp::Sltu);
        assert_eq!(AluOp::from_funct3(4, false), AluOp::Xor);
        assert_eq!(AluOp::from_funct3(5, false), AluOp::Srl);
        assert_eq!(AluOp::from_funct3(5, true), AluOp::Sra);
        assert_eq!(AluOp::from_funct3(6, false), AluOp::Or);
        assert_eq!(AluOp::from_funct3(7, false), AluOp::And);
    }

    #[test]
    fn alu_add_sub_wrap() {
        assert_eq!(AluOp::Add.apply(0xFFFF_FFFF, 1), 0);
        assert_eq!(AluOp::Sub.apply(0, 1), 0xFFFF_FFFF);
        assert_eq!(AluOp::Add.apply(0x7FFF_FFFF, 1), 0x8000_0000);
    }

    #[test]
    fn alu_shift_amount_uses_low_5_bits() {
        assert_eq!(AluOp::Sll.apply(1, 32), 1);
        assert_eq!(AluOp::Sll.apply(1, 33), 2);
        assert_eq!(AluOp::Srl.apply(0x8000_0000, 63), 1);
    }

    #[test]
    fn alu_sra_copies_sign_bit() {
        assert_eq!(AluOp::Sra.apply(0x8000_0000, 4), 0xF800_0000);
        assert_eq!(AluOp::Srl.apply(0x8000_0000, 4), 0x0800_0000);
        assert_eq!(AluOp::Sra.apply(0x4000_0000, 4), 0x0400_0000);
    }

    #[test]
    fn alu_slt_signed_sltu_unsigned() {
        let minus_one = 0xFFFF_FFFFu32;
        assert_eq!(AluOp::Slt.apply(minus_one, 1), 1);
        assert_eq!(AluOp::Sltu.apply(minus_one, 1), 0);
        assert_eq!(AluOp::Slt.apply(5, 5), 0);
        assert_eq!(AluOp::Sltu.apply(0, minus_one), 1);
    }

    #[test]
    fn alu_logic_ops() {
        assert_eq!(AluOp::Xor.apply(0xF0F0, 0xFF00), 0x0FF0);
        assert_eq!(AluOp::Or.apply(0xF0F0, 0x0F00), 0xFFF0);
        assert_eq!(AluOp::And.apply(0xF0F0, 0xFF00), 0xF000);
    }
}
