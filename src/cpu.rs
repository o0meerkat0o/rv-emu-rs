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
}
