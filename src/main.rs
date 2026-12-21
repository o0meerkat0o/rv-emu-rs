mod cpu;
mod decode;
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
    let inst: u32 = 0x002081b3;
    println!(
        "opcode={:#x} rd={} rs1={} rs2={} funct3={} funct7={}",
        decode::opcode(inst),
        decode::rd(inst),
        decode::rs1(inst),
        decode::rs2(inst),
        decode::funct3(inst),
        decode::funct7(inst)
    );
    let addi: u32 = 0xfff00093;
    println!("imm_i = {}", decode::imm_i(addi));
    println!("imm_s = {}", decode::imm_s(0xfe512e23));
    println!("imm_b = {}", decode::imm_b(0xfe000ee3));
    println!("imm_u = {:#x}", decode::imm_u(0x123450b7));
    println!("imm_j = {}", decode::imm_j(0xffdff06f));
    cpu.write_reg(2, 5);
    cpu.exec_alu(0xfff10193); // addi x3, x2, -1
    println!("x3 = {}, pc = {}", cpu.read_reg(3), cpu.pc);
}
