use crate::error::EmuError;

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

    // Checks that len bytes starting at addr are inside memory and gives back
    // the start as a usize.
    fn check(&self, addr: u32, len: usize) -> Result<usize, EmuError> {
        let a: usize = addr as usize;
        if a + len > self.bytes.len() {
            return Err(EmuError::OutOfBounds(addr));
        }
        Ok(a)
    }

    pub fn load8(&self, addr: u32) -> Result<u8, EmuError> {
        let a = self.check(addr, 1)?;
        Ok(self.bytes[a])
    }

    pub fn load16(&self, addr: u32) -> Result<u16, EmuError> {
        let a = self.check(addr, 2)?;
        let lo = self.bytes[a] as u16;
        let hi = self.bytes[a + 1] as u16;
        Ok(lo | (hi << 8))
    }

    pub fn load32(&self, addr: u32) -> Result<u32, EmuError> {
        let a = self.check(addr, 4)?;
        let mut val: u32 = 0;
        for i in 0..4 {
            val |= (self.bytes[a + i] as u32) << (8 * i);
        }
        Ok(val)
    }

    pub fn store8(&mut self, addr: u32, val: u8) -> Result<(), EmuError> {
        let a = self.check(addr, 1)?;
        self.bytes[a] = val;
        Ok(())
    }

    pub fn store16(&mut self, addr: u32, val: u16) -> Result<(), EmuError> {
        let a = self.check(addr, 2)?;
        self.bytes[a] = (val & 0xff) as u8;
        self.bytes[a + 1] = (val >> 8) as u8;
        Ok(())
    }

    pub fn store32(&mut self, addr: u32, val: u32) -> Result<(), EmuError> {
        let a = self.check(addr, 4)?;
        for i in 0..4 {
            self.bytes[a + i] = ((val >> (8 * i)) & 0xff) as u8;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_bytes_is_little_endian() {
        let mut mem = Memory::new(16);
        mem.load_bytes(4, &[0x78, 0x56, 0x34, 0x12, 0xff]);
        assert_eq!(mem.load32(4).unwrap(), 0x1234_5678);
        assert_eq!(mem.load8(8).unwrap(), 0xff);
        assert_eq!(mem.load8(3).unwrap(), 0);
    }

    #[test]
    fn load_bytes_exactly_fills_memory() {
        let mut mem = Memory::new(4);
        mem.load_bytes(0, &[1, 2, 3, 4]);
        assert_eq!(mem.load32(0).unwrap(), 0x0403_0201);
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
        assert_eq!(m.load32(0).unwrap(), 0);
        assert_eq!(m.load32(12).unwrap(), 0);
    }

    #[test]
    fn byte_round_trip() {
        let mut m = Memory::new(8);
        m.store8(3, 0xab).unwrap();
        assert_eq!(m.load8(3).unwrap(), 0xab);
        assert_eq!(m.load8(2).unwrap(), 0);
    }

    #[test]
    fn store32_is_little_endian() {
        let mut m = Memory::new(8);
        m.store32(0, 0x1122_3344).unwrap();
        assert_eq!(m.load8(0).unwrap(), 0x44);
        assert_eq!(m.load8(1).unwrap(), 0x33);
        assert_eq!(m.load8(2).unwrap(), 0x22);
        assert_eq!(m.load8(3).unwrap(), 0x11);
        assert_eq!(m.load32(0).unwrap(), 0x1122_3344);
    }

    #[test]
    fn store16_is_little_endian() {
        let mut m = Memory::new(8);
        m.store16(2, 0xbeef).unwrap();
        assert_eq!(m.load8(2).unwrap(), 0xef);
        assert_eq!(m.load8(3).unwrap(), 0xbe);
        assert_eq!(m.load16(2).unwrap(), 0xbeef);
    }

    #[test]
    fn narrow_store_leaves_neighbors_alone() {
        let mut m = Memory::new(8);
        m.store32(0, 0xffff_ffff).unwrap();
        m.store8(1, 0).unwrap();
        assert_eq!(m.load32(0).unwrap(), 0xffff_00ff);
        m.store16(2, 0).unwrap();
        assert_eq!(m.load32(0).unwrap(), 0x0000_00ff);
    }

    #[test]
    fn misaligned_access_works_for_now() {
        // alignment isn't checked yet, bytes are just bytes
        let mut m = Memory::new(8);
        m.store32(1, 0xa1b2_c3d4).unwrap();
        assert_eq!(m.load32(1).unwrap(), 0xa1b2_c3d4);
        assert_eq!(m.load16(2).unwrap(), 0xb2c3);
    }

    #[test]
    fn load_last_word() {
        let mut m = Memory::new(8);
        m.store32(4, 0x8000_0001).unwrap();
        assert_eq!(m.load32(4).unwrap(), 0x8000_0001);
    }

    #[test]
    fn load32_past_end_is_an_error() {
        let m = Memory::new(8);
        assert_eq!(m.load32(5), Err(EmuError::OutOfBounds(5)));
        assert_eq!(m.load32(4), Ok(0));
    }

    #[test]
    fn load16_and_load8_at_the_edge() {
        let m = Memory::new(8);
        assert_eq!(m.load16(7), Err(EmuError::OutOfBounds(7)));
        assert_eq!(m.load16(6), Ok(0));
        assert_eq!(m.load8(8), Err(EmuError::OutOfBounds(8)));
        assert_eq!(m.load8(7), Ok(0));
    }

    #[test]
    fn store_past_end_is_an_error_and_writes_nothing() {
        let mut m = Memory::new(8);
        assert_eq!(m.store8(8, 1), Err(EmuError::OutOfBounds(8)));
        assert_eq!(m.store16(7, 0xffff), Err(EmuError::OutOfBounds(7)));
        assert_eq!(m.store32(6, 0xffff_ffff), Err(EmuError::OutOfBounds(6)));
        // the partial store at 6 must not have touched bytes 6 and 7
        assert_eq!(m.load32(4).unwrap(), 0);
    }

    #[test]
    fn huge_address_is_an_error() {
        let m = Memory::new(8);
        assert_eq!(m.load8(u32::MAX), Err(EmuError::OutOfBounds(u32::MAX)));
        assert_eq!(m.load32(u32::MAX - 1), Err(EmuError::OutOfBounds(u32::MAX - 1)));
    }
}
