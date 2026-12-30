mod cpu;
mod decode;
mod error;
mod memory;

use cpu::Cpu;
use memory::Memory;
use std::env;
use std::fs;

const MEM_SIZE: usize = 1024 * 1024;
const MAX_STEPS: u64 = 10_000_000;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        println!("usage: rv-emu-rs <program.bin>");
        return;
    }
    let data: Vec<u8> = fs::read(&args[1]).expect("could not read the program file");
    let mut mem = Memory::new(MEM_SIZE);
    if data.len() > mem.size() {
        println!("program is {} bytes but memory is only {}", data.len(), mem.size());
        return;
    }
    mem.load_bytes(0, &data);

    let mut cpu = Cpu::new();
    let steps = match cpu.run(&mut mem, MAX_STEPS) {
        Ok(n) => n,
        Err(e) => {
            println!("error: {} (pc = {:#x})", e, cpu.pc);
            return;
        }
    };
    println!("ran {} instructions, pc = {:#x}", steps, cpu.pc);
    if cpu.halted {
        match cpu.exit_code {
            Some(code) => println!("exit code {}", code),
            None => println!("stopped at ebreak"),
        }
    } else {
        println!("hit the step limit without halting");
    }
}
