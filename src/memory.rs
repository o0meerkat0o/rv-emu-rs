pub struct Memory {
    bytes: Vec<u8>,
}

impl Memory {
    pub fn new(size: usize) -> Memory {
        Memory { bytes: vec![0; size] }
    }

    pub fn size(&self) -> usize {
        self.bytes.len()
    }

    // Copies a program into memory starting at addr. Panics if it doesn't fit.
    pub fn load_bytes(&mut self, addr: u32, data: &[u8]) {
        let start: usize = addr as usize;
        let end: usize = start + data.len();
        if end > self.bytes.len() {
            panic!("{} bytes at {:#x} don't fit in memory", data.len(), addr);
        }
        self.bytes[start..end].copy_from_slice(data);
    }

    pub fn load8(&self, addr: u32) -> u8 {
        self.bytes[addr as usize]
    }

    pub fn load16(&self, addr: u32) -> u16 {
        let a = addr as usize;
        let lo = self.bytes[a] as u16;
        let hi = self.bytes[a + 1] as u16;
        lo | (hi << 8)
    }

    pub fn load32(&self, addr: u32) -> u32 {
        let a = addr as usize;
        let mut val: u32 = 0;
        for i in 0..4 {
            val |= (self.bytes[a + i] as u32) << (8 * i);
        }
        val
    }

    pub fn store8(&mut self, addr: u32, val: u8) {
        self.bytes[addr as usize] = val;
    }

    pub fn store16(&mut self, addr: u32, val: u16) {
        let a = addr as usize;
        self.bytes[a] = (val & 0xff) as u8;
        self.bytes[a + 1] = (val >> 8) as u8;
    }

    pub fn store32(&mut self, addr: u32, val: u32) {
        let a = addr as usize;
        for i in 0..4 {
            self.bytes[a + i] = ((val >> (8 * i)) & 0xff) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_bytes_is_little_endian() {
        let mut mem = Memory::new(16);
        mem.load_bytes(4, &[0x78, 0x56, 0x34, 0x12, 0xff]);
        assert_eq!(mem.load32(4), 0x1234_5678);
        assert_eq!(mem.load8(8), 0xff);
        assert_eq!(mem.load8(3), 0);
    }

    #[test]
    fn load_bytes_exactly_fills_memory() {
        let mut mem = Memory::new(4);
        mem.load_bytes(0, &[1, 2, 3, 4]);
        assert_eq!(mem.load32(0), 0x0403_0201);
    }

    #[test]
    fn load_bytes_empty_is_fine_at_end() {
        let mut mem = Memory::new(4);
        mem.load_bytes(4, &[]);
    }

    #[test]
    #[should_panic]
    fn load_bytes_too_big_panics() {
        let mut mem = Memory::new(4);
        mem.load_bytes(2, &[1, 2, 3]);
    }

    #[test]
    fn starts_zeroed() {
        let m = Memory::new(16);
        assert_eq!(m.size(), 16);
        assert_eq!(m.load32(0), 0);
        assert_eq!(m.load32(12), 0);
    }

    #[test]
    fn byte_round_trip() {
        let mut m = Memory::new(8);
        m.store8(3, 0xab);
        assert_eq!(m.load8(3), 0xab);
        assert_eq!(m.load8(2), 0);
    }

    #[test]
    fn store32_is_little_endian() {
        let mut m = Memory::new(8);
        m.store32(0, 0x1122_3344);
        assert_eq!(m.load8(0), 0x44);
        assert_eq!(m.load8(1), 0x33);
        assert_eq!(m.load8(2), 0x22);
        assert_eq!(m.load8(3), 0x11);
        assert_eq!(m.load32(0), 0x1122_3344);
    }

    #[test]
    fn store16_is_little_endian() {
        let mut m = Memory::new(8);
        m.store16(2, 0xbeef);
        assert_eq!(m.load8(2), 0xef);
        assert_eq!(m.load8(3), 0xbe);
        assert_eq!(m.load16(2), 0xbeef);
    }

    #[test]
    fn narrow_store_leaves_neighbors_alone() {
        let mut m = Memory::new(8);
        m.store32(0, 0xffff_ffff);
        m.store8(1, 0);
        assert_eq!(m.load32(0), 0xffff_00ff);
        m.store16(2, 0);
        assert_eq!(m.load32(0), 0x0000_00ff);
    }

    #[test]
    fn misaligned_access_works_for_now() {
        // alignment isn't checked yet, bytes are just bytes
        let mut m = Memory::new(8);
        m.store32(1, 0xa1b2_c3d4);
        assert_eq!(m.load32(1), 0xa1b2_c3d4);
        assert_eq!(m.load16(2), 0xb2c3);
    }

    #[test]
    fn load_last_word() {
        let mut m = Memory::new(8);
        m.store32(4, 0x8000_0001);
        assert_eq!(m.load32(4), 0x8000_0001);
    }

    #[test]
    #[should_panic]
    fn load32_past_end_panics() {
        let m = Memory::new(8);
        m.load32(5);
    }

    #[test]
    #[should_panic]
    fn store8_past_end_panics() {
        let mut m = Memory::new(8);
        m.store8(8, 1);
    }

    #[test]
    #[should_panic]
    fn huge_address_panics() {
        let m = Memory::new(8);
        m.load8(u32::MAX);
    }
}
