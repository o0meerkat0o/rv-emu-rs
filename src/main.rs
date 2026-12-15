mod cpu;

use cpu::Cpu;

fn main() {
    let mut cpu = Cpu::new();
    cpu.write_reg(1, 42);
    println!("x1 = {}", cpu.read_reg(1));
}
