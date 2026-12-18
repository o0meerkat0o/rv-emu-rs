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
}
