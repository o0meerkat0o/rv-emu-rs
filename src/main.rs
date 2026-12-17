mod cpu;
mod memory;

use cpu::Cpu;
use memory::Memory;

fn main() {
    let mut cpu = Cpu::new();
    let mut mem = Memory::new(1024);
    mem.store32(0, 42);
    cpu.write_reg(1, mem.load32(0));
    println!("x1 = {}", cpu.read_reg(1));
    mem.store16(4, 0xbeef);
    mem.store8(6, 7);
    println!("{:#x} {}", mem.load16(4), mem.load8(6));
    println!("memory size = {} bytes", mem.size());
}
